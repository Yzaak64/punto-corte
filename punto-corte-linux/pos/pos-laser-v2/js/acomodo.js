// Pantalla de acomodo: el acomodo se hace en TraceDraw sobre la plantilla de la placa.
// Aquí se revisa (margen interior y separación con Nestbolt), se ajusta con Nestbolt si hace falta,
// se confirma y, al terminar de cortar, se cierra el corte con la máquina y el tiempo de láser.
// Coordenadas de placa en mm, origen arriba a la izquierda. Nestbolt usa y hacia arriba; la colocación
// guarda su propia transformación (translation, rotation_radians) y aquí se convierte a matriz SVG.

const params = new URLSearchParams(location.search);
const ACOMODO_ID = params.get("id");
const NS = "http://www.w3.org/2000/svg";

let acomodo = null; // respuesta del servidor
let cambios = new Map(); // indice de colocación -> transform editada
let elegida = null; // indice de colocación elegida
let problemasPorIndice = new Set();
let modoCierre = false;
let cierre = null; // previsualización del cierre
let temporizadorValidacion = null;

// ---------------------------------------------------------------- utilidades

function el(etiqueta, atributos = {}, padre = null) {
  const n = document.createElementNS(NS, etiqueta);
  for (const [k, v] of Object.entries(atributos)) if (v != null) n.setAttribute(k, v);
  if (padre) padre.appendChild(n);
  return n;
}

function rutaDeAnillos(anillos) {
  return (anillos || [])
    .map((a) => a.map((p, i) => `${i ? "L" : "M"}${p[0]} ${p[1]}`).join(" ") + " Z")
    .join(" ");
}

function matrizDe(transform, alto, dx, dy) {
  const [tx, ty] = transform.translation;
  const th = transform.rotation_radians || 0;
  const c = Math.cos(th);
  const s = Math.sin(th);
  const f = (x, y) => {
    const lx = x + dx;
    const ly = -(y + dy);
    return [c * lx - s * ly + tx, alto - (s * lx + c * ly + ty)];
  };
  const [e, ff] = f(0, 0);
  const [x1, y1] = f(1, 0);
  const [x2, y2] = f(0, 1);
  return { a: x1 - e, b: y1 - ff, c: x2 - e, d: y2 - ff, e, f: ff, aplicar: f };
}

function textoMatriz(m) {
  return `matrix(${m.a} ${m.b} ${m.c} ${m.d} ${m.e} ${m.f})`;
}

function transformActual(col) {
  return cambios.get(col.indice) || col.transform;
}

function placaDe(id) {
  return acomodo.placas.find((p) => p.placa_id === id);
}

function piezaDe(numero) {
  return acomodo.piezas.find((p) => p.numero === numero);
}

async function pedir(ruta, opciones = {}) {
  const res = await apiFetch(ruta, opciones);
  const texto = await res.text();
  let datos = null;
  try {
    datos = texto ? JSON.parse(texto) : null;
  } catch (_) {
    datos = texto;
  }
  if (!res.ok) throw new Error((datos && datos.error) || `HTTP ${res.status}`);
  return datos;
}

function mostrarMensaje(html) {
  document.getElementById("acomodo-mensajes").innerHTML = html;
}

// ---------------------------------------------------------------- dibujo del acomodo

function dibujarPlaca(placa, contenedor, opciones = {}) {
  const tarjeta = document.createElement("div");
  tarjeta.className = "lienzo-placa";
  const titulo = placa.tipo === "retazo" ? "Retazo" : "Placa";
  tarjeta.innerHTML = `<h3>${titulo} #${placa.placa_id} · ${Math.round(placa.ancho_mm)} × ${Math.round(placa.alto_mm)} mm${
    placa.area_util_cm2 != null ? ` · útil ${placa.area_util_cm2} cm²` : ""
  }${placa.area_util_restante_cm2 != null ? ` · queda útil ${placa.area_util_restante_cm2} cm²` : ""}</h3>`;
  const margen = 6;
  const svg = el("svg", {
    viewBox: `${-margen} ${-margen} ${placa.ancho_mm + margen * 2} ${placa.alto_mm + margen * 2}`,
    role: "img",
    "aria-label": `${titulo} ${placa.placa_id}`,
  });
  el("path", { d: rutaDeAnillos(placa.contorno), class: "material", "fill-rule": "evenodd" }, svg);
  if (placa.zonas_cortadas?.length) el("path", { d: rutaDeAnillos(placa.zonas_cortadas), class: "zona-cortada", "fill-rule": "evenodd" }, svg);
  if (placa.zonas_grabadas?.length) el("path", { d: rutaDeAnillos(placa.zonas_grabadas), class: "zona-grabada", "fill-rule": "evenodd" }, svg);
  // Marca de la esquina de origen
  el("path", { d: "M0 12 L0 0 L12 0", fill: "none", stroke: "#f8fafc", "stroke-width": 1.2 }, svg);
  tarjeta.appendChild(svg);
  contenedor.appendChild(tarjeta);
  if (opciones.alDibujar) opciones.alDibujar(svg, placa);
  return svg;
}

