$ErrorActionPreference = 'Continue'
Set-Location run
$fx = '{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}'
$modes = '{d3993a3f-99c2-4402-b5ec-a92a0367664b}'
$default = '{c18e2f7e-933d-4965-b7d1-1eef228d2af3}'
$disabled = '{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5'
$local = '{62dc1a93-ae24-464c-a43e-452f824c4250}'
$global = '{637c490d-eee3-4c0a-973f-371958802da2}'
$render = 'HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render'
$failed = @()

foreach ($root in 'HKLM:', 'HKCU:') {
  foreach ($leaf in 'microphone', 'microphone\NonPackaged') {
    $key = "$root\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\$leaf"
    New-Item $key -Force | Out-Null
    Set-ItemProperty $key Value Allow
  }
}

function Settings {
  (reg query $render /s | Select-String "$($fx.Trim('{}'))|$($modes.Trim('{}'))|$($disabled.Trim('{}'))|8173394b" | ForEach-Object { $_.Line.Trim() }) -join "`n"
}

function Check($name, [scriptblock]$ok) {
  if (& $ok) { "ok    $name" } else { "FAIL  $name"; $script:failed += $name }
}

$drivers = [ordered]@{
  'a plain output'                      = @()
  'enhancements turned off'             = @("$disabled=number:1")
  'a driver with a mode effect'         = @("$fx,6=$global", "$modes,6=list:$default")
  'a driver with a list of effects'     = @("$fx,14=list:$local;$global", "$modes,6=list:$default")
  'a driver with a list and one more'   = @("$fx,6=$global", "$fx,14=list:$local;$global", "$modes,6=list:$default")
  'a driver with old effects only'      = @("$fx,1=$local", "$fx,2=$global")
  'an output with SkyEQ 1.1'            = @("$fx,7={9E60E31F-EDD7-4A10-859C-3B87590FA892}", "$modes,7=list:$default", "$fx,0={00000000-0000-0000-0000-000000000000}", "$disabled=number:0", '{8173394b-2a84-4b2e-a99c-1ec400fea630},2=number:7')
}

foreach ($name in $drivers.Keys) {
  "=== $name"
  if ($drivers[$name]) { ./effect.exe seed @($drivers[$name]) }
  $before = Settings
  ./effect.exe --set-up-effect
  Check "$name, set up" { $LASTEXITCODE -eq 0 }
  $sound = ./sound.exe
  $played = $LASTEXITCODE
  $sound | Select-String 'tone|buffers|FAIL|PASS|effect:' | ForEach-Object { "      $($_.Line)" }
  Check "$name, plays through SkyEQ" { $played -eq 0 }
  $watch = ./effect.exe watch 2 on
  Check "$name, the window is told so" { ($watch -join ' ') -match 'Default\(true\)' }
  $watch | ForEach-Object { "      $_" }
  ./effect.exe --remove-effect
  Check "$name, removed" { $LASTEXITCODE -eq 0 }
  $after = Settings
  $want = if ($name -like '*1.1') { '' } else { $before }
  Check "$name, its own settings are back" { $after -eq $want }
  if ($after -ne $want) { "before:`n$want`nafter:`n$after" }
  Check "$name, no file left" { -not (Test-Path 'C:\Program Files\SkyEQ\SkyEqApo.dll') }
  if ($after) {
    $clean = $drivers[$name] | ForEach-Object { ($_ -split '=')[0] }
    ./effect.exe clear @($clean) | Out-Null
  }
}

'=== what the window says when it does not work'
$watch = ./effect.exe watch 2 on
$watch
Check 'not set up yet is said' { ($watch -join ' ') -match 'NeedsSetUp\("SkyEQ.s audio effect is not in Windows yet' }
$watch = ./effect.exe watch 25 set-up
$watch
Check 'the window sets it up by itself' { ($watch -join ' ') -match 'NeedsSetUp.*Default\(true\)' }
Rename-Item SkyEqApo.dll hidden.dll
./effect.exe --set-up-effect
Check 'a missing file is named' { $LASTEXITCODE -ne 0 }
$watch = ./effect.exe watch 2 on
Rename-Item hidden.dll SkyEqApo.dll
net stop Audiosrv /y | Out-Null
$watch = ./effect.exe watch 2 on
$watch
Check 'a stopped audio service is said' { ($watch -join ' ') -match 'Held\(Some\("the Windows Audio service is not running' }
net start Audiosrv | Out-Null

'=== a person without administrator rights'
$user = 'skyeqtest'
$word = ConvertTo-SecureString ([guid]::NewGuid().ToString() + 'aA1!') -AsPlainText -Force
New-LocalUser $user -Password $word | Out-Null
Add-LocalGroupMember Users $user -ErrorAction SilentlyContinue
$here = (Get-Location).Path
icacls $here /grant "${user}:(OI)(CI)M" /T | Out-Null
$who = [pscredential]::new($user, $word)
$run = Start-Process "$here\effect.exe" -ArgumentList '--set-up-effect' -Credential $who -Wait -PassThru -WorkingDirectory $here -RedirectStandardOutput "$here\said.txt"
Get-Content said.txt
Check 'the refused step is named' { (Get-Content said.txt -Raw) -match 'could not get permission' }
$run = Start-Process "$here\sound.exe" -ArgumentList 'play' -Credential $who -Wait -PassThru -WorkingDirectory $here -RedirectStandardOutput "$here\played.txt"
Get-Content played.txt
Check 'their SkyEQ reaches the effect' { (Get-Content played.txt -Raw) -match 'PASS' }

if ($failed) { "FAILED:"; $failed; exit 1 }
'all ok'
exit 0
