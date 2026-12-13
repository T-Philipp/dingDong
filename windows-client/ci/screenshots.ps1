# Vorschau-Screenshots von dingdong.exe (hell und dunkel)
param([string]$Exe, [string]$Out)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, UIntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  struct RECT { public int L, T, R, B; }
  public static IntPtr Find(string cls) { return FindWindowW(cls, null); }
  public static int[] Rect(string cls) { RECT r; GetWindowRect(FindWindowW(cls, null), out r); return new int[] { r.L, r.T, r.R, r.B }; }
}
"@
[W]::SetProcessDPIAware() | Out-Null
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
function Info($t) { $t | Tee-Object -Append "$Out\info.txt" }
function Shot($name) {
  $bmp = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
  $bmp.Save("$Out\$name.png", [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
  Info "Screenshot $name"
}
function Click($x, $y) {
  [W]::SetCursorPos([int]$x, [int]$y) | Out-Null; Start-Sleep -Milliseconds 200
  [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 400
}
# Klick auf DIP-Koordinaten innerhalb eines Fensters (Breite in DIP zum Skalieren)
function ClickIn($cls, $wdip, $x, $y) {
  $r = [W]::Rect($cls); $k = ($r[2] - $r[0]) / $wdip
  Info "$cls bei $($r[0]),$($r[1]) - $($r[2]),$($r[3])"
  Click ($r[0] + $x * $k) ($r[1] + $y * $k)
}
function Promote {
  Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue | ForEach-Object {
    if ((Get-ItemProperty $_.PSPath).ExecutablePath -like '*dingdong.exe') { Set-ItemProperty $_.PSPath -Name IsPromoted -Value 1 -Type DWord }
  }
}
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
New-Item -Force $key | Out-Null
$data = "$env:APPDATA\dingDong"
New-Item -ItemType Directory -Force $data | Out-Null
function Setup { "quelle=hier`r`ntermin=Do 19:00`r`ntermin=Sa 16:00`r`nvorlauf=2`r`n" | Set-Content "$data\settings.ini" -Encoding utf8 }

foreach ($theme in 'dunkel', 'hell') {
  Set-ItemProperty $key -Name AppsUseLightTheme -Value ([int]($theme -eq 'hell')) -Type DWord
  Set-ItemProperty $key -Name SystemUsesLightTheme -Value ([int]($theme -eq 'hell')) -Type DWord

  Setup
  # A: Vorwarnung → bestätigt → bereit → Probelauf beendet
  $p = Start-Process $Exe -ArgumentList '--test' -PassThru
  Start-Sleep 2; Promote; Start-Sleep 1
  Shot "$theme-a1-vorwarnung"
  Start-Sleep -Milliseconds 900
  Shot "$theme-a2-vorwarnung-regler"
  ClickIn 'dingDongPopup' 380 101 132
  Shot "$theme-a3-kompakt"
  Start-Sleep 13
  Shot "$theme-a4-bereit"
  Start-Sleep 28
  Shot "$theme-a5-probelauf-beendet"
  Stop-Process $p -Force; Start-Sleep 1

  # B: nicht bestätigt
  $p = Start-Process $Exe -ArgumentList '--test' -PassThru
  Start-Sleep 18
  Shot "$theme-b1-schon-aufgedreht"
  Stop-Process $p -Force; Start-Sleep 1

  # C: Flyout
  $p = Start-Process $Exe -PassThru
  Start-Sleep 4
  $main = [W]::Find('dingDongMain')
  [W]::PostMessage($main, 0x8001, [UIntPtr]::Zero, [IntPtr]0x202) | Out-Null
  Start-Sleep 1
  Shot "$theme-c1-flyout"
  ClickIn 'dingDongFlyout' 320 236 165
  Shot "$theme-c2-ausgesetzt"
  ClickIn 'dingDongFlyout' 320 236 165
  ClickIn 'dingDongFlyout' 320 292 219
  Shot "$theme-c3-einrichtung"
  ClickIn 'dingDongFlyout' 320 223 152
  Shot "$theme-c4-sound-liste"
  ClickIn 'dingDongFlyout' 320 223 152
  ClickIn 'dingDongFlyout' 320 150 72
  Shot "$theme-c5-zeiten"
  # Mausrad über der Uhrzeit des ersten Termins: 19:00 → 19:05
  $r = [W]::Rect('dingDongFlyout'); $k = ($r[2] - $r[0]) / 320
  [W]::SetCursorPos([int]($r[0] + 156 * $k), [int]($r[1] + 184 * $k)) | Out-Null; Start-Sleep -Milliseconds 200
  [W]::mouse_event(0x0800, 0, 0, 120, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
  Shot "$theme-c6-mausrad"
  Info ("Mausrad: " + ((Get-Content "$data\settings.ini" | Select-String '^termin=') -join ', '))
  Stop-Process $p -Force; Start-Sleep 1

  # D: erster Start ohne Einstellungen → Begrüßung
  Remove-Item "$data\settings.ini" -ErrorAction SilentlyContinue
  $p = Start-Process $Exe -PassThru
  Start-Sleep 4
  Shot "$theme-d1-willkommen"
  Info ("Begrüßung sichtbar: " + [W]::IsWindowVisible([W]::Find('dingDongFlyout')))
  Stop-Process $p -Force; Start-Sleep 1
}