function dibujarPiezas(svg, placa) {
  const { dx, dy } = acomodo.desplazamiento;
  acomodo.colocaciones
    .filter((c) => c.placa_id === placa.placa_id)
    .forEach((col) => {
      const pieza = piezaDe(col.pieza);
      if (!pieza) return;
      // Cada pieza trae su propio desplazamiento (en Nestbolt van separadas).
      const m = matrizDe(transformActual(col), placa.alto_mm, pieza.dx ?? dx, pieza.dy ?? dy);
      const g = el("g", {
        class: `pieza${elegida === col.indice ? " elegida" : ""}${problemasPorIndice.has(col.indice) ? " con-problema" : ""}`,
        transform: textoMatriz(m),
        "data-indice": col.indice,
        tabindex: 0,
      }, svg);
      el("path", { d: rutaDeAnillos([pieza.contorno]), class: "huella" }, g);
      (pieza.regiones_taller || []).forEach((r) => el("path", { d: rutaDeAnillos(r), class: "taller", "fill-rule": "evenodd" }, g));
      pieza.elementos.forEach((e) => {
        el("path", {
          d: e.d,
          fill: e.fill && !["#00ffff", "#ffffff", "#ffff00"].includes(e.fill) ? e.fill : "none",
          stroke: e.stroke || "none",
          "stroke-width": 0.6,
          "vector-effect": "non-scaling-stroke",
          "pointer-events": "none",
        }, g);
      });
    });
}

// El acomodo se mueve en TraceDraw (o con «Ajustar con Nestbolt»), no aquí.

function listaCambios() {
  return Array.from(cambios.entries()).map(([indice, transform]) => ({ indice, transform }));
}

function programarValidacion() {
  clearTimeout(temporizadorValidacion);
  temporizadorValidacion = setTimeout(validar, 400);
}

async function validar() {
  mostrarMensaje(`<p class="texto-suave">Revisando…</p>`);
  try {
    const v = await pedir(`/acomodos/${ACOMODO_ID}/validar`, { method: "POST", body: JSON.stringify({ cambios: listaCambios() }) });
    problemasPorIndice = new Set((v.reporte?.violations || []).flatMap((x) => x.placements || []));
    dibujarTodo();
    mostrarMensaje(
      v.valida
        ? `<p class="correcto">✓ El acomodo es válido.</p>`
        : `<h3>Hay que corregir</h3>${(v.problemas || []).map((p) => `<p class="problema">• ${escaparHtml(p)}</p>`).join("")}`
    );
    document.getElementById("btn-confirmar")?.toggleAttribute("disabled", !v.valida);
    return v.valida;
  } catch (err) {
    mostrarMensaje(`<p class="problema">${escaparHtml(err.message)}</p>`);
    return false;
  }
}

async function confirmar() {
  const boton = document.getElementById("btn-confirmar");
  boton?.setAttribute("disabled", "");
  mostrarMensaje(`<p class="texto-suave">Generando los archivos para el láser…</p>`);
  try {
    const r = await pedir(`/acomodos/${ACOMODO_ID}/confirmar`, { method: "POST", body: JSON.stringify({ cambios: listaCambios() }) });
    acomodo = r;
    cambios.clear();
    dibujarTodo();
    const archivos = (r.archivos_generados || []).map((a) => `<li>${escaparHtml(a.ruta)}</li>`).join("");
    mostrarMensaje(`<p class="correcto">✓ Acomodo confirmado. Las placas quedaron apartadas para este ticket.</p>
      <p class="texto-suave">Archivos para el láser:</p><ul class="lista-ayuda">${archivos}</ul>
      <p class="texto-suave">Cuando termines de cortar, usa «Cerrar corte».</p>`);
  } catch (err) {
    boton?.removeAttribute("disabled");
    mostrarMensaje(`<p class="problema">${escaparHtml(err.message)}</p>`);
  }
}

