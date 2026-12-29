# What the installer does to a PC, tried in a folder of its own. Runs unseen:
#   cargo build --release
#   cargo build --release --features uitest --target-dir target\uitest
#   cd setup; cargo build --release --features uitest --target-dir target\uitest; cd ..
#   tools\uitest-run.ps1 setup-test.ps1
# The test build asks for no admin rights: folders and registry keys are stand-ins.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$setup = "$root\setup\target\uitest\release\Dictagram-Setup.exe"
$app = "$root\target\uitest\release\Dictagram.exe"
$packed = "$root\target\release\Dictagram.exe"
$t = "$env:TEMP\dg_setup_test"; Remove-Item $t -Recurse -Force -EA SilentlyContinue
$dir = "$t\The Evilenor\Dictagram"; $exe = "$dir\Dictagram.exe"
$key = 'HKCU:\Software\Dictagram-uitest'; Remove-Item $key -Recurse -Force -EA SilentlyContinue
New-Item -ItemType Directory -Force "$t\The Evilenor\Lyrica", "$t\none", "$t\data", "$t\hits" | Out-Null
'mine' | Set-Content "$t\The Evilenor\Lyrica\keep.txt"
$env:DG_SETUP_ROOT = $t

$script:ok = 0; $script:bad = @()
function Check($label, $good, $seen) { if ($good) { $script:ok++; "  ok    $label" } else { $script:bad += "$label  [$seen]"; "  FAIL  $label  [$seen]" } }
function Run($file, [string[]]$with) { $p = Start-Process $file -ArgumentList $with -PassThru -Wait; $p.ExitCode }
function Value($k, $n) { (Get-ItemProperty "$key\$k" -EA SilentlyContinue).$n }
function Setting { @(Get-Content "$t\settings.txt" -EA SilentlyContinue | Where-Object { $_ -like 'autostart=*' }) -join ',' }
function Target($lnk) { (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath }
function Same($a, $b) { (Get-FileHash $a).Hash -eq (Get-FileHash $b).Hash }

'== a first install'
Check 'it succeeds' ((Run $setup '--quiet') -eq 0) 'exit code'
Check 'the app is the one that was built' ((Test-Path $exe) -and (Same $exe $packed)) 'missing or different'
Check 'an uninstaller sits beside it' (Test-Path "$dir\uninstall.exe") 'missing'
Check 'Start menu shortcut opens it' ((Target "$t\start\Dictagram.lnk") -eq $exe) (Target "$t\start\Dictagram.lnk")
Check 'Desktop shortcut opens it' ((Target "$t\desktop\Dictagram.lnk") -eq $exe) (Target "$t\desktop\Dictagram.lnk")
Check 'listed in Apps with its publisher' ((Value 'Uninstall' 'DisplayName') -eq 'Dictagram' -and (Value 'Uninstall' 'Publisher') -eq 'The Evilenor') (Value 'Uninstall' 'Publisher')
Check 'Apps can remove it' ((Value 'Uninstall' 'UninstallString') -eq "`"$dir\uninstall.exe`" --uninstall") (Value 'Uninstall' 'UninstallString')
Check 'starts with Windows' ((Value 'Run' 'Dictagram') -eq "`"$exe`"" -and (Setting) -eq 'autostart=true') "$(Value 'Run' 'Dictagram') $(Setting)"
Check 'nothing half written is left' (!(Test-Path "$dir\Dictagram.new")) 'Dictagram.new'

'== an update keeps your choices'
Remove-Item "$t\desktop\Dictagram.lnk"
"lang=fa`nautostart=false`nmixed=true" | Set-Content "$t\settings.txt"
Check 'it succeeds' ((Run $setup '--quiet') -eq 0) 'exit code'
Check 'a removed Desktop shortcut stays removed' (!(Test-Path "$t\desktop\Dictagram.lnk")) 'it came back'
Check 'startup stays off' (!(Value 'Run' 'Dictagram') -and (Setting) -eq 'autostart=false') "$(Value 'Run' 'Dictagram') $(Setting)"
Check 'other settings are untouched' ((Get-Content "$t\settings.txt") -contains 'lang=fa') (Get-Content "$t\settings.txt")

"== Task Manager's switch-off is respected"
"autostart=true" | Set-Content "$t\settings.txt"
New-Item "$key\Approved" -Force | Out-Null
New-ItemProperty "$key\Approved" -Name Dictagram -PropertyType Binary -Value ([byte[]](3,0,0,0,0,0,0,0,0,0,0,0)) -Force | Out-Null
Check 'it succeeds' ((Run $setup '--quiet') -eq 0) 'exit code'
Check 'startup is not switched back on' (!(Value 'Run' 'Dictagram') -and (Setting) -eq 'autostart=false') "$(Value 'Run' 'Dictagram') $(Setting)"
Remove-Item "$key\Approved" -Recurse -Force

'== an update while Dictagram is running'
Copy-Item $app $exe -Force
$psi = New-Object Diagnostics.ProcessStartInfo $exe; $psi.UseShellExecute = $false
$psi.EnvironmentVariables['APPDATA'] = "$t\data"; $psi.EnvironmentVariables['DG_HITS'] = "$t\hits"; $psi.EnvironmentVariables['DICTAGRAM_MODELS'] = "$t\none"
$running = [Diagnostics.Process]::Start($psi); $null = $running.Handle
Start-Sleep 3
Check 'the old copy is up' (!$running.HasExited) 'it closed by itself'
Check 'it succeeds' ((Run $setup '--quiet') -eq 0) 'exit code'
$gone = $running.WaitForExit(2000)
Check 'the running copy quit by itself, not killed' ($gone -and $running.ExitCode -eq 0) "exited=$gone code=$(if ($gone) { $running.ExitCode })"
Check 'the file is replaced' (Same $exe $packed) 'still the old one'
Check 'and Dictagram is opened again' ((Get-Content "$t\launched.txt" -EA SilentlyContinue) -eq $exe) 'not reopened'
if (!$gone) { $running.Kill() }

'== a locked file gives an error, not half an install'
$hold = [IO.File]::Open($exe, 'Open', 'Read', 'Read')
Check 'it reports failure' ((Run $setup '--quiet') -eq 1) 'claimed success'
$hold.Dispose()
Check 'nothing half written is left behind' (!(Test-Path "$dir\Dictagram.new")) 'Dictagram.new'
Check 'the installed app is still whole' (Same $exe $packed) 'damaged'
Check 'and the next try works' ((Run $setup '--quiet') -eq 0) 'exit code'

'== removing it'
"autostart=true`nlang=fa" | Set-Content "$t\settings.txt"
$null = Run $setup '--quiet'
Check 'it succeeds, run as Apps runs it' ((Run "$dir\uninstall.exe" @('--uninstall', '--quiet')) -eq 0) 'exit code'
Check 'the program folder is gone at once' (!(Test-Path $dir)) ((Get-ChildItem $dir -EA SilentlyContinue).Name -join ' ')
Check "other programs' folders stay" (Test-Path "$t\The Evilenor\Lyrica\keep.txt") 'Lyrica was touched'
Check 'shortcuts are gone' (!(Test-Path "$t\start\Dictagram.lnk") -and !(Test-Path "$t\desktop\Dictagram.lnk")) 'left behind'
Check 'the Apps entry and startup entry are gone' (!(Test-Path "$key\Uninstall") -and !(Value 'Run' 'Dictagram')) 'left behind'
Check 'your settings are kept' ((Get-Content "$t\settings.txt") -contains 'lang=fa') 'lost'
Remove-Item "$t\The Evilenor\Lyrica" -Recurse -Force
$null = Run $setup '--quiet'; $null = Run "$dir\uninstall.exe" @('--uninstall', '--quiet')
Check 'with nothing else there, The Evilenor folder goes too' (!(Test-Path "$t\The Evilenor")) 'left behind'

Remove-Item $key -Recurse -Force -EA SilentlyContinue
Remove-Item "$env:TEMP\dictagram-uninstall-*.old" -Force -EA SilentlyContinue
"passed $script:ok, failed $($script:bad.Count)"
$script:bad
