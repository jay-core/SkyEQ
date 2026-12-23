$ErrorActionPreference = 'Continue'
$ours = '{9E60E31F-EDD7-4A10-859C-3B87590FA892}'
$lfx = '{62dc1a93-ae24-464c-a43e-452f824c4250}'
$gfx = '{637c490d-eee3-4c0a-973f-371958802da2}'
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
  $list = foreach ($n in $ways[$way].Keys) { "$n"; $ways[$way][$n] }
  ./target/apo/cmake/Release/ways.exe @list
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
