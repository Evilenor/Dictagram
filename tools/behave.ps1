# What each choice actually does to a dictation and to a transcribed file. Runs unseen:
#   cargo build --release --features uitest --target-dir target\uitest
#   python tools\fetch_samples.py target\samples 2
#   tools\uitest-run.ps1 behave.ps1
# The test build hears files instead of the microphone, and writes down keys, sounds and notices instead of doing them.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$exe = "$root\target\uitest\release\Dictagram.exe"
$t = "$env:TEMP\dg_behave"; Remove-Item $t -Recurse -Force -EA SilentlyContinue
$data = "$t\app\Dictagram"; $hits = "$t\hits"; $models = "$t\models"; $wav = "$t\wav"
New-Item -ItemType Directory -Force $data, $hits, $models, $wav | Out-Null
Get-ChildItem "$env:LOCALAPPDATA\Dictagram\models" -File | Where-Object { $_.Extension -ne '.part' } | ForEach-Object {
  if ($_.Extension -eq '.use') { Copy-Item $_.FullName $models } else { New-Item -ItemType HardLink -Path "$models\$($_.Name)" -Target $_.FullName | Out-Null }
}
Add-Type 'using System;using System.Runtime.InteropServices;using System.Text;public class U{[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowW(string c,string n);[DllImport("user32.dll")]public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);[DllImport("user32.dll")]public static extern IntPtr SendMessageTimeoutW(IntPtr h,uint m,IntPtr w,IntPtr l,uint f,uint ms,out IntPtr r);[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);public struct R{public int L,T,Rt,B;}[DllImport("kernel32.dll")]static extern IntPtr GlobalAlloc(uint f,UIntPtr n);[DllImport("kernel32.dll")]static extern IntPtr GlobalLock(IntPtr h);[DllImport("kernel32.dll")]static extern bool GlobalUnlock(IntPtr h);public static void Drop(IntPtr w,string f){var b=Encoding.Unicode.GetBytes(f+"\0\0");var h=GlobalAlloc(0x42,(UIntPtr)(uint)(20+b.Length));var p=GlobalLock(h);Marshal.WriteInt32(p,0,20);Marshal.WriteInt32(p,16,1);Marshal.Copy(b,0,IntPtr.Add(p,20),b.Length);GlobalUnlock(h);PostMessageW(w,0x233,h,IntPtr.Zero);}}'
[U]::SetProcessDPIAware() | Out-Null

Add-Type -AssemblyName System.Speech
$v = New-Object System.Speech.Synthesis.SpeechSynthesizer
$v.SetOutputToWaveFile("$wav\en.wav"); $v.Speak('Please send the report to the whole team tomorrow morning.')
$v.SetOutputToWaveFile("$wav\long.wav"); $v.Speak('The first meeting starts at nine in the morning, and everyone on the team should be there before it begins. After lunch we will look at the budget for the next year and decide what we can afford. Please bring your notes, your questions, and a lot of patience, because this is going to take a while.'); $v.Dispose()
foreach ($f in 'fa_00', 'fa_01', 'tr_00', 'az_00') { Copy-Item "$root\target\samples\$f.wav" $wav }
python "$root\tools\join_wavs.py" "$wav\mixed.wav" "$wav\en.wav" "$wav\fa_00.wav"

