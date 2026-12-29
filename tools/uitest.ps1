$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$exe = "$root\target\uitest\release\Dictagram.exe"
$t = "$env:TEMP\dg_ui"; Remove-Item $t -Recurse -Force -EA SilentlyContinue
$data = "$t\app\Dictagram"; New-Item -ItemType Directory -Force $data, "$t\hits", "$t\keep" | Out-Null
$real = "$env:LOCALAPPDATA\Dictagram\models"; $models = "$t\models"; New-Item -ItemType Directory $models, "$t\out" | Out-Null
Get-ChildItem $real -File | Where-Object { $_.Extension -ne '.part' } | ForEach-Object { if ($_.Extension -eq '.use') { Copy-Item $_.FullName $models } else { New-Item -ItemType HardLink -Path "$models\$($_.Name)" -Target $_.FullName | Out-Null } }
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
[IO.File]::WriteAllText("$data\history.tsv", "01-01 10:00`tfirst line`n01-01 10:01`tsecond line`n")
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type 'using System;using System.Runtime.InteropServices;public class U{[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowW(string c,string n);[DllImport("user32.dll")]public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);[DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);[DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int t,uint f);[DllImport("user32.dll")]public static extern IntPtr WindowFromPoint(P p);public struct P{public int X,Y;}public struct R{public int L,T,Rt,B;}}'
[U]::SetProcessDPIAware() | Out-Null
$script:ok = 0; $script:bad = @()
function Check($label, $got, $want) { if ("$got" -ceq "$want") { $script:ok++ } else { $script:bad += "$label : got '$got', wanted '$want'" } }
function Cfg($k) { if (!(Test-Path "$data\settings.txt")) { return '<none>' }; ((Get-Content "$data\settings.txt" -Encoding UTF8) | Where-Object { $_ -like "$k=*" }) -replace "^$k=", '' }
function Post($h, $m, $w, $l) { [U]::PostMessageW($h, $m, [IntPtr]$w, [IntPtr]$l) | Out-Null }
function At($x, $y) { ([int][double]$y -shl 16) -bor ([int][double]$x -band 0xffff) }
function Hits($file) { Get-Content "$t\hits\$file" -Encoding UTF8 | ForEach-Object { $p = $_ -split "`t"; [pscustomobject]@{ n = $p[0]; x = $p[1]; y = $p[2] } } }
function Find($name) { @(Hits page.txt | Where-Object { $_.n -ceq $name })[-1] }
function Settle { $a = ''; for ($i = 0; $i -lt 24; $i++) { Start-Sleep -Milliseconds 250; $b = Get-Content "$t\hits\page.txt" -Raw; if ($b -ceq $a) { return }; $a = $b } }
function Wheel([int]$d) { Post $script:page 0x20A ($d * 65536) 0; Settle }
function Hover($name) { $h = Find $name; Post $script:page 0x200 0 (At $h.x $h.y); Settle }
function Seen($h) { $r = New-Object U+R; [U]::GetWindowRect($script:page, [ref]$r) | Out-Null; $h -and [double]$h.y -gt 75 -and [double]$h.y -lt ($r.B - $r.T - 45) }
function Click($name) {
  Settle; $h = Find $name
  if ($name -notmatch '^(Win|Tab)\(' -and !(Seen $h)) { Wheel 12000; $h = Find $name; for ($i = 0; $i -lt 40 -and !(Seen $h); $i++) { Wheel -120; $h = Find $name } }
  if ($name -notmatch '^(Win|Tab)\(' -and !(Seen $h)) { $script:bad += "no control on the page: $name  [" + ((Hits page.txt | ForEach-Object n) -join ' ') + "]"; return }
  Post $script:page 0x202 0 (At $h.x $h.y); Start-Sleep -Milliseconds 550
}
function Pick($id) { $h = @(Hits menu.txt | Where-Object { $_.n -eq "$id" })[0]; if (!$h) { $script:bad += "no menu entry $id"; return }; Post $script:menu 0x202 0 (At $h.x $h.y); Start-Sleep -Milliseconds 550 }
function Open { [bool][U]::IsWindowVisible($script:menu) }
function Shot($h, $name) { Start-Sleep -Milliseconds 300; $r = New-Object U+R; [U]::GetWindowRect($h, [ref]$r) | Out-Null; $b = New-Object Drawing.Bitmap ($r.Rt - $r.L), ($r.B - $r.T); [Drawing.Graphics]::FromImage($b).CopyFromScreen($r.L, $r.T, 0, 0, $b.Size); $b.Save("$root\target\ui\$name"); $b.Dispose() }

