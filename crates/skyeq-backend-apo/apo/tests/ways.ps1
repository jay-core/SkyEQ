$fx = '{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}'
$modes = '{d3993a3f-99c2-4402-b5ec-a92a0367664b}'
$default = '{c18e2f7e-933d-4965-b7d1-1eef228d2af3}'
$ours = '{9E60E31F-EDD7-4A10-859C-3B87590FA892}'
$lfx = '{62dc1a93-ae24-464c-a43e-452f824c4250}'
$gfx = '{637c490d-eee3-4c0a-973f-371958802da2}'
$render = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render'
$log = 'C:\Users\Public\skyeq-apo.log'
$ways = [ordered]@{
  'Microsoft, stream and mode' = @{ 5 = $lfx; 6 = $gfx }
  'Microsoft, endpoint'        = @{ 7 = $gfx }
  'SkyEQ, old local and global' = @{ 1 = $ours; 2 = $ours }
  'SkyEQ, stream'              = @{ 5 = $ours }
  'SkyEQ, mode'                = @{ 6 = $ours }
  'SkyEQ, endpoint'            = @{ 7 = $ours }
  'SkyEQ, endpoint list'       = @{ 15 = $ours }
  'SkyEQ, mode list'           = @{ 14 = $ours }
  'SkyEQ, stream and endpoint' = @{ 5 = $ours; 7 = $ours }
}
foreach ($way in $ways.Keys) {
  "=== $way"
  net stop AudioEndpointBuilder /y 2>&1 | Out-Null
  Set-Content $log '' -NoNewline
  foreach ($device in Get-ChildItem $render) {
    $key = "$($device.PSPath)\FxProperties"
    foreach ($n in 1, 2, 5, 6, 7, 13, 14, 15) { Remove-ItemProperty -LiteralPath $key -Name "$fx,$n" -ErrorAction SilentlyContinue }
    foreach ($n in 5, 6, 7) { Remove-ItemProperty -LiteralPath $key -Name "$modes,$n" -ErrorAction SilentlyContinue }
    foreach ($n in $ways[$way].Keys) {
      if ($n -gt 7) {
        New-ItemProperty -LiteralPath $key -Name "$fx,$n" -Value @($ways[$way][$n]) -PropertyType MultiString -Force | Out-Null
        New-ItemProperty -LiteralPath $key -Name "$modes,$($n - 8)" -Value @($default) -PropertyType MultiString -Force | Out-Null
      } else {
        New-ItemProperty -LiteralPath $key -Name "$fx,$n" -Value $ways[$way][$n] -PropertyType String -Force | Out-Null
        if ($n -gt 4) { New-ItemProperty -LiteralPath $key -Name "$modes,$n" -Value @($default) -PropertyType MultiString -Force | Out-Null }
      }
    }
  }
  net start AudioEndpointBuilder 2>&1 | Out-Null
  net start audiosrv 2>&1 | Out-Null
  $out = ./target/apo/cmake/Release/sound.exe | Out-String
  $out -split "`n" | Select-String 'FAIL|PASS|tone|buffers|output:'
  'Microsoft effect loaded: ' + [bool]($out -match 'WMALFX')
  Get-Content $log
}
'=== everything under the outputs'
reg query 'HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render' /s
(Get-Acl 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render').Access | Format-Table IdentityReference, RegistryRights, AccessControlType -AutoSize
foreach ($id in $lfx, $gfx) { reg query "HKLM\SOFTWARE\Classes\CLSID\$id\InprocServer32" }
exit 0
