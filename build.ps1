# Builds the web app into docs/pkg.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$needed = '0.2.131'
if (-not (Get-Command wasm-bindgen -ErrorAction SilentlyContinue)) {
    throw "wasm-bindgen $needed is missing. Install it with: cargo install wasm-bindgen-cli --version $needed"
}
$found = (wasm-bindgen --version) -replace '^wasm-bindgen\s+', ''
if ($found.Trim() -ne $needed) {
    throw "wasm-bindgen $needed is needed, found $found"
}

# Panic messages contain source paths. Shorten them, so that the published file does not reveal
# the home folder of whoever built it.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$flags = "--remap-path-prefix=$HOME=~", "--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$PSScriptRoot=."
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f

cargo build --release --target wasm32-unknown-unknown -p sunroom-web
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

wasm-bindgen --target web --no-typescript --out-dir docs/pkg target/wasm32-unknown-unknown/release/sunroom_web.wasm
if ($LASTEXITCODE -ne 0) { throw 'wasm-bindgen failed' }

$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$PSScriptRoot/docs/pkg/sunroom_web_bg.wasm"))
if ($text.Contains($HOME)) { throw 'the built file contains the path of the home folder' }

# The page names its files with a hash of the build, so that a new one is not mixed with cached
# parts of an old one.
$parts = [IO.File]::ReadAllBytes("$PSScriptRoot/docs/pkg/sunroom_web_bg.wasm") + [IO.File]::ReadAllBytes("$PSScriptRoot/docs/style.css")
$sha = [Security.Cryptography.SHA256]::Create()
$hash = -join ($sha.ComputeHash([byte[]]$parts)[0..5] | ForEach-Object { $_.ToString('x2') })
foreach ($name in 'docs/index.html', 'docs/main.js') {
    $page = [IO.File]::ReadAllText("$PSScriptRoot/$name")
    $named = $page -replace '(main\.js|style\.css|sunroom_web\.js|sunroom_web_bg\.wasm)\?v=[0-9a-f]+', "`$1?v=$hash"
    if ($named -ne $page) { [IO.File]::WriteAllText("$PSScriptRoot/$name", $named) }
}

$size = (Get-Item docs/pkg/sunroom_web_bg.wasm).Length / 1KB
Write-Host ("Built docs/pkg ({0:N0} KB)" -f $size)
