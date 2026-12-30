@echo off
rem Compila e abre ao lado da barra do Windows. Os dados ficam em target\dados.
cd /d "%~dp0"
set "MYBAR_HOME=%~dp0target\dados"
if exist target\fast\myBar.exe target\fast\myBar.exe --quit
cargo build -p mybar-shell --profile fast
if errorlevel 1 (
  pause
  exit /b 1
)
if not exist target\dados mkdir target\dados
start "" target\fast\myBar.exe --try
