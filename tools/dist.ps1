# Builds the app and its installer here; dist\ holds the installer and nothing else built.
# A release is a GitHub release tagged vX.Y.Z (the version in Cargo.toml) with this one file
# attached under this name: installed copies look for it and check its SHA-256.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $root
try {
    cargo build --release
    if ($LASTEXITCODE) { throw 'the app did not build' }
    cargo build --release --manifest-path setup\Cargo.toml
    if ($LASTEXITCODE) { throw 'the installer did not build' }
    New-Item -ItemType Directory -Force dist | Out-Null
    Remove-Item dist\Dictagram.exe -Force -EA SilentlyContinue
    Copy-Item setup\target\release\Dictagram-Setup.exe dist -Force
    Get-Item dist\Dictagram-Setup.exe | ForEach-Object { '{0}  {1:N1} MB' -f $_.FullName, ($_.Length / 1MB) }
} finally {
    Pop-Location
}
