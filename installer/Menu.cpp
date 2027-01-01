#ifndef UNICODE
#define UNICODE
#endif
#ifndef _UNICODE
#define _UNICODE
#endif
#include <windows.h>
#include <shlobj.h>
#include <shlwapi.h>
#include <atomic>
#include <new>
#include <string>
#include <vector>
// Windows 11 첫 우클릭 메뉴의 'ONGI ZIP >' 하위 메뉴. 압축과 해제는 모두 ONGI ZIP.exe가 처리한다.
static HMODULE self;
static std::atomic<long> objects{0};
static const CLSID CLSID_Ongi={0xE555BA6C,0x3211,0x4A89,{0xB2,0x4D,0xB1,0x19,0x2C,0x65,0xF9,0xDE}};
BOOL APIENTRY DllMain(HMODULE h,DWORD reason,LPVOID) {
    if (reason==DLL_PROCESS_ATTACH) self=h;
    return TRUE;
}
static std::wstring module() {
    std::vector<wchar_t> path(32768);
    DWORD n=GetModuleFileNameW(self,path.data(),(DWORD)path.size());
    if(!n || n>=path.size()) return {};
    return std::wstring(path.data(),n);
}
static std::wstring program() {
    auto s=module();
    return s.empty()?s:s.substr(0,s.find_last_of(L'\\')+1)+L"ONGI ZIP.exe";
}

struct Selection {
    std::vector<std::wstring> paths;
    bool archives=false;      // 고른 항목이 모두 압축파일
    bool folder=false;        // 하나만 골랐고 그것이 폴더
};
// 파일명은 표시용 문자열 대신 셸이 제공한 실제 경로로 전달한다.
static HRESULT selection(IShellItemArray* items,Selection& out) {
    out=Selection();
    DWORD count=0;
    if(!items || FAILED(items->GetCount(&count)) || !count || count>256) return E_INVALIDARG;
    bool archives=true;
    for(DWORD i=0;i<count;i++) {
        IShellItem* item=nullptr;
        if(FAILED(items->GetItemAt(i,&item))) return E_FAIL;
        PWSTR path=nullptr;
        HRESULT hr=item->GetDisplayName(SIGDN_FILESYSPATH,&path);
        SFGAOF attrs=0;
        // ZIP과 CAB은 셸에서 폴더로도 보이므로 STREAM 속성으로 실제 파일인지 구분한다.
        bool known=SUCCEEDED(item->GetAttributes(SFGAO_FOLDER|SFGAO_STREAM,&attrs));
        item->Release();
        if(FAILED(hr)) return hr;
        out.paths.emplace_back(path);
        CoTaskMemFree(path);
        const auto& p=out.paths.back();
        if(p.find(L'"')!=std::wstring::npos) return E_INVALIDARG;
        bool dir=known && (attrs&SFGAO_FOLDER) && !(attrs&SFGAO_STREAM);
        if(count==1) out.folder=dir;
        archives=archives && known && !dir && PathMatchSpecW(PathFindExtensionW(p.c_str()),
            L".zip;.7z;.egg;.alz;.zipx;.jar;.apk;.cab;.tar;.tgz;.tbz;.tbz2;.txz;.gz;.bz2;.xz;.zst;.zstd;.rar;.iso");
    }
    out.archives=archives;
    return S_OK;
}

// 환경설정 > 탐색기 메뉴의 체크 상태. src/shell.rs가 체크한 항목만 이 위치에 등록한다.
static bool registered(int i) {
    bool pack=i>=4 && i<=6;
    auto name=std::wstring(pack?L"Software\\Classes\\*\\shell\\ONGIZip":L"Software\\Classes\\SystemFileAssociations\\.zip\\shell\\ONGIZip")
        +std::to_wstring(i)+L"\\command";
    return RegGetValueW(HKEY_CURRENT_USER,name.c_str(),nullptr,RRF_RT_REG_SZ,nullptr,nullptr,nullptr)==ERROR_SUCCESS;
}
static bool any_registered() {
    for(int i=0;i<8;i++) if(registered(i)) return true;
    return false;
}