async function cancelar() {
  if (!confirm("¿Cancelar este acomodo? Las placas apartadas vuelven a estar disponibles.")) return;
  try {
    await pedir(`/acomodos/${ACOMODO_ID}/cancelar`, { method: "POST" });
    await cargar();
  } catch (err) {
    mostrarMensaje(`<p class="problema">${escaparHtml(err.message)}</p>`);
  }
}

async function descargarArchivosLaser() {
  try {
    const tk = await pedir(`/tickets/${acomodo.ticket_id}`);
    const delAcomodo = (tk.archivos || []).filter((a) => a.etapa === "produccion" && a.operacion === "acomodo" && a.nombre.includes(`acomodo${ACOMODO_ID}`));
    for (const a of delAcomodo) {
      const res = await apiFetch(`/archivos/${a.id}/descargar`);
      await guardarBlob(await res.blob(), a.nombre);
    }
  } catch (err) {
    mostrarMensaje(`<p class="problema">${escaparHtml(err.message)}</p>`);
  }
}

// ---------------------------------------------------------------- cierre de corte

let maquinas = [];

async function iniciarCierre() {
  try {
    const m = await pedir("/maquinas");
    maquinas = (m.maquinas || []).filter((x) => x.activo);
    cierre = await pedir(`/acomodos/${ACOMODO_ID}/cierre`);
    modoCierre = true;
    dibujarTodo();
  } catch (err) {
    mostrarMensaje(`<p class="problema">${escaparHtml(err.message)}</p>`);
  }
}

function dibujarCierre(contenedor) {
  cierre.placas.forEach((placa) => {
    dibujarPlaca(placa, contenedor, {
      alDibujar: (svg) => {
        placa.piezas_sueltas.forEach((s) => {
          const p = el("path", {
            d: rutaDeAnillos(s.anillos),
            class: `suelta ${s.guardar ? "guardar" : "merma"}`,
            "fill-rule": "evenodd",
            tabindex: 0,
          }, svg);
          const t = el("title", {}, p);
          t.textContent = `${s.origen === "taller" ? "Marcada en cian" : s.origen === "hueco" ? "Dentro de una pieza (ej. el centro de una A)" : "Parte separada de la placa"} · ${s.area_cm2} cm² · clic para cambiar`;
          const alternar = () => {
            s.guardar = !s.guardar;
            p.setAttribute("class", `suelta ${s.guardar ? "guardar" : "merma"}`);
            resumenCierre();
          };
          p.addEventListener("click", alternar);
          p.addEventListener("keydown", (ev) => (ev.key === "Enter" || ev.key === " ") && (ev.preventDefault(), alternar()));
        });
      },
    });
  });
  resumenCierre();
}

function resumenCierre() {
  const sueltas = cierre.placas.flatMap((p) => p.piezas_sueltas);
  const guardar = sueltas.filter((s) => s.guardar);
  const estimado = cierre.minutos_estimados != null ? Number(cierre.minutos_estimados).toFixed(1) : "";
  document.getElementById("acomodo-resumen").innerHTML = `
    <h3>Cerrar corte</h3>
    <p class="texto-suave">Naranja se guarda como pedacería; gris es merma. Haz clic en una pieza para cambiarla.</p>
    <div class="dato"><span>Piezas sueltas</span><span>${sueltas.length}</span></div>
    <div class="dato"><span>A pedacería</span><span>${guardar.length}</span></div>
    <div class="dato"><span>A merma</span><span>${sueltas.length - guardar.length}</span></div>
    <div class="campo" style="margin-top:10px;">
      <label for="maquina-cierre">Máquina con la que se hizo *</label>
      ${maquinas.length
        ? `<select id="maquina-cierre"><option value="">Elegir…</option>${maquinas.map((q) => `<option value="${q.id}">${escaparHtml(q.nombre)} (${escaparHtml(q.tipo)})</option>`).join("")}</select>`
        : `<p class="problema">No hay máquinas registradas. Regístralas en Configuración › Máquinas.</p>`}
    </div>
    <div class="campo" style="margin-top:10px;">
      <label for="minutos-reales">Tiempo de láser (minutos) *</label>
      <input type="number" id="minutos-reales" min="0" step="0.5" placeholder="${estimado ? `Estimado: ${estimado}` : "Minutos reales"}" />
      <small class="texto-suave">Sirve para ajustar las tarifas con el tiempo.</small>
    </div>`;
  if (maquinas.length === 1) document.getElementById("maquina-cierre").value = maquinas[0].id;
}

