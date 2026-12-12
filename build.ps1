# Build lokal: uji, exe portable (dist\TStamp.exe), dan versi web (docs\app, disajikan GitHub Pages).
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo test --release
if ($LASTEXITCODE) { exit 1 }
cargo build --release
if ($LASTEXITCODE) { exit 1 }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\tstamp.exe dist\TStamp.exe -Force
trunk build --release
if ($LASTEXITCODE) { exit 1 }
Write-Host "Selesai: dist\TStamp.exe dan docs\app (commit docs\app lalu push untuk memperbarui web)."