Add-Type -AssemblyName System.Speech
Add-Type 'using System;using System.Runtime.InteropServices;using System.Text;public static class Drop{[DllImport("kernel32.dll")]static extern IntPtr GlobalAlloc(uint f,UIntPtr n);[DllImport("kernel32.dll")]static extern IntPtr GlobalLock(IntPtr h);[DllImport("kernel32.dll")]static extern bool GlobalUnlock(IntPtr h);[DllImport("user32.dll")]static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);public static void Send(IntPtr w,string f){var b=Encoding.Unicode.GetBytes(f+"\0\0");var h=GlobalAlloc(0x42,(UIntPtr)(uint)(20+b.Length));var p=GlobalLock(h);Marshal.WriteInt32(p,0,20);Marshal.WriteInt32(p,16,1);Marshal.Copy(b,0,IntPtr.Add(p,20),b.Length);GlobalUnlock(h);PostMessageW(w,0x233,h,IntPtr.Zero);}}'
New-Item -ItemType Directory -Force "$t\A", "$t\B" | Out-Null
$v = New-Object System.Speech.Synthesis.SpeechSynthesizer
$v.SetOutputToWaveFile("$t\A\first.wav"); $v.Speak('This is the first test file. It should become subtitles.')
$v.SetOutputToWaveFile("$t\B\second.wav"); $v.Speak('Here is the second recording, from another folder.'); $v.Dispose()
function Names { @(Hits page.txt | ForEach-Object n) }
function Ready { @(Names | Where-Object { $_ -like 'Unstage*' } | Select-Object -Unique).Count }
function Add($f) { [Drop]::Send($script:page, $f); Start-Sleep -Milliseconds 900 }
function Made { @(Get-ChildItem "$t\A", "$t\B" -Filter *.srt).Count }

