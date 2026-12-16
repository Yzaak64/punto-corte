# Punto de corte · Windows

Windows 10 u 11 de 64 bits. Todo vive en esta carpeta: ponla en un lugar fijo (por ejemplo
`C:\PuntoCorte`) **antes** de instalar, porque los accesos apuntan aquí.

## Instalar
Doble clic en **Instalar.cmd**. Si Windows dice «Windows protegió tu PC»: *Más información › Ejecutar de todos modos*.
1. **Tailscale:** se instala aparte desde https://tailscale.com/download/windows (el instalador te da el
   enlace, espera a que inicies sesión y sigue).
2. Pregunta si esta computadora es **el servidor** o **se conecta a otro**:
   - **Servidor:** descarga PostgreSQL (unos 300 MB, solo la primera vez), te pide la cuenta del
     administrador del POS (o trae los datos de otro servidor), pide **un** permiso de administrador
     para el firewall y la **carpeta compartida**, y deja el POS encendiéndose al iniciar sesión.
   - **Cliente:** te pide la IP del servidor y la clave de su carpeta, y deja TraceDraw mandando a su bandeja.
3. Pone **Punto de corte** en el menú Inicio y el escritorio.

## Uso
- **Abrir:** *Punto de corte* (menú Inicio o escritorio), en su propia ventana de Edge. El instalador
  crea esos accesos siempre; no hace falta volver a abrir el instalador para usar el POS. Si la
  configuración no se terminó, el acceso abre la configuración.
- **Acomodos y cortes** (en el POS): cada acomodo mandado desde TraceDraw, con su placa o pedacería
  (12, 12.1, 12.1.1…) y cuántas piezas. **Ticket:** Corte, Diseño y Mano de obra van por separado y el
  Balance calcula la ganancia con cada uno.
- **Merma por material:** en cada material (Parámetros de acomodo) pones desde qué medida un pedazo ya
  es merma; vacío = todo se guarda como pedacería. **Pedacería sin usar:** cuando algo lleva muchos días
  sin usarse (Configuración, 90 de fábrica) sale una alerta con la lista para Conservar, pasar a Merma o
  Desechar, y se puede imprimir para revisarla en el stock.
- **Cambiar de servidor:** *Punto de corte - Elegir servidor* (menú Inicio) o **Elegir servidor.cmd**.
- **Traer los datos de otro servidor:** **Traer datos.cmd** (pide un administrador del POS de allá).
- **Entrar:** la pantalla de inicio de sesión muestra la dirección del POS para las otras computadoras y
  el teléfono y, en la computadora servidor, los usuarios (toca uno para poner su correo). Cada equipo
  recuerda el último correo con el que se entró.
- **Contraseña olvidada:** en la computadora servidor, *Punto de corte - Cambiar contraseña* (menú Inicio)
  o **Cambiar clave.cmd**.
- **Apagar:** **Detener.cmd**.
- **Actualizar:** abre el `PuntoCorte-Setup-X.Y.Z.exe` nuevo (de GitHub › Releases): se instala en la
  misma carpeta, apaga el POS, cambia los programas y lo vuelve a abrir; tus datos no se tocan y la base
  aplica sola los cambios de la versión nueva (con un respaldo antes). Sin el instalador: descarga el zip
  nuevo a Descargas y **Actualizar.cmd**.
- **Otra copia del POS en la computadora** (por ejemplo una instalación vieja en Descargas): al instalar,
  actualizar o encender, si está encendida se apaga sola y se le quita el arranque automático, para que
  no choque con esta (mismo puerto de la base, 5433, y del POS, 3000). Al instalar desde cero, si esa
  copia tiene datos, pregunta si quieres traerlos. Si el puerto 5433 lo usa otro programa, la base se
  cambia sola al siguiente libre (queda en `base-datos\puerto.txt`).
- En el servidor, POS › **Configuración › Celular** dice la dirección para el teléfono y las otras
  computadoras, y los datos de la carpeta compartida (`\\100.x.x.x\PuntoCorte`, usuario `puntocorte`).
- El servidor está encendido mientras su sesión de Windows esté iniciada.
- **Respaldos:** cada noche a las 23:00 (o al prender si estaba apagada) en `base-datos\respaldos`.
  Con una memoria USB que tenga la carpeta `punto-corte-respaldos`, se copian ahí también.
- **Si algo falla:** `pos\servidor\servidor.log` y `base-datos\registro.log`.

## TraceDraw
Carga **juntos** `tracedraw-scripts\panel\PosLaser.bas` y `frmPOS.frm` y corre la macro **PanelPOS**
(detalles en `tracedraw-scripts\LEEME.md`). La bandeja ya queda configurada por el instalador.
