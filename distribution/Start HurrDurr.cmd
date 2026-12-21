@echo off
setlocal
set "HURRDURR_CONFIG_PATH=%~dp0lightweight.toml"
"%~dp0hurrdurr.exe" --session hd-v120
if errorlevel 1 pause
endlocal
