#!/bin/sh
set -eu
export RUSTUP_TOOLCHAIN=1.88.0
cd "$(dirname "$0")"
(cd Reset && python3 icon.py)
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
cd Reset
rustc --edition 2021 --test main.rs -o ../tests
../tests
rustc --edition 2021 --target x86_64-pc-windows-msvc -C link-arg=/nodefaultlib -C strip=symbols -C linker=rust-lld -C opt-level=z -C panic=abort -C lto -C link-arg=/entry:start -C link-arg=/subsystem:windows -C link-arg=icon.res main.rs -o Click.exe
file Click.exe
objdump -p Click.exe | grep 'DLL Name'
