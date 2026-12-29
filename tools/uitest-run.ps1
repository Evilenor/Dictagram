param([string]$Script = 'uitest.ps1')
# Runs a test script from tools\ on a Windows desktop nobody sees: no windows, pointer or focus on yours.
# Build first: cargo build --release --features uitest --target-dir target\uitest
$root = Split-Path $PSScriptRoot
$log = "$root\target\$([IO.Path]::GetFileNameWithoutExtension($Script)).log"
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Unseen {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct SI { public int cb; public string reserved, desktop, title; public int x, y, xs, ys, xc, yc, fill, flags; public short show, cbr; public IntPtr r2, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr p, t; public int pid, tid; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr CreateDesktopW(string n, IntPtr a, IntPtr b, int f, uint access, IntPtr sa);
  [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr d);
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool CreateProcessW(string app, System.Text.StringBuilder cmd, IntPtr a, IntPtr b, bool inherit, uint flags, IntPtr env, string dir, ref SI si, out PI pi);
  [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
  public static bool Run(string cmd, string dir, uint ms) {
    var d = CreateDesktopW("DictagramTest", IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
    if (d == IntPtr.Zero) throw new Exception("desktop " + Marshal.GetLastWin32Error());
    var si = new SI(); si.cb = Marshal.SizeOf(typeof(SI)); si.desktop = "DictagramTest"; PI pi;
    if (!CreateProcessW(null, new System.Text.StringBuilder(cmd), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, dir, ref si, out pi)) throw new Exception("process " + Marshal.GetLastWin32Error());
    bool done = WaitForSingleObject(pi.p, ms) == 0; CloseDesktop(d); return done;
  }
}
'@
$done = [Unseen]::Run("powershell -NoProfile -ExecutionPolicy Bypass -Command `"try { & '$root\tools\$Script' *> '$log' } catch { ('ERROR: ' + (`$_ | Out-String) + `$_.ScriptStackTrace) | Out-File '$log' -Append }`"", $root, 900000)
if (!$done) {
  Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -match [regex]::Escape("tools\$Script") } | ForEach-Object { Stop-Process $_.ProcessId -Force }
  Get-Process Dictagram -EA SilentlyContinue | Where-Object { $_.Path -like '*\target\uitest\*' } | Stop-Process -Force
  'timed out' | Out-File $log -Append
}
'finished' | Out-File $log -Append
