@echo off
cd /d "%~dp0"
set "SMOOTH_HOME=%~dp0target\dados"
target\fast\smooth.exe --quit
