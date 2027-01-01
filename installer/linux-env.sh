# 리눅스에서 Windows용 ONGI ZIP을 빌드할 때의 준비. 사용법: . installer/linux-env.sh && cargo build --release
# 필요한 것: mingw-w64, wine, rustup target add x86_64-pc-windows-gnu
WORK="${ONGI_WORK:-$HOME/ongi-cross}"; T=x86_64-w64-mingw32
export CARGO_BUILD_TARGET=x86_64-pc-windows-gnu CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$WORK/target}"
mkdir -p "$WORK/include"
# build.rs가 부르는 rc.exe(/nologo /fo 결과 원본)를 windres로 바꾼다.
printf '#!/bin/sh\nexec %s-windres "$4" -O coff -o "$3"\n' $T > "$WORK/rc.sh"
# 시험은 Wine에서 깨끗한 환경으로 돌린다.
cat > "$WORK/run.sh" <<R
#!/bin/sh
mkdir -p /tmp/xdg
exec env -i HOME="\$HOME" PATH=/usr/bin:/bin LANG=C.UTF-8 XDG_RUNTIME_DIR=/tmp/xdg WINEDEBUG=-all WINEPREFIX="$WORK/wine" CARGO_MANIFEST_DIR="\$CARGO_MANIFEST_DIR" DISPLAY="\$DISPLAY" wine "\$@"
R
chmod +x "$WORK/rc.sh" "$WORK/run.sh"
# UnRAR 소스는 대문자 이름으로 헤더를 찾는다. 리눅스는 대소문자를 구별하므로 이어 준다.
for h in PowrProf Wbemidl; do echo "#include <$(echo $h | tr A-Z a-z).h>" > "$WORK/include/$h.h"; done
export RC="$WORK/rc.sh" CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER="$WORK/run.sh" CXXFLAGS_x86_64_pc_windows_gnu="-I$WORK/include"
# unrar_sys는 리눅스에서 빌드하면 Windows 전용 파일 isnt.cpp와 시스템 라이브러리를 빠뜨리므로 따로 넣는다.
cargo fetch -q --locked 2>/dev/null || cargo fetch -q
U=$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/unrar_sys-0.5.8/vendor/unrar | head -1)
$T-g++ -O2 -std=c++14 -w -D_FILE_OFFSET_BITS=64 -DRAR_SMP -DRARDLL -I"$WORK/include" -c "$U/isnt.cpp" -o "$WORK/isnt.o"
rm -f "$WORK/libisnt.a"; $T-ar rcs "$WORK/libisnt.a" "$WORK/isnt.o"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C link-arg=$WORK/libisnt.a -C link-arg=-lpowrprof -C link-arg=-lshell32 -C link-arg=-lole32 -C link-arg=-loleaut32 -C link-arg=-lwbemuuid -C link-arg=-lkernel32"
# 탐색기 메뉴 DLL: cd installer && ongi_menu 결과.dll
ongi_menu(){ $T-windres Menu.rc -O coff -o "$WORK/Menu.o" && $T-g++ -std=c++17 -O2 -s -shared -static -o "$1" Menu.cpp "$WORK/Menu.o" Menu.def -lole32 -lshlwapi -luuid -ladvapi32 -lshell32; }
