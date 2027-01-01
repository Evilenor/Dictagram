# Builds and packs the Linux program from Windows (or from Linux): one static binary.
# Needs: rustup target add x86_64-unknown-linux-musl
# no $ErrorActionPreference = 'Stop': it would end the build at cargo's first warning; each step is checked
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$target = 'x86_64-unknown-linux-musl'

cargo build --release --target $target --lib --bin dictagram-cli
if ($LASTEXITCODE) { throw 'the Linux build failed' }
# the tests are compiled too, so a test that only builds on Windows is caught here
cargo test --release --target $target --lib --bin dictagram-cli --no-run
if ($LASTEXITCODE) { throw 'the Linux tests do not build' }
# the first dictation on Linux, so a change that breaks it is seen here
cargo build --release --target $target --features preview --bin dictagram-linux
if ($LASTEXITCODE) { throw 'the dictation preview does not build' }

$out = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $out | Out-Null
$pack = Join-Path $out 'Dictagram-Linux-cli-x86_64.tar.gz'
python tools\pack_linux.py $pack "target\$target\release\dictagram-cli" -- LICENSE
if ($LASTEXITCODE) { throw 'packing failed' }
Get-Item $pack | Format-Table Name, Length
