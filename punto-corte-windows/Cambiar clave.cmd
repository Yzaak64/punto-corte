@echo off
rem Cambia la contraseña de un usuario del POS (en la computadora servidor).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0windows\cambiar-clave.ps1"
