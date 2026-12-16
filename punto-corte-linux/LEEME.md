# Punto de corte · Linux

## Instalar
```bash
./instalar.sh
```
Se puede volver a correr: lo que ya está hecho lo salta. Pasos:
1. Instala lo que falta (PostgreSQL, fish, webkit2gtk, Tailscale…) en CachyOS/Arch, Ubuntu/Debian o Fedora.
2. Conecta **Tailscale** (te da un enlace para iniciar sesión).
3. Pregunta si esta computadora es **el servidor** o **se conecta a otro**:
   - **Servidor:** te pide la cuenta del administrador del POS (o trae los datos de otro servidor),
     crea la base, comparte la carpeta del POS por Tailscale y deja el POS encendiéndose solo.
   - **Cliente:** te pide la IP del servidor y deja TraceDraw mandando a su bandeja.
4. Pone **Punto de corte** en el menú de aplicaciones.

## Uso
- Pedacería: en cada material se configura desde qué medida un pedazo ya es merma (vacío = todo se
  guarda). Cuando una pedacería lleva muchos días sin usarse (Configuración, 90 de fábrica) sale una
  alerta con la lista para Conservar, pasar a Merma o Desechar (Acomodos y cortes › Pedacería sin usar).
- Abrir: «Punto de corte» en el menú de aplicaciones o en el escritorio (si no está: `fish instalar-acceso.fish` una vez), o `./punto-corte`. Menú **Servidor › Elegir servidor…** para
  usar el POS de otra computadora o volver al de esta.
- En el servidor, **Configuración › Celular** dice la dirección para el teléfono y las otras
  computadoras, y los datos de la carpeta compartida.
- Actualizar: `fish actualizar.fish` (con git hace `git pull`; si no, usa el zip más nuevo de Descargas).
- Pasar los datos de otro servidor a esta computadora: `fish traer-datos.fish 100.x.x.x`.

## Scripts
```
instalar.sh            instalación (servidor o cliente)
actualizar.fish        actualizar
iniciar.fish / detener.fish    encender / apagar el POS a mano
instalar-servicio.fish el POS se enciende solo al prender (servicio de usuario pos-laser)
instalar-respaldos.fish respaldo diario automático
compartir.fish         compartir la carpeta del POS por Tailscale (usuario «puntocorte»); --quitar
montar-carpeta.fish    (cliente) abrir la carpeta del servidor para TraceDraw
traer-datos.fish       traer base + archivos de otro servidor
prueba-nestbolt.fish   probar Nestbolt con una pieza (pruebas/ejemplo.svg)
base-datos/            PostgreSQL propio del POS, respaldos, restaurar, cambiar-clave
pos/                   servidor (bin/server y código) y pantallas (pos-laser-v2)
nestbolt/              acomodador de piezas
escritorio/            código de la app de escritorio (./punto-corte)
tracedraw-scripts/     panel de TraceDraw (cargar juntos PosLaser.bas y frmPOS.frm)
```
Contraseña olvidada: `fish base-datos/cambiar-clave.fish tu@correo.com ClaveNueva`.
La pantalla de inicio de sesión muestra la dirección del POS para las otras computadoras y el teléfono y,
en la computadora servidor, los usuarios (toca uno para poner su correo).

Si el servidor no corre en tu sistema (librerías distintas), `instalar.sh` lo compila solo (`compilar.fish`).
