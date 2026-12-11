# App de Android (Punto de corte)

`punto-corte.apk` abre en el teléfono el POS que corre en la computadora, por **Tailscale**.

## Instalar en el teléfono
1. Instala **Tailscale** (Play Store) y entra con la **misma cuenta** que en la computadora del POS.
   Déjalo en *Activo* y en Ajustes › Apps › Tailscale › Batería pon *Sin restricciones*.
2. En la computadora, el POS te dice la dirección en **Configuración › Celular** (algo como `http://100.x.x.x:3000`).
3. En el navegador del teléfono abre `http://100.x.x.x:3000/app/punto-corte.apk` e instala la app
   (acepta «instalar apps de origen desconocido»).
4. Abre **Punto de corte** y escribe esa dirección.

## Uso
- Es el mismo POS: la página la manda la computadora, así que se actualiza sola al actualizar el POS.
- **Descargas** van a *Descargas/PuntoCorte*. **Subir** abre el selector de archivos.
- **Imprimir ticket** usa la impresión de Android (impresora o «Guardar como PDF»).
- **Atrás** en la pantalla principal: *Recargar / Cambiar servidor / Salir*.
- Si no conecta en 20 s, te dice qué revisar (Tailscale activo en ambos, POS encendido).

## Volver a construirla
`construir.sh` usa las herramientas de Android de Debian/Ubuntu (aapt, dalvik-exchange, zipalign, apksigner).
La primera vez crea **tu** firma (`firma.keystore` y `firma.clave`); no se suben a GitHub. Guárdalas:
sin ellas el teléfono no acepta actualizaciones de la app (habría que desinstalarla y volver a instalarla).
Una app firmada por otra persona tampoco se instala encima de la tuya.
