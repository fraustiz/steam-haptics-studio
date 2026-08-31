@echo off
rem Launch Steam Haptics Studio.
rem   run.bat                    -> opens the last used library
rem   run.bat C:\path\to\folder  -> opens that library
rem   run.bat C:\path\to\air.mid -> opens that song and its folder
rem A folder or a file can also be dropped onto this .bat.

setlocal

rem Released zip: the binary sits next to this script. Source tree: it is
rem under target\release, and we build it if it is not there yet.
set "EXE=%~dp0steam-haptics-studio.exe"
if not exist "%EXE%" set "EXE=%~dp0target\release\steam-haptics-studio.exe"

if not exist "%EXE%" (
  if not exist "%~dp0Cargo.toml" (
    echo Binary not found next to this script.
    pause
    exit /b 1
  )
  echo Binary missing, building...
  if not defined CARGO set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
  pushd "%~dp0"
  cargo build --release
  if errorlevel 1 (
    echo.
    echo Build failed.
    popd
    pause
    exit /b 1
  )
  popd
)

start "" "%EXE%" %*
endlocal
