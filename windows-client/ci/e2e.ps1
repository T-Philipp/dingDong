# End-to-End-Test: echter Termin statt Probelauf.
# Ein lokaler Webserver liefert eine Zeiten-JSON mit einem Gong in ~150 s.
# Geprüft wird: Zeiten geladen → Vorwarnung erscheint → Gong wird ausgelöst → Fenster schließt.
param([string]$Exe, [string]$Out)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class E {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static bool Visible(string cls) { return IsWindowVisible(FindWindowW(cls, null)); }
}
"@
[E]::SetProcessDPIAware() | Out-Null
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$results = "$Out\e2e.txt"
function Check($name, $ok) { $line = "{0} {1}" -f ($(if ($ok) { 'OK  ' } else { 'FEHLER' }), $name); $line | Add-Content $results; $line }
function Shot($name) {
  $bmp = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
  $bmp.Save("$Out\$name.png", [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}

# Termin in 150 s, Wochentag wie in der echten JSON ("Mo".."So")
$gong = (Get-Date).AddSeconds(150)
$codes = @('So', 'Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa')
$json = '[{"day":"' + $codes[[int]$gong.DayOfWeek] + '","time":"' + $gong.ToString('HH:mm:ss') + '"}]'
"Termin: $json" | Add-Content $results

$server = Start-Job -ArgumentList $json -ScriptBlock {
  param($json)
  $listener = [System.Net.HttpListener]::new()
  $listener.Prefixes.Add('http://127.0.0.1:8765/')
  $listener.Start()
  while ($true) {
    $ctx = $listener.GetContext()
    $bytes = [Text.Encoding]::UTF8.GetBytes($json)
    $ctx.Response.ContentType = 'application/json'
    $ctx.Response.OutputStream.Write($bytes, 0, $bytes.Length)
    $ctx.Response.Close()
  }
}
Start-Sleep 2

# Einstellungen auf den lokalen Server, 2 Minuten Vorwarnung, leerer Zwischenspeicher
$data = "$env:APPDATA\dingDong"
New-Item -ItemType Directory -Force $data | Out-Null
"url=http://127.0.0.1:8765/zeiten.json`r`nsound=`r`nvorlauf=2`r`n" | Set-Content "$data\settings.ini" -Encoding ascii
Remove-Item "$data\zeiten.json", "$data\dingdong.log" -ErrorAction SilentlyContinue

Get-Process dingdong -ErrorAction SilentlyContinue | Stop-Process -Force
$p = Start-Process $Exe -PassThru
Start-Sleep 8
Check 'Zeiten vom Server geladen und zwischengespeichert' (Test-Path "$data\zeiten.json")
Check 'Vor der Vorwarnzeit kein Hinweisfenster' (-not [E]::Visible('dingDongPopup'))

# Vorwarnung beginnt 120 s vor dem Gong, also ~30 s nach dem Start
while ((Get-Date) -lt $gong.AddSeconds(-112)) { Start-Sleep 1 }
Shot 'e2e-1-vorwarnung'
Check 'Vorwarnung 2 Minuten vorher sichtbar' ([E]::Visible('dingDongPopup'))

# Kurz nach dem Gong-Zeitpunkt
while ((Get-Date) -lt $gong.AddSeconds(1)) { Start-Sleep -Milliseconds 200 }
Start-Sleep -Milliseconds 800
Shot 'e2e-2-gong'
Start-Sleep 12
Shot 'e2e-3-danach'
$log = Get-Content "$data\dingdong.log" -Raw
$played = $log -match 'Gong abgespielt'
$failed = $log -match 'Wiedergabe fehlgeschlagen'
Check 'Gong zum Termin ausgelöst (abgespielt oder Audiofehler gemeldet)' ($played -or $failed)
if ($played) { Check 'Nach dem Gong Hinweisfenster geschlossen' (-not [E]::Visible('dingDongPopup')) }
if ($failed) { "Hinweis: Runner ohne Audiogerät, Fehlermeldung statt Ton" | Add-Content $results }
Check 'Prozess läuft weiter' (-not $p.HasExited)

Copy-Item "$data\dingdong.log" "$Out\e2e-dingdong.log" -ErrorAction SilentlyContinue
Stop-Process $p -Force -ErrorAction SilentlyContinue
Stop-Job $server; Remove-Job $server -Force
Remove-Item "$data\settings.ini", "$data\zeiten.json" -ErrorAction SilentlyContinue
