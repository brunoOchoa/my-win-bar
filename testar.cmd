@echo off
rem Compila e abre ao lado da barra do Windows. Os dados ficam em target\dados.
cd /d "%~dp0"
set "SMOOTH_HOME=%~dp0target\dados"
if exist target\fast\smooth.exe target\fast\smooth.exe --quit
cargo build -p smooth-shell --profile fast
if errorlevel 1 (
  pause
  exit /b 1
)
if not exist target\dados mkdir target\dados
start "" target\fast\smooth.exe --try
