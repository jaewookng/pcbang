#!/bin/sh
# Builds windows/PC Bang.exe on a Mac or Linux machine. Needs llvm-mingw in PATH
# (github.com/mstorsjo/llvm-mingw) and: rustup target add x86_64-pc-windows-gnullvm
# On Windows use `npm run tauri build` instead, which also makes the installer.
set -e
cd "$(dirname "$0")"
npm run build
cd src-tauri
target=x86_64-pc-windows-gnullvm
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
# Without this the app asks for libunwind.dll, which Windows does not have.
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="-C target-feature=+crt-static"
cargo build --release --features tauri/custom-protocol --target $target
built="${CARGO_TARGET_DIR:-target}/$target/release"
mkdir -p ../windows
cp "$built/pcbang.exe" "../windows/PC Bang.exe"
cp "$built/WebView2Loader.dll" games.json ../windows/
echo "Built windows/PC Bang.exe"
