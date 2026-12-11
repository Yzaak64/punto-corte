# Punto de corte

POS para un taller de corte láser: tickets, materiales, placas y pedacería, diseños por material,
acomodo de piezas con **Nestbolt** y un panel para **TraceDraw**. Funciona en **Linux** y **Windows**,
con una app para **Android**, y todas las computadoras y teléfonos se conectan por **Tailscale**.

Los programas ya vienen compilados: basta con descargar el repositorio
(**Code › Download ZIP**, o `git clone`) e instalar.

```
punto-corte-linux/     POS para Linux (instalar.sh)
punto-corte-windows/   POS para Windows (Instalar.cmd)
android/               app del teléfono (punto-corte.apk) y su código
```
Cada carpeta del POS trae su panel de TraceDraw en `tracedraw-scripts/panel/`.

## Antes de empezar: Tailscale
Tailscale une tus computadoras y teléfonos en una red privada, aunque estén en redes distintas.
Crea una cuenta gratis en https://tailscale.com (con Google, Microsoft o GitHub) y usa **la misma cuenta
en todos** los dispositivos del POS.

## Un servidor, varios dispositivos
El **servidor** es la computadora donde viven los datos. Las demás computadoras y los teléfonos se
conectan a ella, y solo pueden entrar **mientras el servidor esté prendido**. El instalador pregunta
qué papel tiene cada computadora:

- **Esta computadora será el servidor:** instala la base de datos, te pide la cuenta del administrador
  del POS (o trae los datos de otro servidor, si quieres), comparte la carpeta del POS por Tailscale y
  lo deja encendiéndose solo.
- **Me conecto al servidor de otra computadora:** te pide la IP de Tailscale del servidor; aquí no se
  instala base de datos. TraceDraw de esta computadora queda mandando a la bandeja del servidor.

La IP del servidor y los datos para conectarse están en su POS › **Configuración › Celular**.

## Instalar
**Linux** (CachyOS/Arch, Ubuntu/Debian, Fedora):
```bash
cd punto-corte-linux
./instalar.sh
```
Instala lo que falte (PostgreSQL, Tailscale, etc.) y te guía.

**Windows** (10 u 11, 64 bits): copia `punto-corte-windows` a una carpeta fija (por ejemplo
`C:\PuntoCorte`) y doble clic en **Instalar.cmd**. Tailscale se instala aparte desde
https://tailscale.com/download/windows; el instalador te da el enlace y espera a que inicies sesión.

**Teléfono (Android):** instala Tailscale (Play Store) con la misma cuenta, abre en el navegador del
teléfono `http://IP-DEL-SERVIDOR:3000/app/punto-corte.apk` (o usa `android/punto-corte.apk`) y, en la
app, escribe `http://IP-DEL-SERVIDOR:3000`.

## Cambiar de servidor después
- **Pasar los datos** a la computadora nueva: en ella, `fish traer-datos.fish IP-VIEJA` (Linux) o
  **Traer datos.cmd** (Windows). Pide un administrador del POS viejo; allá no se borra nada.
  (También lo ofrece el instalador. Si no quieres traer nada, empiezas con el POS vacío.)
- **Elegir el servidor en cada dispositivo:** Linux, menú **Servidor › Elegir servidor…** de la app;
  Windows, **Punto de corte - Elegir servidor** en el menú Inicio; teléfono, botón Atrás › **Cambiar servidor**.

## Actualizar
Descarga el repositorio otra vez (o `git pull`) y corre `fish actualizar.fish` (Linux) o
**Actualizar.cmd** (Windows). Tus datos no se tocan.

## Datos que nunca están en este repositorio
Todo lo sensible se genera en cada computadora al instalar y está en `.gitignore`: la cuenta de
Tailscale, la IP del servidor (`servidor.conf`), la cuenta del administrador, la clave de la base de
datos, el secreto de las sesiones (`pos/servidor/.env`), la clave de la carpeta compartida
(`compartir.conf`), la base de datos, los archivos de los tickets, los respaldos y la firma de la app
de Android. No subas esos archivos.

## Más detalles
- Linux: `punto-corte-linux/LEEME.md` · Windows: `punto-corte-windows/LEEME.md`
- TraceDraw: `*/tracedraw-scripts/LEEME.md` · Android: `android/LEEME.md`
- Nestbolt (acomodador de piezas) trae su propia licencia en `*/nestbolt/`.