// 순서는 Menu.rc의 아이콘 번호(101부터)와 같다.
enum Kind { PackZip,Pack7z,PackEach,PackSetup,Here,Auto,Named,Choose,Open,Test };
struct Item {
    Kind kind;
    int option;               // 환경설정 체크 번호. -1은 메뉴 등록이 켜져 있으면 표시
    bool archive;             // 압축파일용 항목
    bool single;              // 하나만 골랐을 때만 표시
    const wchar_t* flag;
    const wchar_t* title;     // nullptr이면 선택한 이름으로 만든다
};
static const Item ITEMS[]={
    {PackZip,  5,false,false,L"--zip",  nullptr},
    {Pack7z,   5,false,false,L"--7z",   nullptr},
    {PackEach, 6,false,false,L"--each", L"각각 압축"},
    {PackSetup,4,false,false,L"--setup",L"ONGI ZIP으로 압축하기..."},
    {Here,     0,true, false,L"--here", L"여기 풀기"},
    {Auto,     1,true, false,L"--auto", L"자동 풀기"},
    {Named,    2,true, false,L"--named",L"이름 폴더에 풀기"},
    {Choose,   3,true, true, L"--choose",L"지정 폴더에 풀기..."},
    {Open,    -1,true, true, L"",       L"ONGI ZIP으로 열기"},
    {Test,     7,true, true, L"--test", L"압축파일 검사"},
};
static bool visible(const Item& it,const Selection& s) {
    if(s.paths.empty() || it.archive!=s.archives || (it.single && s.paths.size()!=1)) return false;
    return it.option<0?any_registered():registered(it.option);
}
static std::wstring leaf(std::wstring p) {
    while(!p.empty() && p.back()==L'\\') p.pop_back();
    auto at=p.find_last_of(L'\\');
    return at==std::wstring::npos?p:p.substr(at+1);
}
// 앱이 실제로 만드는 이름과 같은 규칙: 파일은 확장자 제외, 폴더는 그대로, 여러 개는 들어 있는 폴더 이름.
static std::wstring base(const Selection& s) {
    std::wstring name;
    if(s.paths.size()==1) {
        name=leaf(s.paths[0]);
        auto dot=name.find_last_of(L'.');
        if(!s.folder && dot!=std::wstring::npos && dot>0) name.resize(dot);
    } else {
        auto parent=s.paths[0].substr(0,s.paths[0].find_last_of(L'\\'));
        name=leaf(parent);
    }
    if(name.empty() || name.find(L':')!=std::wstring::npos) return L"새 압축파일";
    return name;
}
static std::wstring label(std::wstring s) {
    if(s.size()>40) {
        size_t head=24,tail=s.size()-13;
        if(IS_HIGH_SURROGATE(s[head-1])) head--;
        if(IS_LOW_SURROGATE(s[tail])) tail++;
        s=s.substr(0,head)+L"…"+s.substr(tail);
    }
    std::wstring out;         // 메뉴에서 &는 단축키 표시로 쓰이므로 두 번 적는다.
    for(auto c:s) { out+=c; if(c==L'&') out+=c; }
    return out;
}
static HRESULT launch(const Item& it,const Selection& s) {
    auto exe=program();
    if(exe.empty()) return E_FAIL;
    std::wstring line=L"\""+exe+L"\"";
    if(*it.flag) line+=std::wstring(L" ")+it.flag;
    for(const auto& p:s.paths) {
        line+=L" \""+p;
        if(p.back()==L'\\') line+=L'\\';   // C:\ 처럼 \로 끝나면 닫는 따옴표가 깨지지 않게 한다.
        line+=L"\"";
    }
    if(line.size()>=32767) return HRESULT_FROM_WIN32(ERROR_FILENAME_EXCED_RANGE);
    STARTUPINFOW si={};si.cb=sizeof(si);PROCESS_INFORMATION pi={};
    if(!CreateProcessW(exe.c_str(),&line[0],nullptr,nullptr,FALSE,0,nullptr,nullptr,&si,&pi))
        return HRESULT_FROM_WIN32(GetLastError());
    CloseHandle(pi.hThread);CloseHandle(pi.hProcess);
    return S_OK;
}

