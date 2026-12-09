@echo off
setlocal
net session >nul 2>&1
if errorlevel 1 (
  powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
  exit /b
)
set "dest=%ProgramFiles%\SkyEQ"
if exist "%dest%\SkyEqApo.dll" regsvr32 /u /s "%dest%\SkyEqApo.dll"
net stop audiosrv /y >nul 2>&1
del /f /q "%dest%\SkyEqApo.dll" >nul 2>&1
rmdir "%dest%" >nul 2>&1
net start audiosrv >nul
echo SkyEQ's audio effect is removed: every output has its own effects back.
pause
