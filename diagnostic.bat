@echo off
rem HID enumeration trace: what hidapi sees from Valve, and whether
rem open_device keeps anything. Use it when the controller is not detected.

setlocal

set "EXE=%~dp0steam-haptics-studio.exe"
if not exist "%EXE%" set "EXE=%~dp0target\release\steam-haptics-studio.exe"

if not exist "%EXE%" (
  echo Binary not found. Run run.bat first to build it.
  pause
  exit /b 1
)

"%EXE%" --devices
echo.
pause
endlocal
