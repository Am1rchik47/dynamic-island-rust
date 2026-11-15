# Build the island: the wasm frontend, its glue, then the Tauri shell.
#
# The order matters: Tauri embeds `dist/` into the executable when the shell is
# compiled, so the frontend has to be ready first.
#
# The target directory is moved out of the project on purpose. Rust's own
# linker (rust-lld) reads the non-ASCII project path just fine, but `windres`
# does not: it is handed the generated resource file and the icon through
# `OUT_DIR`, and it cannot open a path like "Проект по умолчанию". An ASCII
# target directory keeps every intermediate file that windres touches plain
# ASCII.
#
# `wasm-bindgen` must be the same version as the crate in `ui/Cargo.toml`;
# install it once with:
#   cargo install wasm-bindgen-cli --version 0.2.105 --locked

$ErrorActionPreference = "Stop"

$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA "atoll-build\atoll-tauri"

Push-Location $PSScriptRoot
try {
    cargo build --release --target wasm32-unknown-unknown -p atoll-ui
    if ($LASTEXITCODE -ne 0) { throw "the frontend did not build" }

    New-Item -ItemType Directory -Force -Path dist | Out-Null
    $wasm = Join-Path $env:CARGO_TARGET_DIR "wasm32-unknown-unknown\release\atoll_ui.wasm"
    wasm-bindgen --target web --out-dir dist --out-name atoll_ui $wasm
    if ($LASTEXITCODE -ne 0) { throw "wasm-bindgen failed" }
    Copy-Item ui\index.html dist\index.html -Force

    cargo build --release -p atoll-tauri
    if ($LASTEXITCODE -ne 0) { throw "the shell did not build" }

    "built: " + (Join-Path $env:CARGO_TARGET_DIR "release\atoll-tauri.exe")
}
finally {
    Pop-Location
}
