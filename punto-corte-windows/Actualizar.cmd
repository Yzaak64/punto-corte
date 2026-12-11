@echo off
rem Busca punto-corte-v2-windows.zip en Descargas y actualiza (tus datos no se tocan).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0windows\actualizar.ps1"
pause
