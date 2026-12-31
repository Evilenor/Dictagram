# Builds the app, its installer and the portable zip here; dist\ holds those two and nothing else built.
# A release is a GitHub release tagged vX.Y.Z (the version in Cargo.toml) with BOTH files attached
# under these names: installed copies look for Dictagram-Setup.exe, portable ones for
# Dictagram-Portable.zip, and each checks the file's SHA-256.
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

    # the same program as a folder to carry: portable.txt keeps its settings and models inside it
    Remove-Item target\portable -Recurse -Force -EA SilentlyContinue
    $folder = New-Item -ItemType Directory -Force target\portable\Dictagram
    Copy-Item target\release\Dictagram.exe, target\release\dictagram-cli.exe, assets\portable.txt $folder
    Copy-Item LICENSE "$folder\LICENSE.txt"
    Copy-Item engine\LICENSE "$folder\LICENSE-APACHE.txt"
    Copy-Item assets\fonts\OFL.txt "$folder\LICENSE-OFL.txt"
    Copy-Item assets\telegram\NOTICE.txt $folder
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    Remove-Item dist\Dictagram-Portable.zip -Force -EA SilentlyContinue
    $zip = [IO.Compression.ZipFile]::Open((Join-Path $root 'dist\Dictagram-Portable.zip'), 'Create')
    try {
        # entry by entry, so the names have forward slashes on every PowerShell
        Get-ChildItem $folder -File | ForEach-Object {
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $_.FullName, "Dictagram/$($_.Name)", 'Optimal') | Out-Null
        }
    } finally {
        $zip.Dispose()
    }

    Get-Item dist\Dictagram-Setup.exe, dist\Dictagram-Portable.zip | ForEach-Object { '{0}  {1:N1} MB' -f $_.FullName, ($_.Length / 1MB) }
} finally {
    Pop-Location
}