Get-Process Dictagram -EA SilentlyContinue | Where-Object { $_.Path -eq $exe } | Stop-Process -Force; Start-Sleep -Milliseconds 800
$appData = $env:APPDATA
try {
  $env:APPDATA = "$t\app"; $env:DG_HITS = "$t\hits"
  $env:DICTAGRAM_MODELS = $models; $psi = New-Object Diagnostics.ProcessStartInfo $exe; $psi.UseShellExecute = $false; [Diagnostics.Process]::Start($psi) | Out-Null; Start-Sleep 2
  $main = [U]::FindWindowW('DictagramMain', [NullString]::Value)
  Post $main 0x8003 0 0; Start-Sleep 2
  $script:page = [U]::FindWindowW('DictagramSettings', [NullString]::Value)
  $script:menu = [U]::FindWindowW('DictagramMenu', [NullString]::Value)

  foreach ($k in 'ralt', 'caps', 'off', 'rctrl') { Click "TalkKey(`"$k`")"; Check "talk key $k" (Cfg talk_key) $k }
  foreach ($p in @(@('Mixed','mixed'), @('Paragraphs','paragraphs'), @('NoPeriod','no_period'), @('Digits','latin_digits'), @('Sounds','sounds'), @('Paste','paste'), @('Enter','enter'))) {
    $before = if ($p[1] -in 'mixed','paragraphs','paste') { 'true' } else { 'false' }
    $after = if ($before -eq 'true') { 'false' } else { 'true' }
    Click $p[0]; Check "$($p[0]) first click" (Cfg $p[1]) $after
    Click $p[0]; Check "$($p[0]) second click" (Cfg $p[1]) $before
  }
  foreach ($k in 'small', 'large', 'normal') { Click "PanelSize(`"$k`")"; Check "panel $k" (Cfg panel) $k }
  foreach ($k in 300, 0, 30) { Click "KeepReady($k)"; Check "keep ready $k" (Cfg keep_ready) $k }
  Click 'Shortcut'; Post $script:page 0x100 0x77 1; Start-Sleep -Milliseconds 700
  Check 'shortcut captured F8' "$(Cfg mods)/$(Cfg vk)" '0/119'
  Click 'Autostart'; Check 'autostart on' (Cfg autostart) 'true'
  Check 'autostart registry written' ([bool](Get-ItemProperty $run -Name Dictagram-uitest -EA SilentlyContinue)) 'True'
  Click 'Autostart'; Check 'autostart off' (Cfg autostart) 'false'
  Check 'autostart registry removed' ([bool](Get-ItemProperty $run -Name Dictagram-uitest -EA SilentlyContinue)) 'False'
  Click 'Mic'; Check 'mic menu opens' (Open) 'True'
  $devices = @(Hits menu.txt | Where-Object { [int]$_.n -gt 200 })
  if ($devices) { Pick 201; Check 'a microphone is chosen' ([bool](Cfg mic)) 'True'; Click 'Mic' }
  Pick 200; Check 'microphone back to default' (Cfg mic) ''
  Click 'Silence'; Pick 302; Check 'stop after silence' (Cfg auto_stop) '5'
  Click 'Silence'; Pick 300; Check 'stop after silence off' (Cfg auto_stop) '0'

  Click 'Language'; Check 'language menu opens' (Open) 'True'
  $subs = @(Hits menu.txt | Where-Object { [int]$_.n -ge 1000 })
  Check 'language menu lists the models' ($subs.Count -ge 2) 'True'
  foreach ($s in $subs[0..1]) {
    Pick $s.n
    Check 'menu stays open after choosing a model' (Open) 'True'
  }
  $first = Get-Content "$models\fa.use" -Raw
  Pick $subs[0].n; $second = Get-Content "$models\fa.use" -Raw
  Check 'choosing the other model changes it' ($first -cne $second) 'True'
  $lang = @(Hits menu.txt | Where-Object { [int]$_.n -gt 100 -and [int]$_.n -lt 200 })[0]
  Pick $lang.n; Check 'a language is chosen' ([bool](Cfg lang)) 'True'; Check 'menu closes' (Open) 'False'
  Click 'Language'; Pick 100; Check 'back to Auto-Detect' (Cfg lang) ''

  Click 'Tab(Files)'
  Click 'Format("vtt")'; Check 'add vtt' (Cfg formats) 'srt,vtt'
  Click 'Format("srt")'; Check 'drop srt' (Cfg formats) 'vtt'
  Click 'Format("vtt")'; Check 'the last format stays' (Cfg formats) 'vtt'
  foreach ($k in 'Short', 'Words', 'Standard') { Click "Subs($k)"; Check "subtitle style $k" (Cfg subtitles) $k.ToLower() }
  Click 'FileLangs'; Check 'file language menu opens' (Open) 'True'
  Pick 501; Check 'a file language is ticked' ([bool](Cfg file_langs)) 'True'; Check 'file menu stays open' (Open) 'True'
  Pick 500; Check 'files back to Auto-Detect' (Cfg file_langs) ''; Check 'file menu closes' (Open) 'False'

  Click 'Tab(Languages)'
  Settle
  $codes = @(Names | Where-Object { $_ -like 'Archive(*' } | ForEach-Object { ($_ -split '"')[1] } | Select-Object -Unique)
  Check 'installed languages can be archived' ($codes.Count -ge 2) 'True'
  foreach ($code in $codes) {
    Click "Archive(`"$code`")"; Check "archive $code" (Cfg archived) $code
    Click "Archive(`"$code`")"; Check "bring back $code" (Cfg archived) ''
  }
  Click 'Select("en")'; Check 'select English' (Cfg lang) 'en'
  Click 'Auto'; Check 'select Auto-Detect' (Cfg lang) ''
  Wheel 12000
  $use = @(Hits page.txt | Where-Object { $_.n -like 'Use("fa"*' } | ForEach-Object n | Select-Object -Unique)
  Check 'both Persian models can be chosen' $use.Count 2
  $seen = foreach ($u in $use) { Click $u; Get-Content "$models\fa.use" -Raw }
  Check 'each choice writes its own model' (@($seen | Select-Object -Unique).Count) 2
  foreach ($c in 'p', 'e') { Post $script:page 0x102 ([int][char]$c) 1; Start-Sleep -Milliseconds 300 }
  Check 'search narrows the list' (@(Hits page.txt | Where-Object { $_.n -ceq 'Archive("en")' }).Count) 0
  Post $script:page 0x100 0x1B 1; Start-Sleep -Milliseconds 600
  Check 'Escape clears the search, window stays' ([U]::IsWindowVisible($script:page)) 'True'

  Click 'Tab(History)'
  Click 'Entry(0)'; Check 'click a line copies it' (Get-Content "$t\hits\clipboard.txt" -Raw) 'second line'
  [IO.File]::WriteAllText("$t\hits\pick.txt", "$t\export.txt"); Click 'Export'; Check 'history exported' ([bool]((Get-Content "$t\export.txt" -Raw) -match 'first line')) 'True'
  Wheel 12000; Hover 'Entry(0)'; Click 'Forget(0)'; Check 'delete one line' ((Get-Content "$data\history.tsv") -join '|') "01-01 10:00`tfirst line"
  Click 'KeepHistory'; Check 'history off' (Cfg history) 'false'; Click 'KeepHistory'; Check 'history on' (Cfg history) 'true'
  Click 'ClearHistory'; Check 'one click only arms Clear' (@(Get-Content "$data\history.tsv").Count) 1
  Hover 'ClearHistory'; Click 'ClearHistory'; Click 'ClearHistory'; Check 'second click clears' (@(Get-Content "$data\history.tsv").Count) 0

  Click 'Tab(Dictation)'; Click 'Mixed'; Click 'TalkKey("ralt")'
  Click 'Reset'; Check 'one click only arms Reset' (Cfg talk_key) 'ralt'
  Wheel -12000; Hover 'Reset'; $a=Find 'Reset'; Click 'Reset'; $b=Find 'Reset'; "reset row y: $($a.y) then $($b.y)"; Click 'Reset'; Check 'reset restores defaults' "$(Cfg talk_key)/$(Cfg mixed)/$(Cfg formats)/$(Cfg vk)" 'rctrl/true/srt/32'
  Click 'Tab(Files)'
  Add "$t\A\first.wav"; Check 'one file waits' (Ready) 1
  Add "$t\B\second.wav"; Add "$t\A\first.wav"; Check 'two folders, no repeats' (Ready) 2
  Start-Sleep 4; Check 'nothing runs before Start' (Made) 0
  Click 'Unstage(1)'; Check 'one taken off' (Ready) 1
  Click 'ClearStaged'; Check 'Clear empties the list' (Ready) 0
  [IO.File]::WriteAllText("$t\hits\pick.txt", "$t\B\second.wav"); Click 'File'; Check 'the file picker adds' (Ready) 1
  [IO.File]::WriteAllText("$t\hits\pick.txt", "$t\out"); Click 'OutPick'; Check 'folder chosen' (Cfg out_dir) "$t\out"
  foreach ($f in 'vtt', 'txt', 'lrc', 'json') { Click "Format(`"$f`")" }
  Click 'Start'
  for ($i = 0; $i -lt 60 -and @(Get-ChildItem "$t\out").Count -lt 5; $i++) { Start-Sleep 1 }
  Check 'all five formats written' ((Get-ChildItem "$t\out" | ForEach-Object Extension | Sort-Object) -join ' ') '.json .lrc .srt .txt .vtt'
  Check 'the text is what was said' ([bool]((Get-Content "$t\out\second.txt" -Raw) -match 'second')) 'True'
  Click 'OutHere'; Check 'next to the file again' (Cfg out_dir) ''
  Click 'Tab(About)'
  Click 'AutoUpdate(false)'; Check 'updates set to manual' (Cfg auto_update) 'false'
  Click 'AutoUpdate(true)'; Check 'updates set to automatic' (Cfg auto_update) 'true'
  Remove-Item "$t\hits\update.txt" -EA SilentlyContinue; Click 'UpdateCheck'; Check 'Check now asks for a new version' (Get-Content "$t\hits\update.txt" -EA SilentlyContinue) 'check'
  foreach ($u in 'https://the-evilenor.vercel.app/support', 'https://huggingface.co/TelegramMessenger/TinyASR', 'https://github.com/dkaraush/tinyasr', 'https://the-evilenor.vercel.app', 'https://github.com/Evilenor', 'https://x.com/evilenor0', 'https://t.me/TheEvilenor', 'https://github.com/Evilenor/Dictagram') {
    Click "Web(`"$u`")"; Check "opens $u" (Get-Content "$t\hits\opened.txt" -EA SilentlyContinue) $u
  }
  Click 'Win(2)'; Check 'close button hides the window' ([U]::IsWindowVisible($script:page)) 'False'
} finally {
  Get-Process Dictagram -EA SilentlyContinue | Where-Object { $_.Path -eq $exe } | Stop-Process -Force; Start-Sleep -Milliseconds 800
  $env:APPDATA = $appData; Remove-Item Env:DG_HITS -EA SilentlyContinue
  Remove-ItemProperty $run -Name Dictagram-uitest -EA SilentlyContinue; Remove-Item Env:DICTAGRAM_MODELS -EA SilentlyContinue
  "passed $script:ok, failed $($script:bad.Count)"
  $script:bad
}