$script:ok = 0; $script:bad = @()
function Check($label, $good, $seen) { if ($good) { $script:ok++; "  ok    $label" } else { $script:bad += "$label  [$seen]"; "  FAIL  $label  [$seen]" } }
function Case($name, $block) { if ($env:DG_CASE -and $name -notmatch $env:DG_CASE) { return }; "== $name"; try { . $block } catch { $script:bad += "$name threw: $_"; "  FAIL  threw: $_" } }
function Seconds($f) { $b = [IO.File]::ReadAllBytes($f); ($b.Length - 44) / [BitConverter]::ToInt32($b, 28) }
function Kill-Test { Get-Process Dictagram -EA SilentlyContinue | Where-Object { $_.Path -eq $exe } | Stop-Process -Force; Start-Sleep -Milliseconds 600 }
function Boot([hashtable]$set = @{}, [scriptblock]$before = $null) {
  Kill-Test
  Remove-Item "$hits\*", "$data\history.tsv", "$data\words.txt" -Force -EA SilentlyContinue
  $c = [ordered]@{ mods = 6; vk = 32; lang = ''; mixed = 'true'; paragraphs = 'true'; paste = 'true'; enter = 'false'; autostart = 'false'; auto_stop = 0; mic = ''; history = 'true'; subtitles = 'standard'; archived = ''; file_langs = ''; formats = 'srt'; talk_key = 'rctrl'; panel = 'normal'; sounds = 'false'; no_period = 'false'; latin_digits = 'false'; keep_ready = 30; out_dir = '' }
  foreach ($k in $set.Keys) { $c[$k] = $set[$k] }
  [IO.File]::WriteAllText("$data\settings.txt", (($c.Keys | ForEach-Object { "$_=$($c[$_])" }) -join "`n") + "`n")
  if ($before) { & $before }
  $psi = New-Object Diagnostics.ProcessStartInfo $exe; $psi.UseShellExecute = $false
  $script:app = [Diagnostics.Process]::Start($psi)
  for ($i = 0; $i -lt 50; $i++) { Start-Sleep -Milliseconds 200; $script:main = [U]::FindWindowW('DictagramMain', [NullString]::Value); if ($script:main -ne [IntPtr]::Zero) { break } }
  Start-Sleep -Milliseconds 500
}
function Post($h, $m, $w, $l = 0) { [U]::PostMessageW($h, $m, [IntPtr]$w, [IntPtr]$l) | Out-Null }
function Ctrl($what) { Post $script:main 0x8004 $what }
function Tap { Ctrl 1; Start-Sleep -Milliseconds 100; Ctrl 0 }
function Toggle { Post $script:main 0x312 1 }
function Esc { Post $script:main 0x312 2 }
function Shown { [U]::IsWindowVisible($script:main) }
function Alive { $r = [IntPtr]::Zero; !$script:app.HasExited -and [U]::SendMessageTimeoutW($script:main, 0, [IntPtr]::Zero, [IntPtr]::Zero, 2, 2000, [ref]$r) -ne [IntPtr]::Zero }
function Say($name) { [IO.File]::WriteAllText("$hits\mic.txt", "$wav\$name.wav") }
function Read-Hit($f) { if (Test-Path "$hits\$f") { [string](Get-Content "$hits\$f" -Raw -Encoding UTF8) } else { '' } }
function Got { if (Test-Path "$hits\delivered.txt") { @(Get-Content "$hits\delivered.txt" -Encoding UTF8) } else { @() } }
function Wait-Got($n, $sec = 25) { for ($i = 0; $i -lt $sec * 10 -and @(Got).Count -lt $n; $i++) { Start-Sleep -Milliseconds 100 }; Start-Sleep -Milliseconds 400 }
function Hold($name) { Say $name; Ctrl 1; Start-Sleep -Seconds ([math]::Ceiling((Seconds "$wav\$name.wav") + 0.3)); Ctrl 0 }
function Dictate($name) { $n = @(Got).Count; Hold $name; Wait-Got ($n + 1); $all = @(Got); if ($all.Count -gt $n) { $all[-1] -replace '^\[|\]$' } else { '<nothing>' } }
function Lines { if (Test-Path "$data\history.tsv") { @(Get-Content "$data\history.tsv").Count } else { 0 } }
function Press($name) {
  $h = @((Read-Hit 'panel.txt') -split "`n" | Where-Object { $_ -like "$name`t*" })[0]
  if (!$h) { $script:bad += "panel has no $name button"; return }
  $p = $h -split "`t"; Post $script:main 0x202 0 (([int][double]$p[2] -shl 16) -bor ([int][double]$p[1] -band 0xffff))
}

