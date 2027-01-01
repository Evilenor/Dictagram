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
python tools\pack_linux.py "target\$target\release" $out
if ($LASTEXITCODE) { throw 'packing failed' }
Get-Item "$out\Dictagram-Linux-*" | Format-Table Name, Length
