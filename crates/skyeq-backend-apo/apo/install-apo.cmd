@echo off
setlocal
net session >nul 2>&1
if errorlevel 1 (
  powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
  exit /b
)
set "dest=%ProgramFiles%\SkyEQ"
echo Installing SkyEQ's audio effect...
net stop AudioEndpointBuilder /y >nul 2>&1
if not exist "%dest%" mkdir "%dest%"
copy /y "%~dp0SkyEqApo.dll" "%dest%\SkyEqApo.dll" >nul || goto failed
regsvr32 /s "%dest%\SkyEqApo.dll" || goto failed
net start AudioEndpointBuilder >nul
net start audiosrv >nul
echo Done. Start SkyEQ and turn on System-wide.
echo If the sound does not change, restart Windows once.
pause
exit /b 0
:failed
net start AudioEndpointBuilder >nul 2>&1
net start audiosrv >nul 2>&1
echo Could not install SkyEQ's audio effect.
pause
exit /b 1
