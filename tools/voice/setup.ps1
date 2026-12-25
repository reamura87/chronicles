<#
.SYNOPSIS
Installs the speech model that gives the residents their voices, inside this folder.

.DESCRIPTION
Downloads Supertonic 3 by Supertone (OpenRAIL-M licence, 401 MB) into
tools/voice/supertonic-3. Nothing is written outside this folder: no installer,
no AppData, no user profile, no system temp. Every file is checked against its
SHA-256 before it is used. Run it again to resume an interrupted download or to
repair a broken install.

The game runs the model itself (crates/chronicles_speech) and speaks with it as
soon as it finds the folder. Without it the residents speak with the voices that
the game makes up entirely by rule. See README.md.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File tools\voice\setup.ps1
#>
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$revision = '3cadd1ee6394adea1bd021217a0e650ede09a323'
$source = "https://huggingface.co/Supertone/supertonic-3/resolve/$revision"
$files = [ordered]@{
    'LICENSE' = '0d944a9110fed9a9602d60e0423a272903e7bd21ab060490774efc77c2275e9f'
    'config.json' = '4099082b107a9d4029849ac76b89eca65e03732660969c2babe5bf308c7357f2'
    'onnx/duration_predictor.onnx' = 'c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db'
    'onnx/text_encoder.onnx' = 'c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff'
    'onnx/tts.json' = '42078d3aef1cd43ab43021f3c54f47d2d75ceb4e75f627f118890128b06a0d09'
    'onnx/unicode_indexer.json' = '9bf7346e43883a81f8645c81224f786d43c5b57f3641f6e7671a7d6c493cb24f'
    'onnx/vector_estimator.onnx' = '883ac868ea0275ef0e991524dc64f16b3c0376efd7c320af6b53f5b780d7c61c'
    'onnx/vocoder.onnx' = '085de76dd8e8d5836d6ca66826601f615939218f90e519f70ee8a36ed2a4c4ba'
    'voice_styles/F1.json' = 'bbdec6ee00231c2c742ad05483df5334cab3b52fda3ba38e6a07059c4563dbc2'
    'voice_styles/F2.json' = '7c722c6a72707b1a77f035d67f0d1351ba187738e06f7683e8c72b1df3477fc6'
    'voice_styles/F3.json' = '12f6ef2573baa2defa1128069cb59f203e3ab67c92af77b42df8a0e3a2f7c6ab'
    'voice_styles/F4.json' = 'c2fa764c1225a76dfc3e2c73e8aa4f70d9ee48793860eb34c295fff01c2e032b'
    'voice_styles/F5.json' = '45966e73316415626cf41a7d1c6f3b4c70dbc1ba2bee5c1978ef0ce33244fc8d'
    'voice_styles/M1.json' = 'e35604687f5d23694b8e91593a93eec0e4eca6c0b02bb8ed69139ab2ea6b0a5b'
    'voice_styles/M2.json' = 'b76cbf62bac707c710cf0ae5aba5e31eea1a6339a9734bfae33ab98499534a50'
    'voice_styles/M3.json' = 'ea1ac35ccb91b0d7ecad533a2fbd0eec10c91513d8951e3b25fbba99954e159b'
    'voice_styles/M4.json' = 'ca8eefad4fcd989c9379032ff3e50738adc547eeb5e221b82593a6d7b3bac303'
    'voice_styles/M5.json' = 'dd22b92740314321f8ae11c5e87f8dd60d060f15dd3a632b5adf77f471f77af2'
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

$home3 = Join-Path $PSScriptRoot 'supertonic-3'
foreach ($name in $files.Keys) {
    $dir = Join-Path $home3 (Split-Path $name -Parent)
    Get-Verified "$source/$name" $dir (Split-Path $name -Leaf) $files[$name] | Out-Null
}
Write-Host "Done. The model is in $home3. The game uses it the next time it starts."
