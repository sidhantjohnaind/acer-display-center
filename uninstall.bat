@echo off
echo === Acer Monitor CLI ^& Daemon Uninstaller (Windows) ===
if not exist "%~dp0uninstall.ps1" (
    echo Error: uninstall.ps1 not found next to uninstall.bat.
    pause
    exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0uninstall.ps1"
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" echo Uninstaller exited with error code %RC%.
pause
exit /b %RC%
