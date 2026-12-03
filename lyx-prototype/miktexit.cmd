@echo off
rem Double-clickable launcher for miktexit. Arguments are passed through.
powershell -NoProfile -File "%~dp0miktexit.ps1" %*
