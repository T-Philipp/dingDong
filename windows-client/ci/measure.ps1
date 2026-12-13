# Misst Arbeitsspeicher und CPU-Zeit von dingdong.exe in typischen Zuständen.
# Ergebnis: eine Zeile pro Zustand in $Out\memory.csv
param([string]$Exe, [string]$Label, [string]$Out)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, UIntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
}
"@
$csv = "$Out\memory.csv"
if (-not (Test-Path $csv)) { "version;zustand;arbeitsspeicher_mb;privat_mb;module;gdiplus_geladen;cpu_ms" | Set-Content $csv }

function Record-Sample($p, $state, $cpuMs) {
  $p.Refresh()
  $mods = @($p.Modules | ForEach-Object { $_.ModuleName.ToLower() })
  $line = "{0};{1};{2:N2};{3:N2};{4};{5};{6}" -f $Label, $state, ($p.WorkingSet64 / 1MB), ($p.PrivateMemorySize64 / 1MB), $mods.Count, ($mods -contains 'gdiplus.dll'), $cpuMs
  $line | Add-Content $csv
  $line
}
function Cpu($p) { $p.Refresh(); [int]$p.TotalProcessorTime.TotalMilliseconds }

Get-Process dingdong -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 1
# Eingerichtet wie im Saal (sonst öffnet ab 2.1.0 beim ersten Start die Begrüßung)
$data = "$env:APPDATA\dingDong"
New-Item -ItemType Directory -Force $data | Out-Null
"quelle=hier`r`ntermin=Do 19:00`r`ntermin=Sa 16:00`r`nvorlauf=2`r`n" | Set-Content "$data\settings.ini" -Encoding utf8

# Leerlauf: 10 s nach dem Start, dann CPU-Zeit über 60 s
$p = Start-Process $Exe -PassThru
Start-Sleep 10
Record-Sample $p 'leerlauf' (Cpu $p)
$c0 = Cpu $p; Start-Sleep 60; $c1 = Cpu $p
Record-Sample $p 'leerlauf_60s_cpu' ($c1 - $c0)

# Flyout öffnen (Tray-Klick simulieren), dann wieder schließen
$main = [M]::FindWindowW('dingDongMain', $null)
[M]::PostMessage($main, 0x8001, [UIntPtr]::Zero, [IntPtr]0x202) | Out-Null
Start-Sleep 2
Record-Sample $p 'flyout_offen' (Cpu $p)
$fly = [M]::FindWindowW('dingDongFlyout', $null)
[M]::PostMessage($fly, 0x0100, [UIntPtr]0x1B, [IntPtr]::Zero) | Out-Null
Start-Sleep 5
Record-Sample $p 'nach_flyout' (Cpu $p)
Stop-Process $p -Force; Start-Sleep 1

# Vorwarnung mit Animation: CPU-Zeit über 30 s (Probelauf dauert 45 s)
$p = Start-Process $Exe -ArgumentList '--test' -PassThru
Start-Sleep 4
$visible = [M]::IsWindowVisible([M]::FindWindowW('dingDongPopup', $null))
$c0 = Cpu $p; Start-Sleep 30; $c1 = Cpu $p
Record-Sample $p "vorwarnung_30s_cpu (fenster sichtbar: $visible)" ($c1 - $c0)
Stop-Process $p -Force; Start-Sleep 1
