# The real "find the text box" code against real windows. Focus exists only on the desktop you see,
# so it waits until you have left the keyboard and mouse alone, and stops if you come back:
#   powershell -File tools\field-test.ps1
# Build first: cargo test --release --no-run
$root = Split-Path $PSScriptRoot
$dir = "$env:TEMP\dg_field"; Remove-Item $dir -Recurse -Force -EA SilentlyContinue; New-Item -ItemType Directory -Force $dir | Out-Null
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"

Add-Type 'using System;using System.Runtime.InteropServices;public static class Me{[StructLayout(LayoutKind.Sequential)]struct L{public uint size,time;}[DllImport("user32.dll")]static extern bool GetLastInputInfo(ref L l);[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);public static double Idle(){var l=new L();l.size=8;GetLastInputInfo(ref l);return (unchecked((uint)Environment.TickCount)-l.time)/1000.0;}}'
$waited = Get-Date
while ([Me]::Idle() -lt 12) { if (((Get-Date) - $waited).TotalSeconds -gt 150) { 'you were busy: nothing was run'; return }; Start-Sleep 1 }
$yours = [Me]::GetForegroundWindow()

function Page($name, $body, $script) {
    $h = "<!doctype html><meta charset=utf-8><body style='height:560px'>$body<script>$script;setInterval(()=>{const a=document.activeElement;const m=document.getElementById('msg');document.title='DGT $name active='+(a.id||a.tagName)+' len='+(m?(m.value??m.textContent).length:'-')},100)</script>"
    [IO.File]::WriteAllText("$dir\$name.html", $h)
}
$top = "<input id=search aria-label='Search' placeholder='Search'> <button id=btn>A button</button><p>Some text to read.</p>"
$box = "<div style='position:fixed;bottom:16px;left:16px;right:16px'><textarea id=msg aria-label='Message' style='width:100%;height:50px'></textarea></div>"
$rich = "<div style='position:fixed;bottom:16px;left:16px;right:16px'><div id=msg contenteditable=true role=textbox aria-label='Write your prompt' style='border:1px solid;min-height:40px'></div></div>"
Page 'body' "$top$box" ''
Page 'button' "$top$box" 'btn.focus()'
Page 'rich' "$top$rich" ''
Page 'typing' "$top$box" 'msg.focus()'
Page 'nobox' $top ''

function Probe($label) {
    "== $label"
    if ([Me]::Idle() -lt 2) { '   stopped: you are using the computer'; $script:busy = $true; return }
    Push-Location $root
    cargo test --release drive_window -- --ignored --nocapture 2>&1 | Select-String 'in front|focused|paste:|title:|panicked|no test window' | ForEach-Object Line
    Pop-Location
}

foreach ($name in 'body', 'button', 'rich', 'typing', 'nobox') {
    foreach ($cold in @(if ($name -eq 'body') { $true, $false } else { $false })) {
        if ($script:busy) { break }
        $url = ([Uri]"$dir\$name.html").AbsoluteUri
        $si = New-Object Diagnostics.ProcessStartInfo $edge, "--app=$url --user-data-dir=`"$dir\$name$cold`" --no-first-run --no-default-browser-check --disable-gpu --window-size=900,700"
        $si.UseShellExecute = $false
        [Diagnostics.Process]::Start($si) | Out-Null
        Start-Sleep 4
        if ($cold) { $env:DG_COLD = '1' } else { Remove-Item env:DG_COLD -EA SilentlyContinue }
        Probe "Edge $name $(if ($cold) { '(box not looked for while speaking)' })"
        Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object { $_.CommandLine -like "*dg_field*" } | ForEach-Object { Stop-Process $_.ProcessId -Force -EA SilentlyContinue }
        Start-Sleep 1
    }
}
Remove-Item env:DG_COLD -EA SilentlyContinue

# two plain Windows programs: one with a button in focus and a box below, one with no box
foreach ($kind in 'winforms', 'winforms-nobox') {
    if ($script:busy) { break }
    $code = "Add-Type -AssemblyName System.Windows.Forms;`$f=New-Object Windows.Forms.Form;`$f.Text='DGT $kind';`$f.Width=600;`$f.Height=400;`$b=New-Object Windows.Forms.Button;`$b.Text='A button';`$f.Controls.Add(`$b);"
    if ($kind -eq 'winforms') { $code += "`$t=New-Object Windows.Forms.TextBox;`$t.Multiline=`$true;`$t.Dock='Bottom';`$t.Height=60;`$t.TabIndex=5;`$f.Controls.Add(`$t);`$c=New-Object Windows.Forms.Timer;`$c.Interval=100;`$c.add_Tick({`$f.Text='DGT winforms len='+`$t.Text.Length});`$c.Start();" }
    $code += "`$f.add_Shown({`$b.Focus()});[Windows.Forms.Application]::Run(`$f)"
    $si = New-Object Diagnostics.ProcessStartInfo 'powershell.exe', "-NoProfile -EncodedCommand $([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code)))"
    $si.UseShellExecute = $false; $si.CreateNoWindow = $true
    $p = [Diagnostics.Process]::Start($si)
    Start-Sleep 4
    Probe $kind
    Stop-Process $p.Id -Force -EA SilentlyContinue
}

# a WPF window with nothing in focus: what many newer programs look like to Windows
if (!$script:busy) {
    $code = @'
Add-Type -AssemblyName PresentationFramework
$x = '<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Title="DGT wpf" Width="600" Height="400" Focusable="True"><DockPanel><TextBox Name="box" DockPanel.Dock="Bottom" Height="60" AutomationProperties.Name="Message"/><TextBlock Text="Some text to read"/></DockPanel></Window>'
$w = [Windows.Markup.XamlReader]::Parse($x)
$box = $w.FindName('box')
$box.add_TextChanged({ $w.Title = 'DGT wpf len=' + $box.Text.Length })
$w.add_ContentRendered({ [void]$w.Focus() })
[void]$w.ShowDialog()
'@
    $si = New-Object Diagnostics.ProcessStartInfo 'powershell.exe', "-NoProfile -STA -EncodedCommand $([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code)))"
    $si.UseShellExecute = $false; $si.CreateNoWindow = $true
    $p = [Diagnostics.Process]::Start($si)
    Start-Sleep 4
    Probe 'wpf'
    Stop-Process $p.Id -Force -EA SilentlyContinue
}
[void][Me]::SetForegroundWindow($yours)
Remove-Item $dir -Recurse -Force -EA SilentlyContinue