async function confirmarCierre() {
  const piezas = cierre.placas.flatMap((p) => p.piezas_sueltas.map((s) => ({ id: s.id, guardar: s.guardar })));
  const minutos = parseFloat(document.getElementById("minutos-reales")?.value);
  const maquina_id = Number(document.getElementById("maquina-cierre")?.value) || null;
  if (!maquina_id) return mostrarMensaje(`<p class="problema">Elige la máquina con la que se hizo.</p>`);
  if (!(minutos > 0)) return mostrarMensaje(`<p class="problema">Escribe el tiempo de láser en minutos.</p>`);
  try {
    const r = await pedir(`/acomodos/${ACOMODO_ID}/cierre`, {
      method: "POST",
      body: JSON.stringify({ piezas, minutos_reales: minutos, maquina_id }),
    });
    modoCierre = false;
    cierre = null;
    await cargar();
    mostrarMensaje(`<p class="correcto">✓ Corte cerrado: ${r.retazos_nuevos.length} retazo(s) a pedacería y ${r.mermas} a merma. Ya puedes pasar el ticket a Listo.</p>
      <p><a class="btn-secundario btn-sm" href="./">← Volver al POS</a></p>`);
  } catch (err) {
    mostrarMensaje(`<p class="problema">${escaparHtml(err.message)}</p>`);
  }
}

// ---------------------------------------------------------------- pantalla

function botones() {
  const acciones = document.getElementById("acomodo-acciones");
  const b = (id, clase, texto, fn, deshabilitado = false) =>
    `<button type="button" id="${id}" class="${clase} btn-sm" ${deshabilitado ? "disabled" : ""} data-accion="${fn}">${texto}</button>`;
  let html = "";
  if (modoCierre) {
    html = b("btn-volver-acomodo", "btn-secundario", "Volver", "salirCierre") + b("btn-cerrar", "btn-verde", "Confirmar cierre", "confirmarCierre");
  } else if (acomodo.estado === "propuesto") {
    html =
      b("btn-ajustar", "btn-amarillo", "🪄 Ajustar con Nestbolt", "ajustar") +
      b("btn-validar", "btn-secundario", "Revisar", "validar") +
      b("btn-cancelar", "btn-rojo", "Cancelar acomodo", "cancelar") +
      b("btn-confirmar", "btn-verde", "Confirmar y generar archivos", "confirmar");
  } else if (acomodo.estado === "confirmado") {
    html = b("btn-descargar", "btn-secundario", "⬇ Descargar SVG", "descargar") + b("btn-cancelar", "btn-rojo", "Cancelar acomodo", "cancelar") + b("btn-cierre", "btn-verde", "Cerrar corte", "iniciarCierre");
  } else if (acomodo.estado === "cortado") {
    html = b("btn-descargar", "btn-secundario", "⬇ Descargar SVG", "descargar");
  }
  acciones.innerHTML = html;
}

async function ajustar() {
  const boton = document.getElementById("btn-ajustar");
  boton?.setAttribute("disabled", "");
  mostrarMensaje(`<p class="texto-suave">Nestbolt está acomodando las piezas en la misma placa con el margen y la separación del material…</p>`);
  try {
    acomodo = await pedir(`/acomodos/${ACOMODO_ID}/ajustar`, { method: "POST" });
    cambios.clear();
    problemasPorIndice.clear();
    dibujarTodo();
    await validar();
    mostrarMensaje(`<p class="correcto">✓ Ajustado. Si quieres verlo en TraceDraw, quedó una copia en la bandeja, carpeta «para-tracedraw».</p>
      <p class="texto-suave">Si te gusta, presiona «Confirmar y generar archivos».</p>`);
  } catch (err) {
    boton?.removeAttribute("disabled");
    mostrarMensaje(`<p class="problema">${escaparHtml(err.message)}</p>`);
  }
}