template<class I> class Com : public I {
    std::atomic<long> refs{1};
public:
    Com() {objects++;}
    virtual ~Com() {objects--;}
    IFACEMETHODIMP QueryInterface(REFIID iid,void** p) override {
        if(!p) return E_POINTER;
        if(iid==IID_IUnknown || iid==__uuidof(I)) {*p=static_cast<I*>(this);AddRef();return S_OK;}
        *p=nullptr;return E_NOINTERFACE;
    }
    IFACEMETHODIMP_(ULONG) AddRef() override {return (ULONG)++refs;}
    IFACEMETHODIMP_(ULONG) Release() override {long n=--refs;if(!n) delete this;return (ULONG)n;}
};

class SubCommand final : public Com<IExplorerCommand> {
    const Item& it;
    Selection saved;
    // 탐색기가 하위 항목에 선택 목록을 넘기지 않으면 메뉴를 열 때의 목록을 쓴다.
    Selection current(IShellItemArray* items) {
        Selection s;
        return items && SUCCEEDED(selection(items,s))?s:saved;
    }
public:
    SubCommand(const Item& i,const Selection& s):it(i),saved(s) {}
    IFACEMETHODIMP GetTitle(IShellItemArray* items,PWSTR* title) override try {
        if(it.title) return SHStrDupW(it.title,title);
        auto name=label(base(current(items)));
        return SHStrDupW((name+(it.kind==PackZip?L".zip으로 압축하기":L".7z로 압축하기")).c_str(),title);
    } catch(...) {*title=nullptr;return E_OUTOFMEMORY;}
    IFACEMETHODIMP GetIcon(IShellItemArray*,PWSTR* icon) override try {
        // 열기는 프로그램 아이콘, 나머지는 이 DLL에 넣은 아이콘을 쓴다.
        auto from=it.kind==Open?program()+L",0":module()+L",-"+std::to_wstring(101+(int)it.kind);
        return SHStrDupW(from.c_str(),icon);
    } catch(...) {*icon=nullptr;return E_OUTOFMEMORY;}
    IFACEMETHODIMP GetToolTip(IShellItemArray*,PWSTR* tip) override {*tip=nullptr;return E_NOTIMPL;}
    IFACEMETHODIMP GetCanonicalName(GUID* id) override {*id=CLSID_Ongi;id->Data1+=1+(DWORD)it.kind;return S_OK;}
    IFACEMETHODIMP GetState(IShellItemArray* items,BOOL,EXPCMDSTATE* state) override try {
        *state=visible(it,current(items))?ECS_ENABLED:ECS_HIDDEN;return S_OK;
    } catch(...) {*state=ECS_HIDDEN;return S_OK;}
    IFACEMETHODIMP Invoke(IShellItemArray* items,IBindCtx*) override try {
        auto s=current(items);
        return s.paths.empty()?E_INVALIDARG:launch(it,s);
    } catch(...) {return E_OUTOFMEMORY;}
    IFACEMETHODIMP GetFlags(EXPCMDFLAGS* flags) override {*flags=ECF_DEFAULT;return S_OK;}
    IFACEMETHODIMP EnumSubCommands(IEnumExplorerCommand** cmds) override {*cmds=nullptr;return E_NOTIMPL;}
};

