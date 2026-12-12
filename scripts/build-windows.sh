#!/bin/bash
# Cross-compile RustyPapers for x86_64-pc-windows-gnu on Linux.
# Toolchain: llvm-mingw (msvcrt) in ~/opt, MSYS2 mingw64 libs in
# ~/winbuild/msys2/mingw64 (poppler, cairo, glib2 + deps).
set -euo pipefail
LLVM_MINGW="$HOME/opt/llvm-mingw-20261202-msvcrt-ubuntu-22.04-x86_64"
MSYS2="$HOME/winbuild/msys2"
export PATH="$LLVM_MINGW/bin:$PATH"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="x86_64-w64-mingw32-clang"
# C compiler for any build scripts that compile C (cc crate).
export CC_x86_64_pc_windows_gnu="x86_64-w64-mingw32-clang"
export CXX_x86_64_pc_windows_gnu="x86_64-w64-mingw32-clang++"
export AR_x86_64_pc_windows_gnu="x86_64-w64-mingw32-ar"
# cairo-sys-rs / glib-sys probe via pkg-config (system-deps).
export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_PATH="$MSYS2/mingw64/lib/pkgconfig:$MSYS2/mingw64/share/pkgconfig"
export PKG_CONFIG_LIBDIR="$PKG_CONFIG_PATH"
export PKG_CONFIG_SYSROOT_DIR="$MSYS2"
# rustc's windows-gnu target always links -lgcc_eh and -lgcc, but
# llvm-mingw ships LLVM libunwind + compiler-rt instead of GCC's
# runtime libraries. Point both names at libunwind.a: the unwind
# symbols rustc wants from libgcc_eh live there, and the compiler
# builtins it wants from libgcc are already in std's
# compiler_builtins, so nothing else is pulled from the archive.
SHIM="$HOME/winbuild/shim"
mkdir -p "$SHIM"
ln -sf "$LLVM_MINGW/x86_64-w64-mingw32/lib/libunwind.a" "$SHIM/libgcc.a"
ln -sf "$LLVM_MINGW/x86_64-w64-mingw32/lib/libunwind.a" "$SHIM/libgcc_eh.a"
# Direct link search path for -lpoppler-glib (pdf.rs #[link]) and
# anything pkg-config does not cover, plus the libgcc shim above.
export RUSTFLAGS="-L native=$MSYS2/mingw64/lib -L native=$SHIM"
cd "$HOME/Projects/pdf-viewer"
cargo build --release --target x86_64-pc-windows-gnu "$@"