const ACCIONES = {
  ajustar,
  validar,
  cancelar,
  confirmar,
  descargar: descargarArchivosLaser,
  iniciarCierre,
  confirmarCierre,
  salirCierre: () => {
    modoCierre = false;
    dibujarTodo();
  },
};

document.addEventListener("click", (ev) => {
  const accion = ev.target.closest?.("[data-accion]")?.dataset.accion;
  if (accion && ACCIONES[accion]) ACCIONES[accion]();
});

function dibujarTodo() {
  const estados = { propuesto: ["Propuesto", "amarillo"], confirmado: ["Confirmado", "azul"], cortado: ["Cortado", "verde"], cancelado: ["Cancelado", "rojo"] };
  const [texto, color] = estados[acomodo.estado] || [acomodo.estado, ""];
  document.getElementById("acomodo-titulo").textContent = `Acomodo #${acomodo.id} · ${acomodo.folio} · ${acomodo.material}`;
  const badge = document.getElementById("acomodo-estado");
  badge.textContent = modoCierre ? "Cerrando corte" : texto;
  badge.className = `badge ${modoCierre ? "amarillo" : color}`;
  botones();

  const contenedor = document.getElementById("acomodo-lienzos");
  contenedor.innerHTML = "";
  if (modoCierre && cierre) {
    dibujarCierre(contenedor);
    return;
  }
  if (!acomodo.placas.length) {
    contenedor.innerHTML = `<p class="texto-suave">Este acomodo no tiene placas (está ${escaparHtml(acomodo.estado)}).</p>`;
  }
  acomodo.placas.forEach((placa) => dibujarPlaca(placa, contenedor, { alDibujar: dibujarPiezas }));

  const faltan = acomodo.piezas_pedidas - acomodo.piezas_colocadas;
  const m = acomodo.medidas || {};
  document.getElementById("acomodo-resumen").innerHTML = `
    <h3>Resumen</h3>
    <div class="dato"><span>Acomodo hecho en</span><span>TraceDraw</span></div>
    <div class="dato"><span>Piezas colocadas</span><span>${acomodo.piezas_colocadas} de ${acomodo.piezas_pedidas}</span></div>
    <div class="dato"><span>Placas / retazos usados</span><span>${acomodo.placas.length}</span></div>
    ${m.minutos_estimados != null ? `<div class="dato"><span>Tiempo estimado</span><span>${Number(m.minutos_estimados).toFixed(1)} min</span></div>` : ""}
    ${m.total_sugerido != null ? `<div class="dato"><span>Costo sugerido</span><span>${formatearMoneda(m.total_sugerido)}</span></div>` : ""}
    ${faltan > 0 ? `<p class="problema">Faltan ${faltan} pieza(s): no cupieron en el material disponible.</p>` : ""}
    ${(acomodo.advertencias || []).map((a) => `<p class="texto-suave">⚠ ${escaparHtml(a)}</p>`).join("")}`;
}

async function cargar() {
  if (!ACOMODO_ID) {
    document.getElementById("acomodo-lienzos").innerHTML = `<p class="problema">Falta el número de acomodo en la dirección (?id=).</p>`;
    return;
  }
  if (!token) {
    document.getElementById("acomodo-lienzos").innerHTML = `<p class="problema">Inicia sesión en el POS y vuelve a abrir esta pantalla.</p>`;
    return;
  }
  try {
    acomodo = await pedir(`/acomodos/${ACOMODO_ID}`);
    cambios.clear();
    problemasPorIndice.clear();
    dibujarTodo();
    if (acomodo.estado === "propuesto") validar();
    if (params.get("cierre") === "1" && acomodo.estado === "confirmado") iniciarCierre();
  } catch (err) {
    document.getElementById("acomodo-lienzos").innerHTML = `<p class="problema">${escaparHtml(err.message)}</p>`;
  }
}

cargar();
