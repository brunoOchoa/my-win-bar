@echo off
cd /d "%~dp0"
set "MYBAR_HOME=%~dp0target\dados"
target\fast\myBar.exe --quit
rem Se uma copia caiu e deixou a barra do Windows escondida, ela volta aqui.
target\fast\myBar.exe --restore
