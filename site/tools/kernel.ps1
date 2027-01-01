param(
  [string]$Work = (Join-Path ([IO.Path]::GetTempPath()) 'livwerk-kernel'),
  [string]$CargoHome = $env:CARGO_HOME,
  [string]$Level = '-O2',
  [int]$Jobs = 6,
  [switch]$KeepNames
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$site = Split-Path $PSScriptRoot
$engine = Split-Path $site
$tools = "$Work/tools"
$out = "$site/public/forge"
New-Item -ItemType Directory -Force $tools, $out | Out-Null

function Get-Tool([string]$repo, [string]$pattern, [string]$name) {
  if (Test-Path "$tools/$name/bin") { return }
  $asset = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=8" -Headers @{ 'User-Agent' = 'curl' } | ForEach-Object assets | Where-Object name -Match $pattern | Select-Object -First 1
  $file = "$tools/$($asset.name)"
  curl.exe -L --retry 3 -s -o $file $asset.browser_download_url
  New-Item -ItemType Directory -Force "$tools/$name" | Out-Null
  tar -xzf $file -C "$tools/$name" --strip-components 1
  Remove-Item $file
}

function Invoke-Checked([string]$what, [scriptblock]$body) {
  $clock = [Diagnostics.Stopwatch]::StartNew()
  & $body
  if ($LASTEXITCODE) { throw "$what failed with exit code $LASTEXITCODE" }
  Write-Host ("{0} {1:0} s" -f $what, $clock.Elapsed.TotalSeconds)
}

Get-Tool 'WebAssembly/wasi-sdk' '^wasi-sdk-[\d.]+-x86_64-windows\.tar\.gz$' 'wasi-sdk'
Get-Tool 'WebAssembly/binaryen' 'x86_64-windows\.tar\.gz$' 'binaryen'
$sdk = "$tools/wasi-sdk"
New-Item -ItemType Directory -Force "$tools/shim" | Out-Null
$headers = "$sdk/share/wasi-sysroot/include"
$math = if (Test-Path "$headers/math.h") { "$headers/math.h" } else { "$headers/wasm32-wasip1/math.h" }
Copy-Item $math "$tools/shim/math.h" -Force

$env:CARGO_TARGET_DIR = "$Work/target"
if ($CargoHome) { $env:CARGO_HOME = $CargoHome }
$env:WASI_SDK_PATH = $sdk
$env:CC_wasm32_wasip1 = "$sdk/bin/clang.exe"
$env:CXX_wasm32_wasip1 = "$sdk/bin/clang++.exe"
$env:AR_wasm32_wasip1 = "$sdk/bin/llvm-ar.exe"
$env:CFLAGS_wasm32_wasip1 = "-I$tools/shim -DNDEBUG -ffile-prefix-map=$Work=/build -ffile-prefix-map=$sdk=/sdk"
$env:CXXFLAGS_wasm32_wasip1 = $env:CFLAGS_wasm32_wasip1
$env:CC_wasm32_wasip1_threads = $env:CC_wasm32_wasip1
$env:CXX_wasm32_wasip1_threads = $env:CXX_wasm32_wasip1
$env:AR_wasm32_wasip1_threads = $env:AR_wasm32_wasip1
$env:CFLAGS_wasm32_wasip1_threads = "$env:CFLAGS_wasm32_wasip1 --target=wasm32-wasip1-threads -matomics -mbulk-memory -pthread"
$env:CXXFLAGS_wasm32_wasip1_threads = $env:CFLAGS_wasm32_wasip1_threads
$env:PATH = "$sdk/bin;$env:PATH"
$env:RUSTFLAGS = '-C target-feature=+simd128 -C link-arg=-zstack-size=16777216 -A warnings'
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME/.cargo" }
$sysroot = (rustc +stable --print sysroot).Trim()
foreach ($pair in @(@($HOME, '/home'), @($sysroot, '/rust'), @($Work, '/build'), @($engine, '/livwerk'), @("$cargo/registry/src", '/crates'))) {
  foreach ($from in @($pair[0].Replace('/', '\'), $pair[0].Replace('\', '/')) | Select-Object -Unique) { $env:RUSTFLAGS += " --remap-path-prefix=$from=$($pair[1])" }
}

Push-Location $engine
try {
  Invoke-Checked 'Targets' { rustup target add --toolchain stable wasm32-wasip1 wasm32-wasip1-threads }
  Invoke-Checked 'Compile' { cargo +stable build -p forge-web --target wasm32-wasip1 --profile forgeweb --locked --quiet -j $Jobs }
  Invoke-Checked 'Compile shared' { cargo +stable build -p forge-web --target wasm32-wasip1-threads --profile forgeweb --locked --quiet -j $Jobs }
} finally { Pop-Location }
$strip = if ($KeepNames) { @() } else { @('--strip-debug', '--strip-producers') }
foreach ($suffix in @('', '-threads')) {
  $built = "$Work/target/wasm32-wasip1$suffix/forgeweb/forge_web.wasm"
  $flags = @()
  if ($suffix) { $flags += '--enable-threads' }
  Invoke-Checked "Optimize$suffix" { & "$tools/binaryen/bin/wasm-opt.exe" $built $Level @strip @flags --enable-simd --enable-bulk-memory --enable-bulk-memory-opt --enable-sign-ext --enable-mutable-globals --enable-nontrapping-float-to-int --enable-reference-types --enable-multivalue --enable-extended-const -o "$out/forge$suffix.wasm" }
}
Invoke-Checked 'Kit' { bun "$PSScriptRoot/kit.ts" "$out/forge.wasm" "$out/kit.js" "$Work/livwerk.d.ts" }

$hash = (Get-FileHash "$out/forge.wasm").Hash + (Get-FileHash "$out/forge-threads.wasm").Hash + (Get-FileHash "$out/kit.js").Hash
$sum = [BitConverter]::ToString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::ASCII.GetBytes($hash))).Replace('-', '').ToLower().Substring(0, 12)
$version = [regex]::Match((Get-Content "$engine/apps/forge/Cargo.toml" -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
[ordered]@{ version = $version; hash = $sum; wasm = (Get-Item "$out/forge.wasm").Length; threaded = (Get-Item "$out/forge-threads.wasm").Length; kit = (Get-Item "$out/kit.js").Length } | ConvertTo-Json -Compress | Set-Content "$out/version.json" -NoNewline
Get-Content "$out/version.json"
