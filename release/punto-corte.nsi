; Instalador de Punto de corte para Windows (se compila con makensis; ver crear-release.sh).
; Copia el programa a una carpeta fija (C:\PuntoCorte) y al final abre la configuración
; (Instalar.cmd: Tailscale, servidor o cliente, base de datos…). Si ya estaba instalado, actualiza
; los programas sin tocar tus datos y vuelve a abrir el POS.
Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!ifndef ORIGEN
  !define ORIGEN "..\punto-corte-windows"
!endif
!ifndef SALIDA
  !define SALIDA "PuntoCorte-Setup.exe"
!endif

Name "Punto de corte ${VERSION}"
OutFile "${SALIDA}"
InstallDir "C:\PuntoCorte"
; Al actualizar, la misma carpeta donde ya estaba.
InstallDirRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PuntoCorte" "InstallLocation"
; Sin administrador: los archivos quedan a nombre de tu usuario (lo necesita la base de datos).
; Lo que sí necesita administrador (firewall, carpeta compartida) lo pide la configuración.
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "Punto de corte ${VERSION}"

!define MUI_ICON "${ORIGEN}\windows\punto-corte.ico"
!define MUI_UNICON "${ORIGEN}\windows\punto-corte.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT "Se va a instalar Punto de corte ${VERSION}.$\r$\n$\r$\nAl terminar se abre la configuración: Tailscale, si esta computadora es el servidor o se conecta a otro, y la cuenta del administrador.$\r$\n$\r$\nSi ya lo tenías instalado, se actualizan los programas y tus datos no se tocan."
!define MUI_DIRECTORYPAGE_TEXT_TOP "Elige una carpeta fija (no Descargas). Aquí vivirán también tus datos: base de datos, archivos de los tickets y respaldos."
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Configurar / abrir Punto de corte ahora"
!define MUI_FINISHPAGE_RUN_FUNCTION Terminar

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=${LANG_SPANISH} "ProductName" "Punto de corte"
VIAddVersionKey /LANG=${LANG_SPANISH} "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=${LANG_SPANISH} "FileDescription" "Instalador de Punto de corte"
VIAddVersionKey /LANG=${LANG_SPANISH} "LegalCopyright" "Punto de corte"

Var YaConfigurado

Section "Punto de corte" SecPrincipal
  SetOutPath "$INSTDIR"
  ; Si ya estaba instalado: se apaga antes de reemplazar los programas.
  ${If} ${FileExists} "$INSTDIR\windows\detener.ps1"
    DetailPrint "Apagando el POS para actualizar…"
    nsExec::ExecToLog 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\windows\detener.ps1"'
  ${EndIf}
  StrCpy $YaConfigurado "0"
  ${If} ${FileExists} "$INSTDIR\pos\servidor\.env"
  ${OrIf} ${FileExists} "$INSTDIR\servidor.conf"
    StrCpy $YaConfigurado "1"
  ${EndIf}
  File /r "${ORIGEN}\*.*"
  ; Versión instalada (la lee el POS y sirve para saber de qué versión se actualiza).
  FileOpen $0 "$INSTDIR\version.txt" w
  FileWrite $0 "${VERSION}"
  FileClose $0
  ${If} $YaConfigurado == "1"
    DetailPrint "Revisando que nada choque con esta versión…"
    nsExec::ExecToLog 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\windows\al-actualizar.ps1" -SinAbrir'
  ${EndIf}
  ; Accesos para abrir el POS como cualquier programa (menú Inicio y escritorio), sin volver a
  ; usar este instalador. Se crean siempre, aunque la configuración no se termine: si falta
  ; configurar, el acceso abre la configuración.
  SetOutPath "$INSTDIR"
  CreateShortCut "$SMPROGRAMS\Punto de corte.lnk" "$WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe" '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "$INSTDIR\windows\abrir.ps1"' "$INSTDIR\windows\punto-corte.ico" 0 SW_SHOWMINIMIZED "" "Punto de corte"
  CreateShortCut "$DESKTOP\Punto de corte.lnk" "$WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe" '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "$INSTDIR\windows\abrir.ps1"' "$INSTDIR\windows\punto-corte.ico" 0 SW_SHOWMINIMIZED "" "Punto de corte"
  ; Desinstalador y registro en «Aplicaciones instaladas» (solo para este usuario).
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PuntoCorte" "DisplayName" "Punto de corte"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PuntoCorte" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PuntoCorte" "DisplayIcon" "$INSTDIR\windows\punto-corte.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PuntoCorte" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PuntoCorte" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PuntoCorte" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PuntoCorte" "NoRepair" 1
SectionEnd

Function Terminar
  ${If} $YaConfigurado == "1"
    ; Actualización (ya se revisó en la sección): se vuelve a abrir; la base aplica sus cambios al encender.
    Exec 'powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "$INSTDIR\windows\abrir.ps1"'
  ${Else}
    ; Primera vez: la configuración guiada en su ventana.
    Exec '"$INSTDIR\Instalar.cmd"'
  ${EndIf}
FunctionEnd

Section "Uninstall"
  ${If} ${FileExists} "$INSTDIR\windows\detener.ps1"
    nsExec::ExecToLog 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\windows\detener.ps1"'
  ${EndIf}
  Delete "$SMPROGRAMS\Punto de corte.lnk"
  Delete "$SMPROGRAMS\Punto de corte - Elegir servidor.lnk"
  Delete "$SMPROGRAMS\Punto de corte - Cambiar contraseña.lnk"
  Delete "$DESKTOP\Punto de corte.lnk"
  Delete "$SMSTARTUP\Punto de corte (servidor).lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PuntoCorte"
  ; Programas
  RMDir /r "$INSTDIR\windows"
  RMDir /r "$INSTDIR\pos\pos-laser-v2"
  RMDir /r "$INSTDIR\pos\servidor\bin"
  RMDir /r "$INSTDIR\nestbolt"
  RMDir /r "$INSTDIR\tracedraw-scripts"
  RMDir /r "$INSTDIR\base-datos\esquema"
  RMDir /r "$INSTDIR\base-datos\windows"
  Delete "$INSTDIR\*.cmd"
  Delete "$INSTDIR\LEEME.md"
  Delete "$INSTDIR\version.txt"
  ; Datos: solo si lo pides (por defecto se quedan, por si vuelves a instalar).
  MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 "¿Borrar también TUS DATOS de esta computadora?$\r$\n(base de datos, archivos de los tickets, respaldos y configuración)$\r$\n$\r$\nNo = se quedan en $INSTDIR por si vuelves a instalar." IDNO conservar
    RMDir /r "$INSTDIR\base-datos"
    RMDir /r "$INSTDIR\archivos"
    RMDir /r "$INSTDIR\pos"
    Delete "$INSTDIR\servidor.conf"
    Delete "$INSTDIR\compartir.conf"
  conservar:
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR\pos\servidor"
  RMDir "$INSTDIR\pos"
  RMDir "$INSTDIR"
SectionEnd
