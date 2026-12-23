Set-Location run
$fx = '{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}'
$modes = '{d3993a3f-99c2-4402-b5ec-a92a0367664b}'
$default = '{c18e2f7e-933d-4965-b7d1-1eef228d2af3}'
$child = '{8173394b-2a84-4b2e-a99c-1ec400fea630},1'
$l = '{62dc1a93-ae24-464c-a43e-452f824c4250}'
$g = '{637c490d-eee3-4c0a-973f-371958802da2}'
$s = '{9E60E31F-EDD7-4A10-859C-3B87590FA892}'
foreach ($root in 'HKLM:', 'HKCU:') {
  foreach ($leaf in 'microphone', 'microphone\NonPackaged') {
    $key = "$root\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\$leaf"
    New-Item $key -Force | Out-Null
    Set-ItemProperty $key Value Allow
  }
}
$names = (0, 1, 2, 5, 6, 7, 13, 14, 15 | ForEach-Object { "$fx,$_" }) + (5, 6, 7 | ForEach-Object { "$modes,$_" }) + $child
$base = @("$fx,0={00000000-0000-0000-0000-000000000000}", "$modes,5=list:$default", "$modes,6=list:$default")
$ways = [ordered]@{
  'list global,sky'              = $base + "$fx,14=list:$g;$s"
  'list sky,global'              = $base + "$fx,14=list:$s;$g"
  'list sky'                     = $base + "$fx,14=list:$s"
  'list sky child global'        = $base + "$fx,14=list:$s" + "$child=$g"
  'list global, one sky'         = $base + "$fx,14=list:$g" + "$fx,6=$s"
  'one sky child global'         = $base + "$fx,6=$s" + "$child=$g"
  'old local+global, no sky'     = @("$fx,1=$l", "$fx,2=$g")
  'old local+sky'                = @("$fx,1=$l", "$fx,2=$s")
  'old sky only'                 = @("$fx,2=$s")
  'stream local, mode sky child' = $base + "$fx,5=$l" + "$fx,6=$s" + "$child=$g"
  'same, old kept'               = $base + "$fx,1=$l" + "$fx,2=$g" + "$fx,5=$l" + "$fx,6=$s" + "$child=$g"
  'mode sky child, old kept'     = $base + "$fx,1=$l" + "$fx,2=$g" + "$fx,6=$s" + "$child=$g"
}
./effect.exe --set-up-effect
foreach ($way in $ways.Keys) {
  "=== $way"
  ./effect.exe clear @($names) | Out-Null
  ./effect.exe seed @($ways[$way]) | Out-Null
  foreach ($try in 1, 2) {
    $since = Get-Date
    net stop AudioEndpointBuilder /y | Out-Null
    net start Audiosrv | Out-Null
    ./sound.exe | Select-String 'tone|buffers|FAIL|PASS' | ForEach-Object { "      $($_.Line)" }
    Get-WinEvent -FilterHashtable @{ LogName = 'Application'; StartTime = $since; ProviderName = 'Application Error', 'Windows Error Reporting' } -ErrorAction SilentlyContinue | ForEach-Object { "      crash: $($_.Message -replace '\s+', ' ')" }
    Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Audio/Operational', 'Microsoft-Windows-Audio/PlaybackManager'; StartTime = $since } -ErrorAction SilentlyContinue | Where-Object LevelDisplayName -in 'Error', 'Warning' | Select-Object -First 4 | ForEach-Object { "      audio: $($_.Message -replace '\s+', ' ')" }
  }
}
./effect.exe clear @($names) | Out-Null
./effect.exe --remove-effect
exit 0
