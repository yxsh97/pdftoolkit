@echo off
setlocal
echo ============================================
echo   Installing Offline PDF Toolkit...
echo ============================================
set "INSTALL_DIR=%LOCALAPPDATA%\Programs\OfflinePDFToolkit"
set "EXE_SRC=%~dp0OfflinePDFToolkit.exe"
set "EXE_DST=%INSTALL_DIR%\OfflinePDFToolkit.exe"

if not exist "%EXE_SRC%" (
    echo ERROR: OfflinePDFToolkit.exe not found next to this installer.
    pause
    exit /b 1
)

if not exist "%INSTALL_DIR%" mkdir "%INSTALL_DIR%"
copy /Y "%EXE_SRC%" "%EXE_DST%" >nul
if errorlevel 1 (
    echo ERROR: Could not copy executable. Close Offline PDF Toolkit if it is running and try again.
    pause
    exit /b 1
)

powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$ws = New-Object -ComObject WScript.Shell; " ^
  "$startMenu = [Environment]::GetFolderPath('Programs'); " ^
  "$s1 = $ws.CreateShortcut((Join-Path $startMenu 'Offline PDF Toolkit.lnk')); " ^
  "$s1.TargetPath = '%EXE_DST%'; $s1.IconLocation = '%EXE_DST%,0'; $s1.Description = 'Offline PDF Toolkit'; $s1.Save(); " ^
  "$desktop = [Environment]::GetFolderPath('Desktop'); " ^
  "$s2 = $ws.CreateShortcut((Join-Path $desktop 'Offline PDF Toolkit.lnk')); " ^
  "$s2.TargetPath = '%EXE_DST%'; $s2.IconLocation = '%EXE_DST%,0'; $s2.Description = 'Offline PDF Toolkit'; $s2.Save();"

reg add "HKCU\Software\Classes\Applications\OfflinePDFToolkit.exe\shell\open\command" /ve /t REG_SZ /d "\"%EXE_DST%\" \"%%1\"" /f >nul
reg add "HKCU\Software\Classes\SystemFileAssociations\.pdf\shell\OfflinePDFToolkit" /ve /t REG_SZ /d "Open with Offline PDF Toolkit" /f >nul
reg add "HKCU\Software\Classes\SystemFileAssociations\.pdf\shell\OfflinePDFToolkit" /v "Icon" /t REG_SZ /d "\"%EXE_DST%\",0" /f >nul
reg add "HKCU\Software\Classes\SystemFileAssociations\.pdf\shell\OfflinePDFToolkit\command" /ve /t REG_SZ /d "\"%EXE_DST%\" \"%%1\"" /f >nul

echo.
echo Installed successfully!
echo - Start Menu and Desktop shortcuts created
echo - Added "Open with Offline PDF Toolkit" to PDF right-click menu
echo.
start "" "%EXE_DST%"
pause
