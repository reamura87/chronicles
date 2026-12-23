<#
.SYNOPSIS
Installs the local language model that voices NPC dialogue, inside this folder.

.DESCRIPTION
Downloads a pinned llama.cpp build (MIT licence) and the Qwen3-4B-Instruct-2507
model (Apache-2.0) into tools/llm. Nothing is written outside this folder: no
installer, no AppData, no user profile, no system temp. Every download is
checked against its SHA-256 before it is used. Run it again to resume an
interrupted download or to repair a broken install.

The NPC voice (crates/chronicles_voice) starts the server by itself when it
finds tools/llm/bin and a model in tools/llm/models. See README.md.

.PARAMETER Backend
vulkan (default) runs on any recent NVIDIA, AMD or Intel GPU with no extra
runtime. cuda is NVIDIA only and needs a driver for CUDA 12.4 or later. cpu
needs no GPU but is slow.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File tools\llm\setup.ps1
#>
param(
    [ValidateSet('vulkan', 'cuda', 'cpu')]
    [string]$Backend = 'vulkan',
    [switch]$SkipModel
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$here = $PSScriptRoot
$build = 'b13559'
$releases = "https://github.com/ggml-org/llama.cpp/releases/download/$build"
$packages = @{
    vulkan = @(
        @{ name = "llama-$build-bin-win-vulkan-x64.zip"; sha = '4d21c498e36e6ae685ad5a42deffb3b1824957e4fce7b522069fa341ee137031' }
    )
    cuda   = @(
        @{ name = "llama-$build-bin-win-cuda-12.4-x64.zip"; sha = 'c17e364dd0e6c81c05fb2216486a383db5f53b65eb650224225b43cec9383439' },
        @{ name = 'cudart-llama-bin-win-cuda-12.4-x64.zip'; sha = '8c79a9b226de4b3cacfd1f83d24f962d0773be79f1e7b75c6af4ded7e32ae1d6' }
    )
    cpu    = @(
        @{ name = "llama-$build-bin-win-cpu-x64.zip"; sha = '12006875947be52fd210d0b764162e86838ad7624d6e837f9978f5da8a8c8344' }
    )
}
# Qwen3-4B-Instruct-2507 (Apache-2.0), quantised to Q4_K_M, pinned to one revision.
$model = @{
    url  = 'https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF/resolve/a06e946bb6b655725eafa393f4a9745d460374c9/Qwen3-4B-Instruct-2507-Q4_K_M.gguf'
    name = 'Qwen3-4B-Instruct-2507-Q4_K_M.gguf'
    sha  = '3605803b982cb64aead44f6c1b2ae36e3acdb41d8e46c8a94c6533bc4c67e597'
}

$curl = Join-Path $env:SystemRoot 'System32\curl.exe'
if (-not (Test-Path $curl)) { throw 'curl.exe is missing; Windows 10 1803 or later ships it.' }

function Test-Sha([string]$path, [string]$sha) {
    (Test-Path $path) -and ((Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash -eq $sha.ToUpperInvariant())
}

# Download into $dir, resuming a partial file, and verify it.
function Get-Verified([string]$url, [string]$dir, [string]$name, [string]$sha) {
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $final = Join-Path $dir $name
    if (Test-Sha $final $sha) {
        Write-Host "ok    $name"
        return $final
    }
    $part = "$final.part"
    Write-Host "fetch $name"
    # Large files over flaky links: resume from where the last attempt stopped.
    for ($attempt = 1; $attempt -le 20; $attempt++) {
        & $curl -L --fail --retry 5 --retry-all-errors --retry-delay 3 -C - --no-progress-meter -o $part $url
        if ($LASTEXITCODE -eq 0) { break }
        Write-Host "      attempt $attempt stopped ($LASTEXITCODE), resuming"
        Start-Sleep -Seconds 3
    }
    if ($LASTEXITCODE -ne 0) { throw "download failed ($LASTEXITCODE): $url" }
    if (-not (Test-Sha $part $sha)) {
        Remove-Item -LiteralPath $part -Force
        throw "checksum mismatch for $name; the partial file was removed, run the script again"
    }
    Move-Item -LiteralPath $part -Destination $final -Force
    Write-Host "ok    $name"
    $final
}

$downloads = Join-Path $here 'downloads'
$bin = Join-Path $here "bin\$Backend"
foreach ($p in $packages[$Backend]) {
    $zip = Get-Verified "$releases/$($p.name)" $downloads $p.name $p.sha
    Expand-Archive -LiteralPath $zip -DestinationPath $bin -Force
}
$server = Get-ChildItem -LiteralPath $bin -Recurse -Filter 'llama-server.exe' | Select-Object -First 1
if (-not $server) { throw "llama-server.exe not found in $bin" }
Write-Host "server $($server.FullName)"

if (-not $SkipModel) {
    $gguf = Get-Verified $model.url (Join-Path $here 'models') $model.name $model.sha
    Write-Host "model  $gguf"
}
Write-Host 'Done. The NPC voice (chronicles_voice, for example: cargo run -p chronicles_voice --bin talk) starts the server by itself.'
