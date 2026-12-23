param([string]$app)
$ErrorActionPreference = 'Continue'
$app = (Resolve-Path $app).Path
Set-Location run
$failed = @()

function Check($name, [scriptblock]$ok) {
  if (& $ok) { "ok    $name" } else { "FAIL  $name"; $script:failed += $name }
}

function Hear($what) {
  $said = (./sound.exe app) -join "`n"
  $level = [double]::NaN
  if ($said -match 'level (-?[\d.]+) dBFS') { $level = [double]$Matches[1] }
  Write-Host "      ${what}: $($said -replace '(?s).*?(level|FAIL)', '$1')"
  [pscustomobject]@{ Level = $level; Said = $said }
}

function Picture($name) {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $all = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $image = [System.Drawing.Bitmap]::new($all.Width, $all.Height)
  [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($all.Location, [System.Drawing.Point]::Empty, $all.Size)
  $image.Save("$PWD\$name.png")
}

function Start-SkyEq {
  Start-Process "$app\skyeq.exe" -WorkingDirectory $env:TEMP -PassThru
}

foreach ($root in 'HKLM:', 'HKCU:') {
  foreach ($leaf in 'microphone', 'microphone\NonPackaged') {
    $key = "$root\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\$leaf"
    New-Item $key -Force | Out-Null
    Set-ItemProperty $key Value Allow
  }
}
$env:PATH = "$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\WindowsPowerShell\v1.0"
$env:XDG_CONFIG_HOME = "$PWD\home"
Remove-Item home -Recurse -Force -ErrorAction SilentlyContinue
New-Item home\skyeq\outputs -ItemType Directory -Force | Out-Null
Set-Content home\skyeq\settings.toml "schema_version = 2`nsystem_wide = true"
$ids = [regex]::Matches(((./effect.exe watch 1 on) -join ' '), 'id: "([^"]+)"') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique
$n = 0
foreach ($id in $ids) {
  $n++
  Set-Content "home\skyeq\outputs\$n.skyeq.toml" @"
schema_version = 1
name = "Quieter at 1 kHz"
kind = "yours"
filters = [{ type = "bell", hz = 1000.0, db = -12.0, q = 1.41 }]
[meta]
description = "The cable"
tags = ["no-preset"]
tuned_on = "$id"
"@
}

$plain = Hear 'before SkyEQ is ever opened'
Check 'the cable carries the tone' { $plain.Level -gt -40 }

'=== opened from its folder, nothing installed first'
$first = Start-SkyEq
Start-Sleep 30
Check 'SkyEQ runs' { -not $first.HasExited }
$runtime = (Get-Process -Id $first.Id).Modules | Where-Object ModuleName -match '^(vcruntime|msvcp)140'
$runtime | ForEach-Object { "      $($_.FileName)" }
Check 'it brings its own C++ runtime' { $runtime -and -not ($runtime | Where-Object { -not $_.FileName.StartsWith($app, 'OrdinalIgnoreCase') }) }
Picture 'opened'
$on = Hear 'SkyEQ open, -12 dB at 1 kHz'
Check 'the window drives the effect' { $on.Said -match 'enabled 1' -and $on.Said -match 'state 1' -and $on.Said -notmatch 'beats 0' }
Check 'the sound is 12 dB quieter' { [math]::Abs($on.Level - $plain.Level + 12) -lt 0.5 }

'=== opened a second time'
$second = Start-SkyEq
Check 'the second one ends' { $second.WaitForExit(15000) }
Check 'the first one still runs' { -not $first.HasExited }

'=== ended without a word'
Stop-Process -Id $first.Id -Force
Start-Sleep 5
$gone = Hear 'SkyEQ killed'
Check 'the sound is as it was' { [math]::Abs($gone.Level - $plain.Level) -lt 0.2 }

'=== opened again'
$again = Start-SkyEq
Start-Sleep 12
$back = Hear 'SkyEQ open again'
Check 'the sound is 12 dB quieter again' { [math]::Abs($back.Level - $plain.Level + 12) -lt 0.5 }
net stop Audiosrv /y | Out-Null
Start-Sleep 6
Picture 'audio-service-stopped'
net start Audiosrv | Out-Null
Start-Sleep 12
$back = Hear 'after the audio service came back'
Check 'SkyEQ comes back with the audio service' { [math]::Abs($back.Level - $plain.Level + 12) -lt 0.5 }
Stop-Process -Id $again.Id -Force
./effect.exe --remove-effect

if ($failed) { "FAILED:"; $failed; exit 1 }
'all ok'
exit 0
