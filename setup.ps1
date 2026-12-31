<#
.SYNOPSIS
Installs the two models that are a part of The Chronicles: the language model
the residents think of their words with, and the voices they say them in.

.DESCRIPTION
Runs tools/llm/setup.ps1 (about 2.6 GB) and tools/voice/setup.ps1 (about
400 MB). They are too large for the repository. Everything stays inside this
folder, every file is checked against its SHA-256, and running it again resumes
or repairs. Afterwards the game needs no network and starts, watches and ends
the language model by itself.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File setup.ps1
#>
param(
    [ValidateSet('vulkan', 'cuda', 'cpu')]
    [string]$Backend = 'vulkan'
)
$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'tools\llm\setup.ps1') -Backend $Backend
& (Join-Path $PSScriptRoot 'tools\voice\setup.ps1')
Write-Host 'Ready. Start the game with: cargo run -p chronicles_game'
