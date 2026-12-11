@echo off
rem Elige si esta PC usa su propio servidor del POS o el de otra computadora.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0windows\elegir-servidor.ps1"
pause
