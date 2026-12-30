@echo off
rem Compila e abre no lugar da barra do Windows. fechar.cmd traz a do Windows de volta.
rem Os dados ficam em target\dados, os mesmos de testar.cmd.
cd /d "%~dp0"
set "MYBAR_HOME=%~dp0target\dados"
if exist target\fast\myBar.exe target\fast\myBar.exe --quit
cargo build -p mybar-shell --profile fast
if errorlevel 1 (
  pause
  exit /b 1
)
if not exist target\dados mkdir target\dados
start "" target\fast\myBar.exe
