@echo off
rem Launch hidden: no console window, so QuickEdit selection can never pause startup.
start "" /MIN powershell -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "%~dp0ApplyMate-launch.ps1" -InstallRoot "%~dp0."
exit /b
