# POS Láser v2 · Venta, diseño, acomodo y corte

Flujo completo: **Proveedor → Compra → Material → Ticket**, con diseño en TraceDraw, acomodo en placas y retazos con Nestbolt y cierre de corte que registra la pedacería real.

```
pos/servidor/
├── server/          API que usa la v2
├── geometria/       Lectura de colores del SVG, regiones, placas con huecos
├── migrations/      010_flujo_v2_diseno_pedaceria.sql
├── legado/          Servidor anterior, solo como referencia (no se compila)
├── bin/server       Programa compilado
└── .env.ejemplo
```

## Instalación

No hay instalación: `iniciar.fish` en la carpeta principal crea la base, genera `.env` y arranca (ver su LEEME.md).
Variables del servidor: `.env.ejemplo`. Migración: `migrations/010_flujo_v2_diseno_pedaceria.sql`.

## El flujo, paso a paso

1. **Cotización (POS).** Creas el ticket y pegas (Ctrl+V), arrastras o eliges las imágenes de referencia. Se ven en miniatura y en grande al hacer clic.
2. **Diseño tentativo (TraceDraw).** Diseñas con los colores de operación y ejecutas `pos-guardar-tentativo.js`. En el POS, desde **📥 Bandeja › Guardar**, queda como v1, v2… En el ticket, el botón **🧩** muestra las versiones y **Calcular estimado** da el precio sugerido, que puedes usar como total.
3. **Aprobación (POS).** Con anticipo, o al pasar a Diseño/Corte/Corrección, el material de las filas del ticket se **aparta** y sale del stock disponible. Si no alcanza, se crea una compra 🚨 urgente.
4. **Preparar el corte (TraceDraw).** Seleccionas las piezas de un material y ejecutas `pos-acomodar.js`.
5. **Acomodo (Nestbolt).** En **📥 Bandeja › Acomodar** eliges las copias y se abre la pantalla de acomodo. Primero intenta con retazos y placas ya usadas del **mismo material**; si no caben, usa una placa nueva. Puedes mover piezas, girarlas (R) o empujarlas con las flechas. Cada cambio se revisa solo.
6. **Cortar.** «Confirmar y generar archivos» guarda el SVG para el láser (sin cian, blanco ni amarillo) en `02_produccion/<material>/` y uno por operación en `02_produccion/<material>/<operación>/`. Las placas quedan apartadas para el ticket.
7. **Cerrar el corte.** En la misma pantalla, «Cerrar corte»: la placa se queda con sus nuevos huecos (amarillo), las regiones cian salen en naranja como pedacería y lo que se haya separado de la placa sale en gris como merma. Haz clic en cualquiera para cambiarla y anota cuánto tardó el corte.

## Carpetas de cada ticket

```
archivos/tickets/T-0012_juan-perez/
├── 00_referencia/              imágenes del cliente
├── 01_tentativo/               v1_…svg, v2_…svg
└── 02_produccion/MDF-3mm/
    ├── T-0012-acomodo5-placa3.svg      todo junto, para el láser
    ├── corte/                          solo corte
    ├── grabado-relleno/                solo grabado
    └── diseno/                         lo que llegó de TraceDraw
```

Todo queda registrado en la tabla `archivos_ticket`. Los archivos borrados desde el POS van a `archivos/_papelera`.

## Configuración (POS › Apartado: Configuración)

- **Colores de operación:** qué hace cada color y cuáles se quitan al exportar.
- **Valores generales:** margen de borde, separación, rotación y tiempo de acomodo, cargo mínimo y costo por minuto.
- **Tarifas:** precio por cm (corte, marcado) o por cm² (grabado), general o por material, más los minutos estimados.
- **Calidades de grabado:** rápido ×1, normal ×1.5, fino ×2.5.
- **Ajuste con tiempos reales:** con 3 o más cortes cerrados de un material, sugiere subir o bajar sus tarifas y las ajusta con un clic.

Cada material tiene además sus propios parámetros de acomodo (en su formulario, «Parámetros de acomodo»). Vacíos, usan los valores generales.

**Placas y pedacería:** en Materiales, el botón **🪵 Placas** muestra cada placa y retazo con su forma, permite agregar retazos a mano y pasarlos a merma.

## Cambios importantes respecto a la versión anterior

- **El servidor es nuevo.** La v2 y el servidor anterior usaban nombres de campo distintos (`cliente` contra `cliente_nombre`, PUT contra PATCH, etc.); este servidor habla el formato de la v2. La interfaz vieja `desktop/ui` ya no funciona con él.
- **Todas las rutas piden sesión.** Antes casi ninguna lo hacía: cualquiera con acceso a la red podía leer o cambiar datos.
- Lo que la v2 manda sin columna propia se guarda en `datos_v2` (JSONB) y se devuelve igual, así no se pierde.
- Se desactivó en la v2 la creación de "pedacería" estimada al guardar tickets y las compras urgentes del lado del navegador (ahora las hace el servidor; antes se duplicaban).
- Se corrigió que al editar un ticket la descripción se abría vacía y no dejaba guardar.
- El modo sin conexión quedó completo: cola de cambios, archivos incluidos, reintentos y sincronización al volver la red.

## Límites conocidos

- Solo los **SVG** se miden y se acomodan. CDR, DXF, AI y PDF se guardan, pero hay que exportarlos a SVG para medirlos.
- Las imágenes giradas dentro de un SVG se toman por su caja (sin el giro).
- Nestbolt es reciente (versión 0.2) y TraceDraw está en etapa alfa: si alguno cambia, los scripts y la conexión podrían necesitar ajustes.
- Proponer un acomodo tarda hasta 2 veces el «tiempo de acomodo» del material (30 s por defecto).
