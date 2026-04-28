@echo off
cd /d "%~dp0"
powershell -ExecutionPolicy Bypass -File setup-github.ps1
pause
