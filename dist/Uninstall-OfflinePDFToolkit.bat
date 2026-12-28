@echo off
setlocal
echo Uninstalling Offline PDF Toolkit...
taskkill /IM OfflinePDFToolkit.exe /F >nul 2>&1
set "INSTALL_DIR=%LOCALAPPDATA%\Programs\OfflinePDFToolkit"
if exist "%INSTALL_DIR%" rmdir /S /Q "%INSTALL_DIR%"

powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$sm = Join-Path ([Environment]::GetFolderPath('Programs')) 'Offline PDF Toolkit.lnk'; if (Test-Path $sm) { Remove-Item $sm -Force }; " ^
  "$dk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Offline PDF Toolkit.lnk'; if (Test-Path $dk) { Remove-Item $dk -Force };"

reg delete "HKCU\Software\Classes\Applications\OfflinePDFToolkit.exe" /f >nul 2>&1
reg delete "HKCU\Software\Classes\SystemFileAssociations\.pdf\shell\OfflinePDFToolkit" /f >nul 2>&1

echo Offline PDF Toolkit has been uninstalled.
pause
