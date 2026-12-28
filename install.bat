@echo off
echo === Acer Display Center and Monitor CLI Installer ===
if not exist "%~dp0install.ps1" (
    echo Error: install.ps1 not found next to install.bat.
    pause
    exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1"
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" echo Installer exited with error code %RC%.
pause
exit /b %RC%
