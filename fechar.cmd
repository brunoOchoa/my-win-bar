@echo off
cd /d "%~dp0"
set "SMOOTH_HOME=%~dp0target\dados"
target\fast\smooth.exe --quit
rem Se uma copia caiu e deixou a barra do Windows escondida, ela volta aqui.
target\fast\smooth.exe --restore
