# Panel POS Láser para TraceDraw

Una macro con ventana: **PanelPOS**. Se abre en una pantalla de inicio con tres apartados.

## Instalarlo (una sola vez, y cada vez que te mande una versión nueva)

1. **Herramientas › Macros › Administrador de macros**: si ya hay un proyecto del panel (frmPOS o PosLaser), **Descárgalo**.
2. **Herramientas › Macros › Cargar proyecto de macros**: entra a `tracedraw-scripts/panel/` y selecciona **juntos** `PosLaser.bas` y `frmPOS.frm` (Ctrl+clic).
3. Atajo: **Opciones › Personalización › Comandos**, categoría **Macros**, `PanelPOS` → Teclas de acceso directo.

En la pantalla de inicio está la **carpeta bandeja del POS** (`archivos/bandeja` de esta instalación). El panel y el POS se comunican por esa carpeta: el POS deja ahí, cada pocos segundos, `_pos/datos.txt` con los tickets abiertos, sus materiales y las placas libres.

## Asignar colores

- La lista muestra qué es cada color. Empieza vacía: asignas uno por uno.
- **Color**: la paleta del documento. Si hay algo seleccionado en el dibujo, se usan sus colores.
- **Asignar** · **Quitar color** · **De fábrica** (deja la tabla vacía).
- **Revisar colores** dice qué operaciones hay y qué colores no tienen operación.
- **Material del negocio (placa y pedacería)**: asigna aquí el color con el que quieres ver las placas y la pedacería. Es obligatorio para usar Corte (Nuevo, Elegir espacio, Usar este espacio y Mandar acomodo no funcionan sin él). Ese color nunca se manda a cortar.
- Valen para todos los dibujos. Cada vez que mandas algo, el POS aprende esta tabla y usa solo esa.

## Tentativo

- **Folio**: escribe para buscar (folio, cliente o descripción) y elige.
- **Guardar tentativo**: guarda el **CDR** en la carpeta del ticket y lo sube al POS junto con el SVG para medir (lo seleccionado, o toda la página). Se sube solo, no hay que aceptar nada en el POS.
- Si el ticket ya tiene tentativo, pregunta: **Sí** lo reemplaza (el anterior va a `archivos/_papelera`), **No** lo guarda como otra versión.

## Corte

1. **Folio** primero (así la lista de materiales solo trae los del ticket).
2. **Material**: los materiales de ese ticket.
3. Una de dos:
   - **Nuevo (placa completa)**: dibuja la placa entera del material, con su color, para que acomodes encima.
   - **Elegir espacio**: selecciona tus piezas y presiónalo. El POS busca en la pedacería y placas de ese material los **3 mejores espacios** (primero la pedacería). Elige uno de la lista y **Usar este espacio**: se pone en el dibujo con el color del material y tus piezas ya acomodadas (reemplaza a las que seleccionaste; Ctrl+Z lo deshace).
   - **Varias pedacerías** (con **Máx. pedacerías**): selecciona tus piezas y presiónalo. Para cada pieza el POS
     ve en qué pedacerías cabe y las reparte en varias, **primero las más chicas**, usando como mucho el número
     que pongas en *Máx. pedacerías* (10 de entrada). El mensaje dice cuántas pedacerías hay donde cabe alguna
     pieza y cuántas se usan. Si quieres usar menos, baja el número y vuelve a presionarlo (con menos
     pedacerías tiene que usar unas más grandes). **Usar este espacio** pone esas pedacerías una al lado de la otra.
   - **Respuesta del POS:** al presionar Elegir espacio, Varias pedacerías o Mandar acomodo, el panel espera
     **solo** a que el POS termine y muestra «✓ Listo, el POS terminó» con el resultado (mientras tanto TraceDraw
     queda ocupado). Si el POS no toma el pedido en 30 s (cerrado, otra bandeja) o tarda más de 4 min, el panel
     suelta TraceDraw y lo dice; **Ver respuesta del POS** recoge la respuesta después o explica en qué va.
   - Lo **amarillo** es lo que ya está cortado o apartado en esa placa o pedacería: queda **bloqueado** junto
     con la placa, para que no se mueva al acomodar.
4. **Mandar acomodo al POS**: **selecciona las piezas** acomodadas sobre la placa y presiónalo. Te pregunta si de acuerdo a la colocación aceptas que así se realizarán los cortes (**Sí / No**); solo con *Sí* se manda. Lo seleccionado fuera de la placa no se manda. Si en la página hay **varias placas o pedacerías**, selecciona todas las piezas: se manda un corte por cada una (el aviso dice cuántas piezas van en cada placa) y la respuesta trae el resultado de cada una. El POS revisa margen y separación y contesta en el mismo panel. Si cumple, aparta solo lo que ocupan las piezas; al cerrar el corte (ticket en Listo) eso se descuenta y lo que sobra queda como pedacería con su forma, para el siguiente trabajo.

   - El mensaje de respuesta dice en qué **placa o pedacería** quedó y cuántas piezas. La pedacería
     lleva el número de la placa de la que salió (**12.1** = primera pedacería de la placa 12). Todo
     queda en el POS › **Acomodos y cortes**.
   - **Textos:** si hay textos sin convertir a curvas, el panel pregunta: *Sí* los convierte a curvas
     y sigue (Ctrl+Z lo deshace), *No* manda sin ellos, *Cancelar* no manda.
   - **Si el POS tarda** (Nestbolt calculando), el panel espera solo unos segundos y te devuelve
     TraceDraw para que sigas trabajando; la respuesta la recoges con **Ver respuesta del POS**.
     Presionar varias veces un botón mientras trabaja ya no repite el envío.

## Configuración de materiales

Elige el material (escribe para buscar por nombre, proveedor o lugar) y ajusta: **margen al borde** del material, **separación entre piezas**, **giro de piezas** y **tiempo de Nestbolt**. (El color ya no va aquí: es el de «Material del negocio» en Asignar colores.) Vacío = usar el valor general. **Guardar en el POS** lo guarda en ese material (cada proveedor es un material distinto).

## Cómo respeta tu diseño

Cada objeto que seleccionas (un grupo o figuras combinadas/soldadas) se acomoda **completo**: ranuras, encajes, grabados y trazos internos se quedan exactamente donde los dibujaste. Las ranuras que tocan la orilla se toman como parte de la pieza. Si dos piezas comparten una línea, cada una conserva su orilla completa.

La placa/pedacería se dibuja solo con relleno (sin contorno), hasta abajo y **bloqueada**: puedes mover tu diseño encima sin agarrarla. Para moverla, desbloquéala con clic derecho › Desbloquear.


## TraceDraw en otra computadora
Si el POS está en otra PC, la bandeja se usa por la **carpeta compartida** (solo por Tailscale):
en el panel, *Carpeta bandeja del POS* = `\\100.x.x.x\PuntoCorte\bandeja` (Windows). El usuario y la clave
están en el POS › Configuración › Celular. En Linux, monta antes `smb://100.x.x.x/PuntoCorte` y usa esa ruta.
El panel funciona igual en Windows y en Linux.
