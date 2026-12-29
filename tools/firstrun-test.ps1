# A new user's first run, clicked through unseen: empty profile, real download.
#   cargo build --release --features uitest --target-dir target\uitest
#   tools\uitest-run.ps1 firstrun-test.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$head = Get-Content "$PSScriptRoot\uitest.ps1"
# the helpers of uitest.ps1: window messages, hit list, checks and screenshots
Invoke-Expression (($head | Where-Object { $_ -match "^(Add-Type|\[U\]::|\`$script:ok|function (Check|Post|At|Hits|Find|Settle|Shot))" }) -join "`n")
$exe = "$root\target\uitest\release\Dictagram.exe"
$t = "$env:TEMP\dg_first"; Remove-Item $t -Recurse -Force -EA SilentlyContinue
New-Item -ItemType Directory -Force "$t\app", "$t\local", "$t\hits" | Out-Null
$env:APPDATA = "$t\app"; $env:LOCALAPPDATA = "$t\local"; $env:DG_HITS = "$t\hits"; Remove-Item Env:DICTAGRAM_MODELS -EA SilentlyContinue
# a desktop nobody sees has no screen to copy
function Snap() { try { Shot @args } catch {} }
function Names { @(Hits page.txt | ForEach-Object n) }
function Tap($name) { Settle; $h = Find $name; if (!$h) { $script:bad += "no control: $name  [$((Names) -join ' ')]"; return }; Post $script:page 0x202 0 (At $h.x $h.y); Start-Sleep -Milliseconds 900 }
function Start-App { $psi = New-Object Diagnostics.ProcessStartInfo $exe; $psi.UseShellExecute = $false; $p = [Diagnostics.Process]::Start($psi); Start-Sleep 3; $script:page = [U]::FindWindowW('DictagramSettings', [NullString]::Value); $p }

$app = Start-App
try {
  Check 'the first run opens by itself' ([U]::IsWindowVisible($script:page)) 'True'
  Check 'welcome step' ([bool]((Names) -contains 'Onboard(0)')) 'True'
  Snap $script:page 'first-live-0.png'
  Tap 'Onboard(0)'
  $picks = @(Names | Where-Object { $_ -like 'Pick(*' })
  Check 'models are offered' ($picks.Count -ge 2) 'True'
  Snap $script:page 'first-live-1.png'
  Tap $picks[0]; Tap $picks[0]
  Tap 'Onboard(4)'; Check 'show all lists more' (@(Names | Where-Object { $_ -like 'Pick(*' }).Count -ge $picks.Count) 'True'; Tap 'Onboard(4)'
  $began = Get-Date
  Tap 'Onboard(2)'
  Snap $script:page 'first-live-2.png'
  for ($i = 0; $i -lt 1500 -and (Names) -notcontains 'Onboard(5)'; $i++) { Start-Sleep -Milliseconds 500 }
  "download took $([int]((Get-Date) - $began).TotalSeconds) s"
  Check 'the lesson starts when all has arrived' ([bool]((Names) -contains 'Onboard(5)')) 'True'
  Start-Sleep 3; Snap $script:page 'first-live-3.png'
  $got = @(Get-ChildItem "$t\local\Dictagram\models" -Filter *.tzf -EA SilentlyContinue)
  Check 'the chosen models are on disk' ($got.Count -ge 2) 'True'
  "models: $($got.Name -join ', ')"
  $h = Find 'Onboard(5)'; Post $script:page 0x202 0 (At $h.x $h.y); Start-Sleep -Milliseconds 150; Snap $script:page 'first-live-4.png'
  Start-Sleep 2
  Check 'it turns into Settings' ([bool]((Names) -contains 'Tab(Dictation)')) 'True'
  Snap $script:page 'first-live-5.png'
} finally { if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() } }

Remove-Item "$t\hits\page.txt" -EA SilentlyContinue
$app = Start-App
try { Check 'the next start stays quiet in the tray' ([U]::IsWindowVisible($script:page)) 'False' } finally { if (!$app.HasExited) { $app.Kill() } }
"passed $script:ok, failed $($script:bad.Count)"
$script:bad
