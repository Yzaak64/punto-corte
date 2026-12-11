@echo off
rem Trae a esta PC los datos del POS de otro servidor (cuando esta PC pasa a ser el servidor).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0windows\traer-datos.ps1"
pause