class SubMenu final : public Com<IEnumExplorerCommand> {
    std::vector<const Item*> list;
    Selection saved;
    size_t at=0;
public:
    SubMenu(std::vector<const Item*> v,const Selection& s,size_t n=0):list(std::move(v)),saved(s),at(n) {}
    IFACEMETHODIMP Next(ULONG n,IExplorerCommand** out,ULONG* got) override {
        if(!out) return E_POINTER;
        ULONG i=0;
        try {
            for(;i<n && at<list.size();i++) out[i]=new SubCommand(*list[at++],saved);
        } catch(...) {
            while(i) {out[--i]->Release();out[i]=nullptr;}
            if(got) *got=0;
            return E_OUTOFMEMORY;
        }
        for(ULONG k=i;k<n;k++) out[k]=nullptr;
        if(got) *got=i;
        return i==n?S_OK:S_FALSE;
    }
    IFACEMETHODIMP Skip(ULONG n) override {
        bool enough=n<=list.size()-at;
        at=enough?at+n:list.size();
        return enough?S_OK:S_FALSE;
    }
    IFACEMETHODIMP Reset() override {at=0;return S_OK;}
    IFACEMETHODIMP Clone(IEnumExplorerCommand** out) override try {
        *out=new SubMenu(list,saved,at);return S_OK;
    } catch(...) {*out=nullptr;return E_OUTOFMEMORY;}
};

class Root final : public Com<IExplorerCommand> {
    Selection saved;
public:
    IFACEMETHODIMP GetTitle(IShellItemArray*,PWSTR* title) override {return SHStrDupW(L"ONGI ZIP",title);}
    IFACEMETHODIMP GetIcon(IShellItemArray*,PWSTR* icon) override try {
        return SHStrDupW((program()+L",0").c_str(),icon);
    } catch(...) {*icon=nullptr;return E_OUTOFMEMORY;}
    IFACEMETHODIMP GetToolTip(IShellItemArray*,PWSTR* tip) override {*tip=nullptr;return E_NOTIMPL;}
    IFACEMETHODIMP GetCanonicalName(GUID* id) override {*id=CLSID_Ongi;return S_OK;}
    IFACEMETHODIMP GetState(IShellItemArray* items,BOOL,EXPCMDSTATE* state) override try {
        *state=ECS_HIDDEN;
        if(SUCCEEDED(selection(items,saved)))
            for(const auto& it:ITEMS) if(visible(it,saved)) {*state=ECS_ENABLED;break;}
        return S_OK;
    } catch(...) {*state=ECS_HIDDEN;return S_OK;}
    IFACEMETHODIMP Invoke(IShellItemArray*,IBindCtx*) override {return E_NOTIMPL;}
    IFACEMETHODIMP GetFlags(EXPCMDFLAGS* flags) override {*flags=ECF_HASSUBCOMMANDS;return S_OK;}
    IFACEMETHODIMP EnumSubCommands(IEnumExplorerCommand** cmds) override try {
        // 선택을 아직 모르면 전부 넘기고 각 항목의 GetState가 숨긴다.
        std::vector<const Item*> v;
        for(const auto& it:ITEMS) if(saved.paths.empty() || visible(it,saved)) v.push_back(&it);
        *cmds=new SubMenu(std::move(v),saved);
        return S_OK;
    } catch(...) {*cmds=nullptr;return E_OUTOFMEMORY;}
};

class Factory final : public Com<IClassFactory> {
public:
    IFACEMETHODIMP CreateInstance(IUnknown* outer,REFIID iid,void** p) override {
        if(!p) return E_POINTER;
        *p=nullptr;
        if(outer) return CLASS_E_NOAGGREGATION;
        auto r=new(std::nothrow) Root();
        if(!r) return E_OUTOFMEMORY;
        auto hr=r->QueryInterface(iid,p);r->Release();
        return hr;
    }
    IFACEMETHODIMP LockServer(BOOL lock) override {if(lock) objects++;else objects--;return S_OK;}
};
STDAPI DllCanUnloadNow() {return objects?S_FALSE:S_OK;}
STDAPI DllGetClassObject(REFCLSID cls,REFIID iid,void** p) {
    if(!p) return E_POINTER;
    *p=nullptr;
    if(cls!=CLSID_Ongi) return CLASS_E_CLASSNOTAVAILABLE;
    auto f=new(std::nothrow) Factory();
    if(!f) return E_OUTOFMEMORY;
    auto hr=f->QueryInterface(iid,p);f->Release();
    return hr;
}
