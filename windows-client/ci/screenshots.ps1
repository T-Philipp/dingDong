# Startet dingdong.exe im Testmodus und fotografiert die Zustände des Hinweisfensters,
# einmal im hellen und einmal im dunklen Windows-Design.
param([string]$Exe, [string]$Out)

$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  public static IntPtr Find(string cls) { return FindWindowW(cls, null); }
  public static int[] Rect(string cls) { RECT r; IntPtr h = FindWindowW(cls, null); GetWindowRect(h, out r); return new int[] { (int)h, r.L, r.T, r.R, r.B }; }
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, UIntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public struct RECT { public int L, T, R, B; }
}
"@
[W]::SetProcessDPIAware() | Out-Null
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
"Bildschirm: $($screen.Width)x$($screen.Height)" | Tee-Object -Append "$Out\info.txt"

function Shot($name) {
  $bmp = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
  $bmp.Save("$Out\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
  "Screenshot $name" | Tee-Object -Append "$Out\info.txt"
}

function Click($x, $y) {
  [W]::SetCursorPos($x, $y) | Out-Null
  Start-Sleep -Milliseconds 150
  [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
  [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}

function Popup {
  $a = [W]::Rect('dingDongPopup')
  "Popup: hwnd=$($a[0]) $($a[1]),$($a[2]) - $($a[3]),$($a[4])" | Tee-Object -Append "$Out\info.txt"
  return [pscustomobject]@{ L = $a[1]; T = $a[2]; R = $a[3]; B = $a[4] }
}

# Tray-Icon aus dem Überlauf holen (Windows 11: NotifyIconSettings\*\IsPromoted)
function Promote {
  Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue | ForEach-Object {
    $path = (Get-ItemProperty $_.PSPath).ExecutablePath
    if ($path -like '*dingdong.exe') { Set-ItemProperty $_.PSPath -Name IsPromoted -Value 1 -Type DWord; "Tray-Icon hervorgeholt" | Tee-Object -Append "$Out\info.txt" }
  }
}
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer' -Name EnableAutoTray -Value 0 -Type DWord -ErrorAction SilentlyContinue

$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
New-Item -Force $key | Out-Null

foreach ($theme in 'hell', 'dunkel') {
  Set-ItemProperty $key -Name AppsUseLightTheme -Value ([int]($theme -eq 'hell')) -Type DWord
  Set-ItemProperty $key -Name SystemUsesLightTheme -Value ([int]($theme -eq 'hell')) -Type DWord

  # Durchlauf 1: Vorwarnung → bestätigen → kompakt → letzte 30 s → Menü → fertig
  $p = Start-Process $Exe -ArgumentList '--test' -PassThru
  Start-Sleep 2
  Promote
  Start-Sleep 1
  Shot "$theme-1-vorwarnung"
  $r = Popup
  $s = ($r.R - $r.L) / 340.0
  Click ([int]($r.L + 85 * $s)) ([int]($r.T + 166 * $s))   # "Regler ist oben"
  Start-Sleep 1
  Shot "$theme-2-kompakt"
  Start-Sleep 14
  Shot "$theme-3-gleich-gehts-los"
  $main = [W]::Find('dingDongMain')
  "Hauptfenster: $main" | Tee-Object -Append "$Out\info.txt"
  [W]::SetCursorPos($screen.Width - 80, $screen.Height - 20) | Out-Null
  [W]::PostMessage($main, 0x8001, [UIntPtr]::Zero, [IntPtr]0x205) | Out-Null   # Rechtsklick aufs Tray-Icon
  Start-Sleep 2
  Shot "$theme-4-menue"
  [W]::PostMessage($main, 0x1F, [UIntPtr]::Zero, [IntPtr]::Zero) | Out-Null    # WM_CANCELMODE schließt das Menü
  Start-Sleep 30
  Shot "$theme-5-fertig"
  Stop-Process $p -Force
  Start-Sleep 1

  # Durchlauf 2: nicht bestätigt, letzte 30 Sekunden
  $p = Start-Process $Exe -ArgumentList '--test' -PassThru
  Start-Sleep 18
  Shot "$theme-6-nicht-bestaetigt"
  Stop-Process $p -Force
  Start-Sleep 1
}
