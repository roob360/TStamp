# Rilis ke GitHub dari hasil build lokal. Pemakaian: .\rilis.ps1 v2.0.0
param([Parameter(Mandatory)][string]$Versi)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Test-Path dist\TStamp.exe)) { throw 'dist\TStamp.exe belum ada. Jalankan .\build.ps1 dulu.' }
$notes = "TStamp $Versi`n`nUnduh TStamp.exe, klik dua kali (portable, Windows 10/11 64-bit). Versi web: https://roob360.github.io/TStamp/app/`n`nBelum ditandatangani digital; bila SmartScreen muncul, klik More info lalu Run anyway."
gh release create $Versi dist\TStamp.exe --title "TStamp $Versi" --notes $notes