try {
$appData = $env:APPDATA; $env:APPDATA = "$t\app"; $env:DG_HITS = $hits; $env:DICTAGRAM_MODELS = $models
$script:plain = ''

Case 'hold to talk' {
  Boot
  $script:plain = Dictate 'en'
  Check 'the sentence arrives' ($plain -match 'report' -and $plain -match 'team') $plain
  Check 'it is pasted with Ctrl+V' ((Read-Hit 'keys.txt') -match '17\+ 86\+ 86- 17- $') (Read-Hit 'keys.txt')
  Check 'it is kept in History' ((Lines) -eq 1) (Lines)
  Check 'the panel closes by itself' (!(Shown)) 'still shown'
  Check 'no sound while Sounds is off' (!(Read-Hit 'ticks.txt')) (Read-Hit 'ticks.txt')
  $second = Dictate 'en'
  Check 'the next sentence starts with a space' ($second.StartsWith(' ')) "'$second'"
}
Case 'ways to stop or throw away' {
  Boot
  Say 'en'; Ctrl 1; Start-Sleep 2; Esc; Ctrl 0; Start-Sleep 4
  Check 'Escape throws it away' (@(Got).Count -eq 0 -and !(Shown) -and (Lines) -eq 0) "$(Got)"
  Ctrl 1; Start-Sleep -Milliseconds 100; Ctrl 0; Start-Sleep -Milliseconds 1500
  Check 'one short tap does nothing' (@(Got).Count -eq 0 -and !(Shown)) "$(Got)"
  Ctrl 1; Start-Sleep -Milliseconds 800; Ctrl 2; Start-Sleep 3
  Check 'Ctrl used with another key cancels' (@(Got).Count -eq 0 -and !(Shown)) "$(Got)"
  Say 'en'; Tap; Start-Sleep -Milliseconds 150; Tap; Start-Sleep 5
  Check 'double tap stays listening hands-free' ((Shown) -and @(Got).Count -eq 0) "shown=$(Shown) $(Got)"
  Tap; Wait-Got 1
  Check 'a tap ends hands-free' (@(Got).Count -eq 1) "$(Got)"
  Ctrl 3; Start-Sleep -Milliseconds 500; Ctrl 0; Start-Sleep 5
  Check 'Shift keeps it open' (Shown) 'closed'
  Tap; Wait-Got 2
  Check 'and a tap ends it' (@(Got).Count -eq 2) "$(Got)"
}
Case 'buttons on the panel' {
  Boot
  Say 'en'; Toggle; Start-Sleep 2; Press 'Cancel'; Start-Sleep 3
  Check 'X closes at once and keeps nothing' (!(Shown) -and @(Got).Count -eq 0 -and (Alive)) "shown=$(Shown)"
  Say 'en'; Toggle; Start-Sleep 2; Press 'Pause'; Start-Sleep 3
  Check 'Pause keeps the panel' ((Shown) -and @(Got).Count -eq 0 -and (Alive)) "shown=$(Shown)"
  Press 'Pause'; Start-Sleep 4; Press 'Send'; Wait-Got 1
  Check 'Send after a pause delivers everything' ("$(Got)" -match 'team') "$(Got)"
  Say 'en'; Toggle; Start-Sleep 6; Remove-Item "$hits\keys.txt" -EA SilentlyContinue; Press 'Copy'; Start-Sleep -Milliseconds 700
  Check 'Copy puts the words on the clipboard without pasting' ((Read-Hit 'clipboard.txt') -match 'report' -and !(Read-Hit 'keys.txt') -and (Shown)) (Read-Hit 'clipboard.txt')
  Press 'Language'; Start-Sleep 1
  $menu = [U]::FindWindowW('DictagramMenu', [NullString]::Value)
  Check 'the language button opens its menu' ([U]::IsWindowVisible($menu)) 'no menu'
  Esc; Start-Sleep 1
  Check 'Escape closes the menu first, not the dictation' (![U]::IsWindowVisible($menu) -and (Shown)) "shown=$(Shown)"
  Press 'Gear'; Start-Sleep 2
  $page = [U]::FindWindowW('DictagramSettings', [NullString]::Value)
  Check 'the gear opens Settings' ([U]::IsWindowVisible($page) -and (Alive)) 'no settings'
}
Case 'speaking again while the last one is still being written' {
  Boot
  Hold 'long'; Hold 'en'; Wait-Got 2 60
  $all = @(Got)
  Check 'both arrive, in order' ($all.Count -eq 2 -and $all[0] -match 'budget' -and $all[1] -match 'report') "$all"
}
Case 'fifteen quick open and close' {
  Boot
  Say 'en'; foreach ($i in 1..15) { Toggle; Start-Sleep -Milliseconds 120; Esc; Start-Sleep -Milliseconds 60 }
  Start-Sleep 3
  Check 'still answering, nothing left open' ((Alive) -and !(Shown) -and @(Got).Count -eq 0) "shown=$(Shown) got=$(@(Got).Count)"
  $after = Dictate 'en'
  Check 'the next dictation is complete' ($after -match 'report' -and $after -match 'morning') $after
}
Case 'output choices' {
  Boot @{ paste = 'false' }
  $x = Dictate 'en'
  Check 'Paste off: copied, never typed' ($x -match 'report' -and !(Read-Hit 'keys.txt')) (Read-Hit 'keys.txt')
  Check 'Paste off: the note says where it went' ((Read-Hit 'toast.txt') -match 'Copied') (Read-Hit 'toast.txt')
  Boot; [IO.File]::WriteAllText("$hits\no_target", '')
  $x = Dictate 'en'
  Check 'nothing takes text: copied with a note, no keys' ($x -match 'report' -and !(Read-Hit 'keys.txt') -and (Read-Hit 'toast.txt') -match 'Ctrl \+ V') (Read-Hit 'keys.txt')
  Remove-Item "$hits\no_target"
  Boot @{ enter = 'true' }; [IO.File]::WriteAllText("$hits\blind", '')
  $x = Dictate 'en'
  Check 'keyboard unknown: typed, no Return, note says Ctrl+V' ((Read-Hit 'keys.txt') -match '86- 17- $' -and (Read-Hit 'toast.txt') -match 'Press Ctrl \+ V') "$(Read-Hit 'keys.txt') / $(Read-Hit 'toast.txt')"
  Remove-Item "$hits\blind"
  Boot @{ enter = 'true' }
  $x = Dictate 'en'
  Check 'Enter on: Return follows the paste' ((Read-Hit 'keys.txt') -match '86- 17- 13\+ 13- $') (Read-Hit 'keys.txt')
  Boot @{ no_period = 'true' }
  $x = Dictate 'en'
  Check 'No final period: the default has one' ($plain.TrimEnd().EndsWith('.')) $plain
  Check 'No final period: gone when on' (!$x.TrimEnd().EndsWith('.') -and $x -match 'morning') $x
  Boot @{ history = 'false' }
  $x = Dictate 'en'
  Check 'History off: nothing is kept' ($x -match 'report' -and (Lines) -eq 0) (Lines)
  Boot @{ sounds = 'true' }
  $x = Dictate 'en'
  Check 'Sounds on: one at the start, one at the end' ((Read-Hit 'ticks.txt') -eq 'start end ') (Read-Hit 'ticks.txt')
  Boot; [IO.File]::WriteAllText("$data\words.txt", "report = REPORTX`n")
  $x = Dictate 'en'
  Check 'My words: a replacement rule is applied' ($x -cmatch 'REPORTX') $x
}
Case 'stop after silence' {
  Boot @{ auto_stop = 5 }
  Say 'en'; $sw = [Diagnostics.Stopwatch]::StartNew(); Toggle; Wait-Got 1 30
  $long = Seconds "$wav\en.wav"
  Check '5 s of silence ends hands-free' (@(Got).Count -eq 1 -and $sw.Elapsed.TotalSeconds -ge $long + 3.5 -and $sw.Elapsed.TotalSeconds -le $long + 10) ("{0:0.0} s, sound {1:0.0} s" -f $sw.Elapsed.TotalSeconds, $long)
  Boot
  Say 'en'; Toggle; Start-Sleep 14
  Check 'Off: silence never ends it' ((Shown) -and @(Got).Count -eq 0) "shown=$(Shown)"
  Esc
}
Case 'panel size' {
  $w = @{}
  foreach ($s in 'small', 'normal', 'large') {
    Boot @{ panel = $s }; Say 'en'; Toggle; Start-Sleep -Milliseconds 900
    $r = New-Object U+R; [U]::GetWindowRect($script:main, [ref]$r) | Out-Null; $w[$s] = $r.Rt - $r.L; Esc
  }
  Check 'small < normal < large' ($w.small -lt $w.normal -and $w.normal -lt $w.large) "$($w.small) $($w.normal) $($w.large)"
}
Case 'languages' {
  Boot
  $fa = Dictate 'fa_00'
  Check 'Auto: Persian speech gives Persian text' ($fa -match '[\u0600-\u06FF]{3}') $fa
  if (Test-Path "$models\tr-az.tzf") {
    $tr = Dictate 'tr_00'
    Check 'Auto: Turkish speech gives Turkish text' ($tr -cmatch '[\u0131\u015F\u011F\u0130\u015E]') $tr
  } else { '  skip  Turkish speech: its model is not installed' }
  $mix = Dictate 'mixed'
  Check 'Auto: English then Persian in one breath keeps both' ($mix -match 'report' -and $mix -match '[\u0600-\u06FF]{3}') $mix
  Boot @{ archived = 'tr,az' }
  $tr = Dictate 'tr_00'
  Check 'archived Turkish is never written' ($tr -cnotmatch '[\u0131\u015F\u011F\u0130\u015E]') $tr
  Boot @{ lang = 'fa' }
  $fa = Dictate 'fa_01'
  Check 'Persian chosen: Persian text' ($fa -match '[\u0600-\u06FF]{3}') $fa
}
Case 'the screen is kept on only while working' {
  Boot
  Say 'en'; Toggle; Start-Sleep 2
  Check 'held while listening' ((Read-Hit 'awake.txt') -eq 'on ') (Read-Hit 'awake.txt')
  Esc; Start-Sleep 2
  Check 'released afterwards' ((Read-Hit 'awake.txt') -eq 'on off ') (Read-Hit 'awake.txt')
}
Case 'memory is given back' {
  Boot @{ keep_ready = 30 }
  $x = Dictate 'en'; $script:app.Refresh(); $before = $script:app.PrivateMemorySize64 / 1MB
  Start-Sleep 36; $script:app.Refresh(); $after = $script:app.PrivateMemorySize64 / 1MB
  Check 'models unload after 30 s' ($before - $after -gt 60) ("{0:0} MB then {1:0} MB" -f $before, $after)
  "        memory: {0:0} MB while ready, {1:0} MB after" -f $before, $after
  $x = Dictate 'en'
  Check 'and load again when needed' ($x -match 'report') $x
}
function Spot($name) { @((Read-Hit 'page.txt') -split "`n" | Where-Object { $_.StartsWith("$name`t") })[-1] }
function Seen($h) { if (!$h) { return $false }; $r = New-Object U+R; [U]::GetWindowRect($script:page, [ref]$r) | Out-Null; $y = [double]($h -split "`t")[2]; $y -gt 75 -and $y -lt ($r.B - $r.T - 45) }
function Wheel([int]$d) { Post $script:page 0x20A ($d * 65536) 0; Start-Sleep -Milliseconds 450 }
function Click($name) {
  Start-Sleep -Milliseconds 700
  $h = Spot $name
  if ($name -notmatch '^(Win|Tab)\(' -and !(Seen $h)) { Wheel 12000; $h = Spot $name; for ($i = 0; $i -lt 40 -and !(Seen $h); $i++) { Wheel -120; $h = Spot $name } }
  if (!$h) { $script:bad += "no control: $name"; return }
  $p = $h -split "`t"; $at = ([int][double]$p[2] -shl 16) -bor ([int][double]$p[1] -band 0xffff)
  # as a hand does it: the pointer arrives, then the button comes up
  Post $script:page 0x200 0 $at; Start-Sleep -Milliseconds 150; Post $script:page 0x202 0 $at; Start-Sleep -Milliseconds 600
}
function Transcribe($name, $expect, $set) {
  Boot $set
  $dir = "$t\files-$(Get-Random)"; New-Item -ItemType Directory $dir | Out-Null; Copy-Item "$wav\$name.wav" $dir
  Post $script:main 0x8003 0; Start-Sleep 2
  $script:page = [U]::FindWindowW('DictagramSettings', [NullString]::Value)
  Click 'Tab(Files)'; [U]::Drop($script:page, "$dir\$name.wav"); Start-Sleep 1; Click 'Start'
  for ($i = 0; $i -lt 90 -and @(Get-ChildItem $dir -Exclude *.wav -File -Recurse).Count -lt $expect; $i++) { Start-Sleep 1 }
  Start-Sleep 1; $dir
}
function Cues($file) {
  $blocks = ([IO.File]::ReadAllText($file) -replace "`r", '').Trim() -split "`n`n+"
  foreach ($b in $blocks) {
    $l = $b -split "`n"; $at = @($l | Where-Object { $_ -match '-->' })[0]; if (!$at) { continue }
    $times = $at -split ' --> ' | ForEach-Object { [TimeSpan]::Parse($_.Replace(',', '.')).TotalSeconds }
    $text = @($l[([array]::IndexOf($l, $at) + 1)..($l.Count - 1)])
    [pscustomobject]@{ from = $times[0]; to = $times[1]; lines = $text.Count; text = ($text -join ' ') }
  }
}
function Ordered($c) { $last = 0.0; foreach ($q in $c) { if ($q.to -le $q.from -or $q.from -lt $last - 0.001) { return $false }; $last = $q.to }; $true }
Case 'files: every format' {
  $d = Transcribe 'long' 5 @{ formats = 'srt,vtt,txt,lrc,json' }
  $std = @(Cues "$d\long.srt")
  Check 'SRT: times in order, never overlapping' ($std.Count -ge 2 -and (Ordered $std)) $std.Count
  Check 'SRT standard: one line per subtitle' (@($std | Where-Object { $_.lines -ne 1 }).Count -eq 0) ((@($std | Where-Object { $_.lines -ne 1 }) | ForEach-Object text) -join ' | ')
  $longest = ($std | ForEach-Object { $_.text.Length } | Measure-Object -Maximum).Maximum
  "        standard: $($std.Count) subtitles, longest $longest characters"
  Check 'VTT: header and same count' (([IO.File]::ReadAllText("$d\long.vtt")).StartsWith('WEBVTT') -and @(Cues "$d\long.vtt").Count -eq $std.Count) @(Cues "$d\long.vtt").Count
  Check 'TXT: the whole speech' ([IO.File]::ReadAllText("$d\long.txt") -match 'budget' -and [IO.File]::ReadAllText("$d\long.txt") -match 'patience') ([IO.File]::ReadAllText("$d\long.txt"))
  Check 'LRC: time tags' (@(Get-Content "$d\long.lrc" | Where-Object { $_ -match '^\[\d\d:\d\d\.\d\d\]' }).Count -ge 2) (Get-Content "$d\long.lrc" | Select-Object -First 2)
  $json = $null; try { $json = Get-Content "$d\long.json" -Raw -Encoding UTF8 | ConvertFrom-Json } catch {}
  Check 'JSON: parses' ($null -ne $json) 'invalid'
  $d = Transcribe 'long' 1 @{ subtitles = 'short' }
  $short = @(Cues "$d\long.srt")
  Check 'Short style: more, shorter subtitles' ($short.Count -gt $std.Count -and (Ordered $short)) "$($short.Count) vs $($std.Count)"
  $d = Transcribe 'long' 1 @{ subtitles = 'words' }
  $words = @(Cues "$d\long.srt")
  Check 'Words style: one word each' ($words.Count -gt 30 -and @($words | Where-Object { $_.text.Trim().Contains(' ') }).Count -eq 0 -and (Ordered $words)) "$($words.Count)"
}
Case 'files: languages inside one recording' {
  $d = Transcribe 'mixed' 1 @{}
  $x = [IO.File]::ReadAllText("$d\mixed.srt")
  Check 'Auto: both languages are subtitled' ($x -match 'report' -and $x -match '[\u0600-\u06FF]{3}') $x
  $d = Transcribe 'mixed' 1 @{ file_langs = 'en' }
  "        only English chosen -> " + ((Cues "$d\mixed.srt" | ForEach-Object text) -join ' / ')
  $d = Transcribe 'mixed' 1 @{ file_langs = 'fa' }
  "        only Persian chosen -> " + ((Cues "$d\mixed.srt" | ForEach-Object text) -join ' / ')
}
function Page { $script:page = [U]::FindWindowW('DictagramSettings', [NullString]::Value); $script:page }
function Open-Settings { Post $script:main 0x8003 0; Start-Sleep 2; $null = Page }
function Models-Copy($to, $like = '*') { New-Item -ItemType Directory -Force $to | Out-Null; Get-ChildItem $models -File -Filter $like | ForEach-Object { if ($_.Extension -eq '.use') { Copy-Item $_.FullName $to } else { New-Item -ItemType HardLink -Path "$to\$($_.Name)" -Target $_.FullName | Out-Null } } }
function Wait-File($path, $sec = 90) { for ($i = 0; $i -lt $sec -and !(Test-Path -LiteralPath $path); $i++) { Start-Sleep 1 }; Test-Path -LiteralPath $path }

Case 'a new user with no models' {
  New-Item -ItemType Directory -Force "$t\none" | Out-Null; $env:DICTAGRAM_MODELS = "$t\none"
  Boot; Start-Sleep 1
  Check 'Settings opens by itself' ([U]::IsWindowVisible((Page))) 'nothing on screen'
  Say 'en'; Toggle; Start-Sleep 2
  Check 'talking says the models are missing' ((Alive) -and (Read-Hit 'errors.txt') -match 'Models are missing') (Read-Hit 'errors.txt')
  Start-Sleep 4
  Check 'and the panel closes by itself' (!(Shown)) 'still shown'
  $env:DICTAGRAM_MODELS = $models
}
Case 'a damaged model file' {
  $bad = "$t\bad"; Models-Copy $bad 'tiny*'; Copy-Item "$models\*.use" $bad; New-Item -ItemType HardLink -Path "$bad\silero_vad.onnx" -Target "$models\silero_vad.onnx" | Out-Null
  $junk = New-Object byte[] 5000; (New-Object Random 7).NextBytes($junk); [IO.File]::WriteAllBytes("$bad\en-fa.tzf", $junk)
  $env:DICTAGRAM_MODELS = $bad
  Boot
  foreach ($go in 'first', 'second') {
    Remove-Item "$hits\errors.txt" -EA SilentlyContinue; Say 'en'; Toggle; Start-Sleep 7
    Check "$go try: an error, not a crash" ((Alive) -and !(Shown) -and (Read-Hit 'errors.txt').Length -gt 0 -and @(Got).Count -eq 0) "alive=$(Alive) shown=$(Shown) $(Read-Hit 'errors.txt')"
  }
  "        message: $((Read-Hit 'errors.txt').Trim())"
  $env:DICTAGRAM_MODELS = $models
}
Case 'damaged settings, history and word list' {
  Boot @{} {
    [IO.File]::WriteAllText("$data\settings.txt", "rubbish`n=`nkeep_ready=abc`npanel=huge`nvk=999999999999`nauto_stop=-4`nmods=zz`nlang=xx`ntalk_key=zzz`nsubtitles=??`narchived=,,,`nformats=`n")
    $junk = New-Object byte[] 3000; (New-Object Random 3).NextBytes($junk); [IO.File]::WriteAllBytes("$data\history.tsv", $junk)
    [IO.File]::WriteAllText("$data\words.txt", "=`na=`n=b`n====`n" + ('x' * 100000) + "`n")
  }
  Check 'it starts' (Alive) 'gone'
  $x = Dictate 'en'
  Check 'and dictates' ($x -match 'report') "$x $(Read-Hit 'errors.txt')"
}
Case 'Persian and Chinese folder and file names' {
  $u = -join [char[]](0x06A9, 0x0627, 0x0631, 0x0628, 0x0631, 0x20, 0x4E2D, 0x6587)
  $data = "$t\$u\app\Dictagram"; New-Item -ItemType Directory -Force $data | Out-Null; Models-Copy "$t\$u\models"
  $env:APPDATA = "$t\$u\app"; $env:DICTAGRAM_MODELS = "$t\$u\models"
  Boot
  $x = Dictate 'en'
  Check 'dictation works from such folders' ($x -match 'report' -and (Lines) -eq 1) "$x $(Read-Hit 'errors.txt')"
  $dir = "$t\$u\files"; New-Item -ItemType Directory $dir | Out-Null; Copy-Item "$wav\en.wav" "$dir\$u 1.wav"
  Open-Settings; Click 'Tab(Files)'; [U]::Drop($script:page, "$dir\$u 1.wav"); Start-Sleep 1; Click 'Start'
  Check 'and so does a file with such a name' (Wait-File "$dir\$u 1.srt" 60) (Read-Hit 'errors.txt')
  $env:APPDATA = "$t\app"; $env:DICTAGRAM_MODELS = $models
}
Case 'files that are not audio' {
  Boot
  $dir = "$t\odd"; New-Item -ItemType Directory $dir | Out-Null
  python "$root\tools\join_wavs.py" "$dir\empty.wav"
  [IO.File]::WriteAllText("$dir\text.mp3", 'this is not a sound'); [IO.File]::WriteAllBytes("$dir\nothing.wav", (New-Object byte[] 0)); Copy-Item "$wav\en.wav" "$dir\good.wav"
  Open-Settings; Click 'Tab(Files)'
  foreach ($f in 'empty.wav', 'text.mp3', 'nothing.wav', 'good.wav') { [U]::Drop($script:page, "$dir\$f"); Start-Sleep -Milliseconds 700 }
  Click 'Start'
  Check 'the good file after bad ones is still done' (Wait-File "$dir\good.srt" 60) (Read-Hit 'errors.txt')
  Check 'nothing is written for the unreadable ones' (!(Test-Path "$dir\text.srt") -and !(Test-Path "$dir\nothing.srt") -and (Alive)) ((Get-ChildItem $dir).Name -join ' ')
  "        messages: $((Read-Hit 'errors.txt').Trim() -replace "`n", ' | ')"
}
Case 'stopping a long transcription' {
  python "$root\tools\join_wavs.py" "$wav\hour.wav" "$wav\long.wav" "$wav\long.wav" "$wav\long.wav" "$wav\long.wav" "$wav\long.wav" "$wav\long.wav" "$wav\long.wav" "$wav\long.wav"
  Boot
  $dir = "$t\stop"; New-Item -ItemType Directory $dir | Out-Null; Copy-Item "$wav\hour.wav", "$wav\en.wav" $dir
  Open-Settings; Click 'Tab(Files)'; [U]::Drop($script:page, "$dir\hour.wav"); Start-Sleep 1; Click 'Start'; Start-Sleep 1; Click 'Stop'
  Start-Sleep 6
  Check 'Stop ends it and writes nothing' (!(Test-Path "$dir\hour.srt") -and (Alive)) 'a subtitle was written'
  [U]::Drop($script:page, "$dir\en.wav"); Start-Sleep 1; Click 'Start'
  Check 'and the next file is transcribed' (Wait-File "$dir\en.srt" 60) (Read-Hit 'errors.txt')
}
Case 'removing a model' {
  $del = "$t\del"; Models-Copy $del; $env:DICTAGRAM_MODELS = $del
  Boot; Open-Settings; Click 'Tab(Languages)'   # an installed language lists its models already
  $buttons = @((Read-Hit 'page.txt') -split "`n" | Where-Object { $_.StartsWith('Remove(') } | ForEach-Object { ($_ -split "`t")[0] } | Select-Object -Unique)
  $before = @(Get-ChildItem $del -Filter *.tzf).Count
  if ($buttons) { Click $buttons[0]; Check 'one click only arms Remove' (@(Get-ChildItem $del -Filter *.tzf).Count -eq $before) 'removed at once'; Click $buttons[0] }
  $left = @(Get-ChildItem $del -Filter *.tzf).Name
  Check 'the second click removes that model' ($left.Count -eq $before - 1) "$left; buttons: $buttons"
  Check 'yours are untouched' (@(Get-ChildItem $models -Filter *.tzf).Count -eq $before) 'a real model vanished'
  "        left after removing: $($left -join ', ')"
  $x = Dictate 'fa_00'
  Check 'Persian still works with what is left' ($x -match '[\u0600-\u06FF]{3}') "$x $(Read-Hit 'errors.txt')"
  $env:DICTAGRAM_MODELS = $models
}
Case 'finding the text box settings' {
  Boot @{ paste_note = 'false' }; [IO.File]::WriteAllText("$hits\no_target", '')
  $x = Dictate 'en'
  Check 'note off: copied quietly' ($x -match 'report' -and !(Read-Hit 'toast.txt') -and !(Read-Hit 'balloon.txt')) "$(Read-Hit 'toast.txt') $(Read-Hit 'balloon.txt')"
  Remove-Item "$hits\no_target"
  Boot; Open-Settings; Click 'Tab(Dictation)'; Click 'FindBox'; Click 'PasteNote'
  $saved = Get-Content "$data\settings.txt" -Raw
  Check 'both switches turn off and are saved' ($saved -match 'find_box=false' -and $saved -match 'paste_note=false') $saved
  Click 'FindBox'; Click 'PickBox(true)'
  $saved = Get-Content "$data\settings.txt" -Raw
  Check 'on again, the largest box can be chosen' ($saved -match 'find_box=true' -and $saved -match 'largest_box=true') $saved
}
} finally {
  Kill-Test
  $env:APPDATA = $appData; Remove-Item Env:DG_HITS, Env:DICTAGRAM_MODELS -EA SilentlyContinue
  "passed $script:ok, failed $($script:bad.Count)"
  $script:bad
}
