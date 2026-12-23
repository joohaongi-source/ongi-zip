#define UNICODE
#define _UNICODE
#include <windows.h>
#include <shlobj.h>
#include <shlwapi.h>
#include <wrl.h>
#include <string>
#include <vector>
using namespace Microsoft::WRL;
static HMODULE self;
BOOL APIENTRY DllMain(HMODULE h,DWORD reason,LPVOID) {
    if (reason==DLL_PROCESS_ATTACH) self=h;
    return TRUE;
}
static std::wstring program() {
    wchar_t path[32768];
    DWORD n=GetModuleFileNameW(self,path,ARRAYSIZE(path));
    if(!n || n>=ARRAYSIZE(path)) return {};
    std::wstring s(path,n);
    return s.substr(0,s.find_last_of(L'\\')+1)+L"ONGI ZIP.exe";
}
// 파일명은 표시용 문자열 대신 셸이 제공한 실제 경로로 전달한다.
static HRESULT selection(IShellItemArray* items,std::vector<std::wstring>& paths,bool& archive) {
    DWORD count=0;
    if(!items || FAILED(items->GetCount(&count)) || !count || count>256) return E_INVALIDARG;
    for(DWORD i=0;i<count;i++) {
        ComPtr<IShellItem> item;
        if(FAILED(items->GetItemAt(i,&item))) return E_FAIL;
        PWSTR path=nullptr;
        HRESULT hr=item->GetDisplayName(SIGDN_FILESYSPATH,&path);
        if(FAILED(hr)) return hr;
        paths.emplace_back(path);
        CoTaskMemFree(path);
        if(paths.back().find(L'"')!=std::wstring::npos) return E_INVALIDARG;
        SFGAOF attrs=0;
        if(count==1 && SUCCEEDED(item->GetAttributes(SFGAO_FOLDER|SFGAO_STREAM,&attrs))) {
            auto ext=PathFindExtensionW(paths[0].c_str());
            archive=(!(attrs&SFGAO_FOLDER) || (attrs&SFGAO_STREAM)) &&
              PathMatchSpecW(ext,L".zip;.7z;.egg;.alz;.zipx;.jar;.apk;.cab;.tar;.tgz;.tbz;.tbz2;.txz;.gz;.bz2;.xz;.zst;.zstd");
        }
    }
    return S_OK;
}
static bool registered(bool unpack) {
    const wchar_t* key=unpack?L"Software\\Classes\\SystemFileAssociations\\.zip\\shell\\ONGIZip":L"Software\\Classes\\*\\shell\\ONGIZip";
    for(int i=unpack?0:4;i<=(unpack?3:4);i++){
        const auto name=std::wstring(key)+std::to_wstring(i)+L"\\command";
        DWORD type=0;
        if(RegGetValueW(HKEY_CURRENT_USER,name.c_str(),nullptr,RRF_RT_REG_SZ,&type,nullptr,nullptr)==ERROR_SUCCESS) return true;
    }
    return false;
}
class __declspec(uuid("E555BA6C-3211-4A89-B24D-B1192C65F9DE")) OngiCommand final :
    public RuntimeClass<RuntimeClassFlags<ClassicCom>,IExplorerCommand> {
public:
    IFACEMETHODIMP GetTitle(IShellItemArray* items, PWSTR* title) override {
        bool archive=false;std::vector<std::wstring> paths;
        selection(items,paths,archive);
        return SHStrDupW(archive?L"ONGI ZIP으로 압축 풀기":L"ONGI ZIP으로 압축하기",title);
    }
    IFACEMETHODIMP GetIcon(IShellItemArray*, PWSTR* icon) override {
        return SHStrDupW((program()+L",0").c_str(),icon);
    }
    IFACEMETHODIMP GetToolTip(IShellItemArray*,PWSTR* tip) override {*tip=nullptr;return E_NOTIMPL;}
    IFACEMETHODIMP GetCanonicalName(GUID* id) override {*id=__uuidof(OngiCommand);return S_OK;}
    IFACEMETHODIMP GetState(IShellItemArray* items,BOOL,EXPCMDSTATE* state) override {
        bool archive=false;std::vector<std::wstring> paths;
        *state=SUCCEEDED(selection(items,paths,archive)) && registered(archive)?ECS_ENABLED:ECS_HIDDEN;
        return S_OK;
    }
    IFACEMETHODIMP Invoke(IShellItemArray* items,IBindCtx*) override {
        bool archive=false;std::vector<std::wstring> paths;
        auto hr=selection(items,paths,archive);
        if(FAILED(hr)) return hr;
        auto exe=program();
        std::wstring line=L"\""+exe+(archive?L"\" --choose":L"\" --new");
        for(const auto& p:paths) line+=L" \""+p+L"\"";
        if(line.size()>=32767) return HRESULT_FROM_WIN32(ERROR_FILENAME_EXCED_RANGE);
        STARTUPINFOW si={sizeof(si)};PROCESS_INFORMATION pi={};
        if(!CreateProcessW(exe.c_str(),line.data(),nullptr,nullptr,FALSE,0,nullptr,nullptr,&si,&pi))
            return HRESULT_FROM_WIN32(GetLastError());
        CloseHandle(pi.hThread);CloseHandle(pi.hProcess);
        return S_OK;
    }
    IFACEMETHODIMP GetFlags(EXPCMDFLAGS* flags) override {*flags=ECF_DEFAULT;return S_OK;}
    IFACEMETHODIMP EnumSubCommands(IEnumExplorerCommand** cmds) override {*cmds=nullptr;return E_NOTIMPL;}
};
CoCreatableClass(OngiCommand);
STDAPI DllCanUnloadNow(){
    return Module<InProc>::GetModule().GetObjectCount()?S_FALSE:S_OK;
}
STDAPI DllGetClassObject(REFCLSID cls,REFIID iid,void** p){
    return Module<InProc>::GetModule().GetClassObject(cls,iid,p);
}
