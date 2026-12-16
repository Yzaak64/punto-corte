// Producción: diseños del ticket (versiones, cotización, acomodo), placas y pedacería por material,
// bandeja de TraceDraw y configuración (colores, valores generales, tarifas, calidades).
// Todo esto necesita al servidor: sin conexión se avisa y no se pierde nada.

let ticketDisenosId = null;
let configProduccion = null;

const ETIQUETAS_OPERACION = {
  corte: "Corte",
  grabado_relleno: "Grabado de relleno",
  marcado: "Marcado",
  grabado_foto: "Grabado de foto",
  medio_corte: "Medio corte",
  guia: "Guía",
  taller: "Taller (cian)",
  cliente: "Cliente (blanco)",
  zona_cortada: "Zona cortada",
};

async function pedirApi(ruta, opciones = {}) {
  if (!estaEnLinea()) throw new Error("Sin conexión con el servidor: esta función necesita estar en línea.");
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

function abrirAcomodo(id, cierre = false) {
  const url = `acomodo.html?id=${encodeURIComponent(id)}${cierre ? "&cierre=1" : ""}`;
  // En la app de escritorio y en el celular se abre en la misma ventana; en el navegador, en otra pestaña.
  if (window.__PUNTO_CORTE_ESCRITORIO__ || esPlataformaTauri() || esPlataformaCapacitor() || esAndroidApp()) {
    location.href = url;
  } else {
    window.open(url, "_blank");
  }
}

async function descargarArchivo(id, nombre) {
  // En la app de escritorio el servidor corre en la misma computadora: lo copia directo a Descargas.
  const escritorio = window.__PUNTO_CORTE_ESCRITORIO__ || esPlataformaTauri();
  if (escritorio) {
    try {
      const r = await pedirApi(`/archivos/${id}/a-descargas`, { method: "POST" });
      alert(`Guardado en:\n${r.ruta}`);
      return;
    } catch (err) {
      alert("No se pudo descargar: " + err.message);
      return;
    }
  }
  try {
    const res = await apiFetch(`/archivos/${id}/descargar`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    await guardarBlob(await res.blob(), nombre || `archivo-${id}`);
  } catch (err) {
    alert("No se pudo descargar: " + err.message);
  }
}

async function eliminarArchivo(id, nombre) {
  if (!confirm(`¿Eliminar «${nombre}» del ticket?\nEl archivo pasa a la carpeta archivos/_papelera por si lo necesitas.`)) return;
  try {
    await pedirApi(`/archivos/${id}`, { method: "DELETE" });
  } catch (err) {
    alert("No se pudo eliminar: " + err.message);
  }
  await refrescarModalDisenos();
}

// ---------------------------------------------------------------- diseños del ticket

function resumenAnalisis(a) {
  if (!a) return "";
  const ops = (a.operaciones || [])
    .filter((o) => o.medida === "longitud" || o.medida === "area")
    .map((o) => `${ETIQUETAS_OPERACION[o.operacion] || o.operacion}: ${o.medida === "longitud" ? `${(o.longitud_mm / 10).toFixed(1)} cm` : `${(o.area_mm2 / 100).toFixed(1)} cm²`}`)
    .join(" · ");
  const taller = a.hay_marcas_taller ? ` · ${a.regiones.filter((r) => r.destino === "taller").length} región(es) cian` : "";
  return `${a.piezas} pieza(s)${ops ? ` · ${ops}` : ""}${taller}`;
}

async function abrirModalDisenos(ticketId) {
  ticketDisenosId = ticketId;
  const tk = (ticketsCache || []).find((t) => String(t.id) === String(ticketId));
  document.getElementById("titulo-modal-disenos").textContent = `Diseños · ${tk?.folio || ""} · ${tk?.cliente || ""}`;
  document.getElementById("cot-resultado").classList.add("oculto");
  abrirModal("modal-disenos");
  await refrescarModalDisenos();
}

let svgsTicketDisenos = [];

async function refrescarModalDisenos() {
  const cont = document.getElementById("cot-materiales");
  cont.innerHTML = `<p class="texto-suave">Cargando…</p>`;
  try {
    const tk = await pedirApi(`/tickets/${ticketDisenosId}`);
    const idx = ticketsCache.findIndex((t) => String(t.id) === String(tk.id));
    if (idx >= 0) ticketsCache[idx] = normalizarTicket(tk);
    svgsTicketDisenos = (tk.archivos || []).filter((a) => a.extension === "svg" && a.etapa !== "referencia").sort((a, b) => b.id - a.id);
    pintarCostoPorMaterial(tk);
  } catch (err) {
    cont.innerHTML = `<p class="texto-error">${escaparHtml(err.message)}</p>`;
  }
}

// ---------------------------------------------------------------- costo por material

// Los materiales del ticket (uno por material, sin los de costo manual).
function materialesDelTicket(tk) {
  const vistos = new Map();
  (tk.materiales || []).forEach((f) => {
    if ((f.material_uso || "Nuevo") === "Extra" || !f.material_id) return;
    const id = String(f.material_id);
    if (vistos.has(id)) return;
    const mat = (materialesCache || []).find((m) => String(m.id) === id);
    vistos.set(id, { id, nombre: mat?.nombre || f.nombre_personalizado || "Material" });
  });
  return [...vistos.values()];
}

// El SVG que tiene ahora un material (el más reciente ligado a él).
function svgDeMaterial(materialId) {
  return svgsTicketDisenos.find((a) => String(a.material_id) === String(materialId)) || null;
}

function pintarCostoPorMaterial(tk) {
  const cont = document.getElementById("cot-materiales");
  document.getElementById("cot-resultado").classList.add("oculto");
  const mats = materialesDelTicket(tk);
  if (!mats.length) {
    cont.innerHTML = `<p class="texto-suave">El ticket no tiene materiales todavía. Agrégalos en el ticket (✏️) y aquí aparecerá uno por material.</p>`;
    return;
  }
  const sueltos = svgsTicketDisenos.filter((a) => !a.material_id);
  cont.innerHTML = mats
    .map((m) => {
      const id = escaparHtml(m.id);
      const propio = svgDeMaterial(m.id);
      const nombre = propio ? escaparHtml(propio.nombre).replace(/'/g, "&#39;") : "";
      const archivo = propio
        ? `<span class="archivo-material">📄 ${escaparHtml(propio.nombre)}</span>`
        : `<span class="texto-suave">Sin SVG: se cobra con la medida que tiene el ticket.</span>`;
      const deTraceDraw = sueltos.length
        ? `<select class="cot-svg-suelto" onchange="asignarSvgMaterial('${id}', this.value)" title="Diseños que llegaron sin material (por ejemplo, de TraceDraw)">
             <option value="">Usar uno que llegó de TraceDraw…</option>
             ${sueltos.map((a) => `<option value="${a.id}">${escaparHtml(a.nombre)}</option>`).join("")}
           </select>`
        : "";
      return `<div class="tarjeta-costo-material" data-material="${id}" data-archivo="${propio ? propio.id : ""}">
        <div class="tarjeta-costo-cabecera"><strong>${escaparHtml(m.nombre)}</strong><span class="costo-material-total"></span></div>
        <div class="fila-archivo-material">
          ${archivo}
          <label class="texto-suave">Copias <input type="number" class="cot-copias" min="1" step="1" value="1" style="width:70px;" /></label>
        </div>
        <div class="acciones-material">
          <label class="btn-secundario btn-sm" style="cursor:pointer;" title="${propio ? "Reemplaza el SVG actual" : "Sube el SVG de este material"}">⬆ ${propio ? "Reemplazar SVG" : "Subir SVG"}<input type="file" accept=".svg" hidden onchange="subirSvgMaterial('${id}', this.files)" /></label>
          ${propio ? `<button type="button" class="btn-secundario btn-sm" onclick="descargarArchivo(${propio.id}, '${nombre}')">⬇ Descargar</button>
          <button type="button" class="btn-rojo btn-sm" onclick="eliminarArchivo(${propio.id}, '${nombre}')">🗑 Eliminar</button>
          <button type="button" class="btn-secundario btn-sm" onclick="calcularCostoMaterial('${id}')">💲 Calcular</button>` : ""}
          ${deTraceDraw}
        </div>
        <div class="cot-detalle texto-suave"></div>
      </div>`;
    })
    .join("");
}

async function asignarSvgMaterial(materialId, archivoId) {
  if (!archivoId) return;
  const anterior = svgDeMaterial(materialId);
  try {
    await pedirApi(`/archivos/${archivoId}`, { method: "PATCH", body: JSON.stringify({ material_id: Number(materialId) }) });
    // El anterior se reemplaza.
    if (anterior && String(anterior.id) !== String(archivoId)) await pedirApi(`/archivos/${anterior.id}`, { method: "DELETE" });
  } catch (err) {
    alert("No se pudo asignar: " + err.message);
  }
  await refrescarModalDisenos();
  await calcularCostoMaterial(materialId);
}

async function subirSvgMaterial(materialId, archivos) {
  if (!archivos?.length || !ticketDisenosId) return;
  const anterior = svgDeMaterial(materialId);
  const fd = new FormData();
  fd.append("etapa", "tentativo");
  fd.append("material_id", materialId);
  fd.append("archivos", archivos[0], archivos[0].name);
  try {
    await pedirApi(`/tickets/${ticketDisenosId}/archivos`, { method: "POST", body: fd });
    // Subir cuando ya había uno es reemplazarlo: el anterior se va a la papelera.
    if (anterior) await pedirApi(`/archivos/${anterior.id}`, { method: "DELETE" });
  } catch (err) {
    alert("No se pudo subir: " + err.message);
    return;
  }
  await refrescarModalDisenos();
  await calcularCostoMaterial(materialId);
}

function tarjetaMaterial(materialId) {
  return document.querySelector(`#cot-materiales .tarjeta-costo-material[data-material="${CSS.escape(String(materialId))}"]`);
}

// Calcula un material; devuelve el precio sugerido (o null si no tiene SVG).
async function calcularCostoMaterial(materialId) {
  const t = tarjetaMaterial(materialId);
  if (!t) return null;
  const detalle = t.querySelector(".cot-detalle");
  const total = t.querySelector(".costo-material-total");
  const archivo_id = t.dataset.archivo;
  if (!archivo_id) {
    total.textContent = "";
    return null;
  }
  detalle.textContent = "Calculando…";
  try {
    const r = await pedirApi("/cotizar", {
      method: "POST",
      body: JSON.stringify({
        archivo_id: Number(archivo_id),
        material_id: Number(materialId),
        calidad: "normal",
        copias: Number(t.querySelector(".cot-copias").value) || 1,
      }),
    });
    const e = r.estimado;
    const lineas = (e.operaciones || [])
      .map((o) => `<div class="dato"><span>${ETIQUETAS_OPERACION[o.operacion] || o.operacion}: ${o.cantidad} ${o.unidad}${o.multiplicador !== 1 ? ` ×${o.multiplicador}` : ""}</span><span>${formatearMoneda(o.importe)}</span></div>`)
      .join("");
    detalle.innerHTML = `
      <div>${resumenAnalisis(r.analisis)}</div>
      <div class="dato"><span>Material: ${e.area_material_cm2} cm²</span><span>${formatearMoneda(e.costo_material)}</span></div>
      ${lineas}
      ${e.costo_tiempo ? `<div class="dato"><span>Tiempo de máquina (${e.minutos_estimados} min)</span><span>${formatearMoneda(e.costo_tiempo)}</span></div>` : ""}
      ${e.cargo_minimo && e.subtotal < e.cargo_minimo ? `<div class="dato"><span>Cargo mínimo</span><span>${formatearMoneda(e.cargo_minimo)}</span></div>` : ""}
      ${(e.operaciones_sin_tarifa || []).length ? `<p class="texto-error">Sin tarifa: ${e.operaciones_sin_tarifa.map((o) => ETIQUETAS_OPERACION[o] || o).join(", ")}. Agrégala en Configuración.</p>` : ""}
      ${(e.advertencias || []).map((a) => `<p class="texto-suave">⚠ ${escaparHtml(a)}</p>`).join("")}`;
    total.innerHTML = `<strong>${formatearMoneda(e.total_sugerido)}</strong>`;
    return Number(e.total_sugerido) || 0;
  } catch (err) {
    detalle.innerHTML = `<span class="texto-error">${escaparHtml(err.message)}</span>`;
    total.textContent = "";
    return null;
  }
}

async function calcularEstimado() {
  const tarjetas = [...document.querySelectorAll("#cot-materiales .tarjeta-costo-material")];
  const caja = document.getElementById("cot-resultado");
  let suma = 0;
  let conSvg = 0;
  for (const t of tarjetas) {
    const v = await calcularCostoMaterial(t.dataset.material);
    if (v !== null) {
      suma += v;
      conSvg += 1;
    }
  }
  caja.classList.remove("oculto");
  caja.innerHTML = conSvg
    ? `<div class="dato"><span><strong>Suma de ${conSvg} material(es) con SVG</strong></span><span><strong>${formatearMoneda(suma)}</strong></span></div>
       <button type="button" class="btn-verde btn-sm" onclick="usarEstimadoComoTotal(${Math.round(suma * 100) / 100})">Usar como total del ticket</button>`
    : `<span class="texto-suave">Ningún material tiene SVG todavía.</span>`;
}

async function usarEstimadoComoTotal(total) {
  const tk = ticketsCache.find((t) => String(t.id) === String(ticketDisenosId));
  if (!tk || !confirm(`¿Poner ${formatearMoneda(total)} como total del ticket ${tk.folio}?`)) return;
  try {
    const actualizado = await pedirApi(`/tickets/${tk.id}`, { method: "PATCH", body: JSON.stringify({ total }) });
    const idx = ticketsCache.findIndex((t) => String(t.id) === String(tk.id));
    ticketsCache[idx] = normalizarTicket(actualizado);
    guardarCacheLocal("tickets", ticketsCache);
    renderizarTickets();
  } catch (err) {
    alert(err.message);
  }
}

// ---------------------------------------------------------------- placas y pedacería

let materialPlacasId = null;

function miniaturaPlaca(p) {
  const ruta = (anillos) => (anillos || []).map((a) => a.map((q, i) => `${i ? "L" : "M"}${q[0]} ${q[1]}`).join(" ") + " Z").join(" ");
  const m = 4;
  return `<svg viewBox="${-m} ${-m} ${Number(p.ancho_mm) + 2 * m} ${Number(p.alto_mm) + 2 * m}" class="miniatura-placa" role="img" aria-label="${p.tipo} ${p.id}">
    <path d="${ruta(p.contorno)}" fill="#e7d3a8" stroke="#8a6d3b" stroke-width="1" fill-rule="evenodd" vector-effect="non-scaling-stroke"/>
    ${p.zonas_cortadas?.length ? `<path d="${ruta(p.zonas_cortadas)}" fill="#ffe14d" fill-opacity="0.8" fill-rule="evenodd"/>` : ""}
    ${p.zonas_grabadas?.length ? `<path d="${ruta(p.zonas_grabadas)}" fill="#3b82f6" fill-opacity="0.5" fill-rule="evenodd"/>` : ""}
  </svg>`;
}

async function abrirModalPlacas(materialId) {
  materialPlacasId = materialId;
  const mat = (materialesCache || []).find((m) => String(m.id) === String(materialId));
  document.getElementById("titulo-modal-placas").textContent = `Placas y pedacería · ${mat?.nombre || ""}`;
  abrirModal("modal-placas");
  await refrescarPlacas();
}

async function refrescarPlacas() {
  const lista = document.getElementById("placas-lista");
  lista.innerHTML = `<p class="texto-suave">Cargando…</p>`;
  try {
    const filtro = document.getElementById("placas-filtro")?.value || "activas";
    const todas = await pedirApi(`/placas?material_id=${materialPlacasId}&todas=true`);
    const placas = todas.filter((p) =>
      filtro === "todas" ? true : filtro === "activas" ? ["disponible", "reservada"].includes(p.estado) : p.estado === filtro
    );
    document.getElementById("placas-historial")?.classList.add("oculto");
    const mat = (await pedirApi("/materiales")).find((m) => String(m.id) === String(materialPlacasId));
    document.getElementById("placas-resumen").innerHTML = mat
      ? `${mat.placas_disponibles} placa(s) entera(s) · ${mat.retazos_disponibles} retazo(s) · físico ${mat.area_fisica_cm2} cm² · apartado ${mat.area_reservada_cm2} cm² · <strong>disponible ${mat.area_disponible_cm2} cm²</strong>`
      : "";
    lista.innerHTML = placas.length
      ? placas
          .map(
            (p) => `<div class="tarjeta-placa">
              ${miniaturaPlaca(p)}
              <div><strong>${p.tipo === "retazo" ? "Pedacería" : "Placa"} ${escaparHtml(p.etiqueta || "#" + p.id)}</strong> · ${Math.round(p.ancho_mm)}×${Math.round(p.alto_mm)} mm</div>
              <div class="texto-suave">útil ${Math.round(Number(p.area_util_mm2) / 100)} cm² · ${p.estado}${p.ticket_reserva ? ` para ${escaparHtml(p.ticket_reserva)}` : ""}</div>
              <div style="display:flex; gap:6px; flex-wrap:wrap; margin-top:6px;">
                <button type="button" class="btn-secundario btn-sm" onclick="verHistorialPlaca(${p.id})">🕘 Historial</button>
                ${p.estado === "disponible" ? `<button type="button" class="btn-secundario btn-sm" onclick="cambiarEstadoPlaca(${p.id}, 'merma')">Pasar a merma</button>` : ""}
                ${["disponible", "reservada", "merma", "agotada"].includes(p.estado) ? `<button type="button" class="btn-rojo btn-sm" onclick="eliminarPlaca(${p.id})">🗑 Dar de baja</button>` : ""}
                ${["merma", "baja"].includes(p.estado) ? `<button type="button" class="btn-secundario btn-sm" onclick="restaurarPlaca(${p.id})">↺ Restaurar</button>` : ""}
              </div>
            </div>`
          )
          .join("")
      : `<p class="texto-suave">No hay placas registradas. Al marcar una compra como comprada o al poner stock al material se crean solas.</p>`;
  } catch (err) {
    lista.innerHTML = `<p class="texto-error">${escaparHtml(err.message)}</p>`;
  }
}

async function eliminarPlaca(id, recargarHistorial = false) {
  const aviso =
    `⚠ ¿Dar de baja la placa/retazo #${id}?\n\n` +
    `Úsalo si está rota, se usó para otra cosa fuera del sistema o ya no existe.\n` +
    `• El costo del material que le quedaba se registra como pérdida (en negativo en el Balance).\n` +
    `• Si estaba apartada para un trabajo sin cortar, ese acomodo se cancela.\n` +
    `• No se borra: queda en el historial y la puedes RESTAURAR si fue un error (la pérdida se quita del Balance).`;
  if (!confirm(aviso)) return;
  let motivo = null;
  try {
    motivo = prompt("Motivo (por ejemplo: rota, usada para retazos, no existe):", "");
  } catch (_) {}
  try {
    const r = await pedirApi(`/placas/${id}/eliminar`, { method: "POST", body: JSON.stringify({ motivo: motivo || "" }) });
    alert(`Dada de baja. Pérdida registrada: ${formatearMoneda(r.costo)} (${r.area_cm2} cm²).${r.acomodos_cancelados?.length ? `\nAcomodos cancelados: ${r.acomodos_cancelados.map((a) => "#" + a).join(", ")}` : ""}`);
  } catch (err) {
    alert(err.message);
  }
  await refrescarPlacas();
  if (recargarHistorial) await verHistorialPlaca(id);
  if (typeof cargarMateriales === "function") cargarMateriales();
}

async function restaurarPlaca(id, recargarHistorial = false) {
  if (!confirm(`¿Restaurar la placa/retazo #${id}?\nVuelve a estar disponible para acomodos y su pérdida deja de contar en el Balance.`)) return;
  try {
    await pedirApi(`/placas/${id}/restaurar`, { method: "POST" });
  } catch (err) {
    alert(err.message);
  }
  await refrescarPlacas();
  if (recargarHistorial) await verHistorialPlaca(id);
  if (typeof cargarMateriales === "function") cargarMateriales();
}

// Miniatura de una placa con una huella resaltada (lo que ocupó un trabajo).
function miniaturaConHuella(p, huella) {
  const ruta = (anillos) => (anillos || []).map((a) => a.map((q, i) => `${i ? "L" : "M"}${q[0]} ${q[1]}`).join(" ") + " Z").join(" ");
  const m = 4;
  return `<svg viewBox="${-m} ${-m} ${Number(p.ancho_mm) + 2 * m} ${Number(p.alto_mm) + 2 * m}" class="miniatura-placa" role="img">
    <path d="${ruta(p.contorno)}" fill="#e7d3a8" stroke="#8a6d3b" stroke-width="1" fill-rule="evenodd" vector-effect="non-scaling-stroke"/>
    ${p.zonas_cortadas?.length ? `<path d="${ruta(p.zonas_cortadas)}" fill="#ffe14d" fill-opacity="0.8" fill-rule="evenodd"/>` : ""}
    ${huella?.length ? `<path d="${ruta(huella)}" fill="#ef4444" fill-opacity="0.75" stroke="#b91c1c" stroke-width="1" vector-effect="non-scaling-stroke" fill-rule="evenodd"/>` : ""}
  </svg>`;
}

async function verHistorialPlaca(id) {
  const cont = document.getElementById("placas-historial");
  cont.classList.remove("oculto");
  cont.innerHTML = `<p class="texto-suave">Cargando historial…</p>`;
  cont.scrollIntoView({ behavior: "smooth", block: "start" });
  try {
    const h = await pedirApi(`/placas/${id}/historial`);
    const p = h.placa;
    const nombres = { confirmado: "Apartado (sin cortar)", cortado: "Cortado", cancelado: "Cancelado", revertido: "Revertido" };
    const colores = { confirmado: "azul", cortado: "verde", cancelado: "gris", revertido: "amarillo" };
    const fecha = (t) => (t ? new Date(t).toLocaleString("es-MX", { dateStyle: "medium", timeStyle: "short" }) : "");
    cont.innerHTML = `<div class="sugerencia-box">
      <div style="display:flex; justify-content:space-between; align-items:center;">
        <strong>Historial de ${p.tipo === "retazo" ? "retazo" : "placa"} #${p.placa_id ?? p.id}</strong>
        <button type="button" class="btn-secundario btn-sm" onclick="document.getElementById('placas-historial').classList.add('oculto')">✖</button>
      </div>
      <div style="display:flex; gap:6px; flex-wrap:wrap; margin:6px 0;">
        <span class="badge ${h.estado === "baja" ? "rojo" : h.estado === "disponible" ? "verde" : "gris"}">${escaparHtml(h.estado)}</span>
        ${h.estado !== "baja" ? `<button type="button" class="btn-rojo btn-sm" onclick="eliminarPlaca(${p.placa_id ?? p.id}, true)">🗑 Dar de baja (rota, usada, no existe)</button>` : ""}
        ${["baja", "merma"].includes(h.estado) ? `<button type="button" class="btn-verde btn-sm" onclick="restaurarPlaca(${p.placa_id ?? p.id}, true)">↺ Restaurar</button>` : ""}
      </div>
      ${(h.bajas || []).map((b) => `<div class="texto-suave">🗑 Baja ${fecha(b.fecha)}${b.motivo ? ` · «${escaparHtml(b.motivo)}»` : ""} · ${b.area_cm2} cm² · <strong style="color:${b.restaurado ? "inherit" : "#f87171"}">−${formatearMoneda(b.costo)}</strong>${b.usuario ? ` · ${escaparHtml(b.usuario)}` : ""}${b.restaurado ? ` · restaurada ${fecha(b.restaurado)} (ya no cuenta)` : ""}</div>`).join("")}
      <p class="texto-suave" style="margin:4px 0 10px;">En rojo, lo que ocupó cada trabajo; en amarillo, lo ya cortado hoy.</p>
      ${h.eventos.length ? h.eventos.map((e) => `<div class="evento-placa">
          ${miniaturaConHuella(p, e.huella)}
          <div>
            <div><span class="badge ${colores[e.estado] || "gris"}">${nombres[e.estado] || e.estado}</span> <strong>${escaparHtml(e.folio)}</strong> · acomodo #${e.acomodo_id}</div>
            <div class="texto-suave">${fecha(e.creado)}${e.estado === "cortado" ? ` · cortado ${fecha(e.actualizado)}` : ""}${e.revertido ? ` · revertido ${fecha(e.revertido)}` : ""}</div>
            <div class="texto-suave">${e.area_huella_cm2} cm²${e.maquina ? ` · ${escaparHtml(e.maquina)}` : ""}${e.minutos != null ? ` · ${e.minutos} min` : ""}</div>
            ${e.retazos_hijos.length ? `<div class="texto-suave">Retazos que salieron: ${e.retazos_hijos.map((r) => `#${r.id} (${r.estado}, ${r.area_cm2} cm²)`).join(", ")}</div>` : ""}
            <div style="margin-top:6px; display:flex; gap:6px; flex-wrap:wrap;">
              ${e.estado === "cortado" ? `<button type="button" class="btn-amarillo btn-sm" onclick="revertirCorte(${e.acomodo_id}, ${p.placa_id ?? p.id})">↶ Revertir este corte</button>` : ""}
              ${e.estado === "confirmado" ? `<button type="button" class="btn-secundario btn-sm" onclick="abrirAcomodo(${e.acomodo_id})">Ver / cancelar</button>` : ""}
            </div>
          </div>
        </div>`).join("") : `<p class="texto-suave">Esta placa no se ha usado en ningún trabajo.</p>`}
    </div>`;
  } catch (err) {
    cont.innerHTML = `<p class="texto-error">${escaparHtml(err.message)}</p>`;
  }
}

async function revertirCorte(acomodoId, placaId) {
  if (!confirm(`¿Revertir el corte del acomodo #${acomodoId}?\n\nLo que se cortó vuelve a ser material de la placa (como estaba antes), los retazos que salieron de ese corte se dan de baja y el acomodo queda «revertido». Úsalo si ese corte no se hizo en esta placa.`)) return;
  try {
    const r = await pedirApi(`/acomodos/${acomodoId}/revertir`, { method: "POST" });
    alert(`Listo: corte revertido.${r.retazos_dados_de_baja?.length ? `\nRetazos dados de baja: ${r.retazos_dados_de_baja.map((x) => "#" + x).join(", ")}` : ""}`);
  } catch (err) {
    alert(err.message);
  }
  await refrescarPlacas();
  await verHistorialPlaca(placaId);
  if (typeof cargarMateriales === "function") cargarMateriales();
}

async function cambiarEstadoPlaca(id, estado) {
  if (!confirm(estado === "merma" ? "¿Pasar a merma? Ya no se usará en acomodos." : estado === "disponible" ? "¿Volver a ponerla disponible para acomodos?" : "¿Cambiar estado?")) return;
  try {
    await pedirApi(`/placas/${id}/estado`, { method: "POST", body: JSON.stringify({ estado }) });
    await refrescarPlacas();
    if (typeof cargarMateriales === "function") cargarMateriales();
  } catch (err) {
    alert(err.message);
  }
}

async function agregarPlacaManual(e) {
  e.preventDefault();
  try {
    await pedirApi("/placas", {
      method: "POST",
      body: JSON.stringify({
        material_id: materialPlacasId,
        tipo: document.getElementById("placa-tipo").value,
        ancho_cm: Number(document.getElementById("placa-ancho").value),
        alto_cm: Number(document.getElementById("placa-alto").value),
      }),
    });
    e.target.reset();
    await refrescarPlacas();
    if (typeof cargarMateriales === "function") cargarMateriales();
  } catch (err) {
    alert(err.message);
  }
}

// ---------------------------------------------------------------- bandeja de TraceDraw

let bandejaActual = [];

async function cargarBandeja() {
  const lista = document.getElementById("lista-bandeja");
  try {
    bandejaActual = await pedirApi("/bandeja");
  } catch (_) {
    bandejaActual = [];
  }
  const contador = document.getElementById("badge-bandeja");
  if (contador) {
    contador.textContent = String(bandejaActual.length);
    contador.classList.toggle("oculto", bandejaActual.length === 0);
  }
  if (!lista) return;
  if (!bandejaActual.length) {
    lista.innerHTML = "<li>Sin archivos nuevos.</li>";
    return;
  }
  const opcionesTickets = (ticketsCache || [])
    .filter((t) => !String(t.id).startsWith("local"))
    .map((t) => `<option value="${t.id}">${escaparHtml(t.folio)} · ${escaparHtml(t.cliente)}</option>`)
    .join("");
  const opcionesMateriales = (materialesCache || [])
    .filter((m) => !m.es_pedaceria && !String(m.id).startsWith("local"))
    .map((m) => `<option value="${m.id}">${escaparHtml(m.nombre)}</option>`)
    .join("");
  lista.innerHTML = bandejaActual
    .map((b, i) => {
      const accion = b.accion === "acomodar" ? "Acomodo hecho en TraceDraw" : "Guardar tentativo";
      return `<li class="item-bandeja">
        <div><strong>${escaparHtml(accion)}</strong> · ${escaparHtml(b.archivo)}</div>
        <small class="texto-suave">${escaparHtml(b.modificado || "")}</small>
        <div class="fila-form">
          <div><label>Ticket</label><select id="bdj-ticket-${i}"><option value="">Elegir…</option>${opcionesTickets}</select></div>
          <div><label>Material</label><select id="bdj-material-${i}"><option value="">${b.accion === "acomodar" ? "Elegir…" : "(opcional)"}</option>${opcionesMateriales}</select></div>
        </div>
        <div style="display:flex; gap:6px;">
          <button type="button" class="btn-verde btn-sm" onclick="procesarBandeja(${i})">${b.accion === "acomodar" ? "🧩 Recibir acomodo" : "💾 Guardar"}</button>
          <button type="button" class="btn-secundario btn-sm" onclick="descartarBandeja(${i})">Descartar</button>
        </div>
      </li>`;
    })
    .join("");
  bandejaActual.forEach((b, i) => {
    if (b.ticket_id) document.getElementById(`bdj-ticket-${i}`).value = b.ticket_id;
    if (b.material_id) document.getElementById(`bdj-material-${i}`).value = b.material_id;
  });
}

async function procesarBandeja(i) {
  const b = bandejaActual[i];
  const ticket_id = Number(document.getElementById(`bdj-ticket-${i}`).value) || null;
  const material_id = Number(document.getElementById(`bdj-material-${i}`).value) || null;
  if (!ticket_id) return alert("Elige el ticket.");
  if (b.accion === "acomodar" && !material_id) return alert("Elige el material.");
  try {
    const r = await pedirApi("/bandeja/procesar", {
      method: "POST",
      body: JSON.stringify({ archivo: b.archivo, ticket_id, material_id }),
    });
    if (r.acomodo_id && r.valida) {
      mostrarAvisoSistema("Acomodo recibido", "Cumple margen y separación: el SVG se guardó en producción y la placa quedó apartada para el ticket.");
    } else if (r.acomodo_id) {
      if (confirm("El acomodo no cumple el margen interior o la separación del material. ¿Abrirlo para revisarlo o ajustarlo con Nestbolt?")) abrirAcomodo(r.acomodo_id);
    }
    if (!r.acomodo_id) alert(`Guardado como versión v${r.archivo.version} del ticket.${r.archivo.analisis ? "\n" + resumenAnalisis(r.archivo.analisis) : ""}`);
    await cargarBandeja();
  } catch (err) {
    alert(err.message);
  }
}

async function descartarBandeja(i) {
  if (!confirm("¿Descartar este archivo? Se mueve a la carpeta «descartados» de la bandeja.")) return;
  try {
    await pedirApi("/bandeja", { method: "DELETE", body: JSON.stringify({ archivo: bandejaActual[i].archivo }) });
    await cargarBandeja();
  } catch (err) {
    alert(err.message);
  }
}

// ---------------------------------------------------------------- configuración

const DESCRIPCION_GENERALES = {
  margen_borde_mm: ["Margen de borde (mm)", "number"],
  separacion_mm: ["Separación entre piezas (mm)", "number"],
  rotaciones: ["Rotación de piezas (libre, 90, 180, 0,180)", "text"],
  segundos_acomodo: ["Tiempo de acomodo (s)", "number"],
  cargo_minimo: ["Cargo mínimo por trabajo ($)", "number"],
  costo_minuto_laser: ["Costo por minuto de láser ($)", "number"],
  cobrar_tiempo_laser: ["Sumar tiempo de láser al estimado (true/false)", "text"],
  pedaceria_dias_sin_uso: ["Revisar pedacería que lleve estos días sin usarse (0 = no avisar)", "number"],
};

async function pintarCelular() {
  const caja = document.getElementById("cfg-celular");
  if (!caja) return;
  try {
    const c = await pedirApi("/celular");
    const e = escaparHtml;
    const instalar = c.windows ? "<b>Instalar.cmd</b>" : "<code>./instalar.sh</code>";
    const apk = c.apk ? `<a href="punto-corte.apk" download>punto-corte.apk</a>` : "la app (no está en esta instalación)";
    let html = "";
    if (c.direccion) {
      html += `
        <p>El teléfono y otras computadoras se conectan por <b>Tailscale</b> a esta computadora.</p>
        <ol>
          <li>En el teléfono instala <b>Tailscale</b> (Play Store) y entra con la <b>misma cuenta</b> que usaste en esta computadora. Deja el interruptor en <b>Activo</b>.</li>
          <li>En el navegador del teléfono abre <code>${e(c.direccion)}/app/punto-corte.apk</code> e instala ${apk}.</li>
          <li>Abre <b>Punto de corte</b> y escribe la dirección: <code style="font-size:1.1em">${e(c.direccion)}</code></li>
        </ol>
        <p>Desde otra computadora con Tailscale: <code>${e(c.direccion)}/app/</code> en el navegador.</p>
        <p>Para que funcione, esta computadora debe estar prendida con el POS encendido.</p>`;
    } else if (c.tailscale_instalado) {
      html += `<p>Tailscale está instalado pero <b>apagado</b> o sin cuenta. ${c.windows ? "Ábrelo (junto al reloj) e inicia sesión" : "En una terminal: <code>sudo tailscale up</code> (abre el enlace que te da e inicia sesión)"}. En unos segundos aparece aquí la dirección para el teléfono.</p>`;
    } else {
      html += `<p>Para usar el POS desde el teléfono hace falta <b>Tailscale</b>. Corre ${instalar} en la carpeta del POS (lo instala y te guía).</p>`;
    }
    const k = c.compartida;
    if (k) {
      html += `
        <h4 style="margin:14px 0 6px">Carpeta compartida (solo por Tailscale)</h4>
        <p>La bandeja de TraceDraw y los diseños e imágenes de los tickets. Se abre y se modifica desde otras computadoras o el teléfono.</p>
        <ul>
          <li>Windows (Explorador de archivos): <code>${e(k.windows)}</code></li>
          <li>Linux / Mac / teléfono (app con SMB, p. ej. CX File Explorer): <code>${e(k.smb)}</code></li>
          <li>Usuario: <code>${e(k.usuario || "")}</code>${k.clave ? ` · Clave: <code>${e(k.clave)}</code>` : ""}</li>
          <li>TraceDraw en otra PC con Windows: en el panel, <b>Carpeta bandeja</b> = <code>${e(k.bandeja_windows)}</code></li>
        </ul>`;
    } else if (c.direccion) {
      html += `<p class="texto-suave">La carpeta del POS no está compartida. Para abrirla desde otras computadoras o el teléfono: ${c.windows ? "vuelve a correr <b>Instalar.cmd</b> y contesta Sí a compartir" : "<code>fish compartir.fish</code>"}.</p>`;
    }
    html += `
      <h4 style="margin:14px 0 6px">Usar el POS de otra computadora</h4>
      <p>Cada computadora o teléfono elige qué servidor usa (todos ven los mismos datos del servidor elegido):</p>
      <ul>
        <li>App de escritorio en Linux: menú <b>Servidor › Elegir servidor…</b></li>
        <li>Windows: <b>Punto de corte - Elegir servidor</b> en el menú Inicio (o <b>Elegir servidor.cmd</b>).</li>
        <li>Teléfono: botón Atrás en la pantalla principal › <b>Cambiar servidor</b>.</li>
        <li>Para pasar los datos a una computadora nueva: en ella, <b>Traer datos.cmd</b> (Windows) o <code>fish traer-datos.fish IP-vieja</code> (Linux).</li>
      </ul>`;
    caja.innerHTML = html;
  } catch (err) {
    caja.textContent = "No se pudo revisar: " + err.message;
  }
}

async function cargarConfiguracion() {
  cargarMaquinas();
  pintarCelular();
  if (typeof pintarLogoConfiguracion === "function") pintarLogoConfiguracion();
  try {
    configProduccion = await pedirApi("/config");
  } catch (err) {
    document.getElementById("cfg-colores").innerHTML = `<tr><td colspan="7" class="texto-error">${escaparHtml(err.message)}</td></tr>`;
    return;
  }
  const c = configProduccion;
  const td = c.colores_tracedraw || [];
  const cajaTd = document.getElementById("cfg-colores-tracedraw");
  if (cajaTd) {
    cajaTd.innerHTML = td.length
      ? ""
      : `Todavía no llega nada del panel de TraceDraw. Asigna tus colores en el panel (Asignar colores) y manda un diseño: aquí aparecen.`;
    cajaTd.classList.toggle("oculto", td.length > 0);
  }
  const chips = (op) =>
    td
      .filter((x) => x.operacion === op)
      .map((x) => `<span class="chip-color"><i style="background:${escaparHtml(x.hex)}"></i>${escaparHtml(x.hex)}</span>`)
      .join(" ") || `<span class="texto-suave">—</span>`;
  document.getElementById("cfg-colores").innerHTML = c.colores
    .map(
      (col) => `<tr data-operacion="${escaparHtml(col.operacion)}">
        <td><input type="hidden" value="${escaparHtml(col.hex)}" class="cfg-hex" /><div class="chips-colores" style="margin:0">${chips(col.operacion)}</div></td>
        <td><code>${escaparHtml(col.operacion)}</code></td>
        <td><input type="text" value="${escaparHtml(col.etiqueta)}" class="cfg-etiqueta" /></td>
        <td><select class="cfg-medida">${["longitud", "area", "marca_taller", "marca_cliente", "zona_cortada", "ignorar"]
          .map((m) => `<option value="${m}" ${m === col.medida ? "selected" : ""}>${m.replace("_", " ")}</option>`)
          .join("")}</select></td>
        <td><input type="checkbox" class="cfg-separa" ${col.separa_material ? "checked" : ""} /></td>
        <td><input type="checkbox" class="cfg-quitar" ${col.quitar_al_exportar ? "checked" : ""} /></td>
        <td><input type="checkbox" class="cfg-activo" ${col.activo ? "checked" : ""} /></td>
      </tr>`
    )
    .join("");
  document.getElementById("cfg-generales").innerHTML = c.generales
    .filter((g) => DESCRIPCION_GENERALES[g.clave])
    .map((g) => {
      const [etiqueta, tipo] = DESCRIPCION_GENERALES[g.clave];
      return `<div><label for="cfg-g-${g.clave}">${etiqueta}</label><input id="cfg-g-${g.clave}" data-clave="${g.clave}" type="${tipo}" step="any" value="${escaparHtml(g.valor)}" class="cfg-general" /></div>`;
    })
    .join("");
  renderizarTarifas(c.tarifas);
  document.getElementById("cfg-calidades").innerHTML = c.calidades
    .map(
      (q) => `<tr data-clave="${escaparHtml(q.clave)}"><td><code>${escaparHtml(q.clave)}</code></td>
        <td><input type="text" class="cfg-q-etiqueta" value="${escaparHtml(q.etiqueta)}" /></td>
        <td><input type="number" step="0.1" min="0.1" class="cfg-q-mult" value="${q.multiplicador}" /></td></tr>`
    )
    .join("");
  cargarSugerenciasTarifas();
}

function opcionesMaterialTarifa(seleccionado) {
  return (
    `<option value="">General</option>` +
    (materialesCache || [])
      .filter((m) => !m.es_pedaceria && !String(m.id).startsWith("local"))
      .map((m) => `<option value="${m.id}" ${String(m.id) === String(seleccionado) ? "selected" : ""}>${escaparHtml(m.nombre)}</option>`)
      .join("")
  );
}

function opcionesOperacionTarifa(seleccionada) {
  return (configProduccion?.colores || [])
    .filter((c) => c.medida === "longitud" || c.medida === "area")
    .map((c) => `<option value="${c.operacion}" ${c.operacion === seleccionada ? "selected" : ""}>${escaparHtml(c.etiqueta)} (${c.medida === "area" ? "$/cm²" : "$/cm"})</option>`)
    .join("");
}

function filaTarifa(t = {}) {
  return `<tr class="fila-tarifa">
    <td><select class="t-material">${opcionesMaterialTarifa(t.material_id)}</select></td>
    <td><select class="t-operacion">${opcionesOperacionTarifa(t.operacion)}</select></td>
    <td><input type="number" step="any" min="0" class="t-precio" value="${t.precio_unidad ?? 0}" /></td>
    <td><input type="number" step="any" min="0" class="t-minutos" value="${t.minutos_unidad ?? 0}" /></td>
    <td><button type="button" class="btn-rojo btn-sm" onclick="this.closest('tr').classList.add('oculto','borrar')">🗑️</button></td>
  </tr>`;
}

function renderizarTarifas(tarifas) {
  document.getElementById("cfg-tarifas").innerHTML = (tarifas || []).map(filaTarifa).join("");
  document.querySelectorAll("#cfg-tarifas .fila-tarifa").forEach((tr, i) => (tr.dataset.original = JSON.stringify({ material_id: tarifas[i].material_id, operacion: tarifas[i].operacion })));
}

async function guardarColoresConfig() {
  const lista = Array.from(document.querySelectorAll("#cfg-colores tr")).map((tr, i) => ({
    operacion: tr.dataset.operacion,
    hex: tr.querySelector(".cfg-hex").value,
    etiqueta: tr.querySelector(".cfg-etiqueta").value,
    medida: tr.querySelector(".cfg-medida").value,
    separa_material: tr.querySelector(".cfg-separa").checked,
    quitar_al_exportar: tr.querySelector(".cfg-quitar").checked,
    activo: tr.querySelector(".cfg-activo").checked,
    orden: i + 1,
  }));
  try {
    configProduccion = await pedirApi("/config/colores", { method: "PUT", body: JSON.stringify(lista) });
    alert("Colores guardados. Los diseños nuevos se medirán con estos colores.");
  } catch (err) {
    alert(err.message);
  }
}

async function guardarGeneralesConfig() {
  const datos = {};
  document.querySelectorAll(".cfg-general").forEach((i) => (datos[i.dataset.clave] = i.value));
  try {
    configProduccion = await pedirApi("/config/generales", { method: "PUT", body: JSON.stringify(datos) });
    alert("Valores guardados.");
  } catch (err) {
    alert(err.message);
  }
}

async function guardarTarifasConfig() {
  const lista = [];
  document.querySelectorAll("#cfg-tarifas .fila-tarifa").forEach((tr) => {
    const original = tr.dataset.original ? JSON.parse(tr.dataset.original) : null;
    const actual = {
      material_id: Number(tr.querySelector(".t-material").value) || null,
      operacion: tr.querySelector(".t-operacion").value,
      precio_unidad: Number(tr.querySelector(".t-precio").value) || 0,
      minutos_unidad: Number(tr.querySelector(".t-minutos").value) || 0,
    };
    // Si cambió el material o la operación, se borra la anterior.
    if (original && (original.material_id !== actual.material_id || original.operacion !== actual.operacion || tr.classList.contains("borrar"))) {
      lista.push({ ...original, borrar: true });
    }
    if (!tr.classList.contains("borrar")) lista.push(actual);
  });
  try {
    configProduccion = await pedirApi("/config/tarifas", { method: "PUT", body: JSON.stringify(lista) });
    renderizarTarifas(configProduccion.tarifas);
    alert("Tarifas guardadas.");
  } catch (err) {
    alert(err.message);
  }
}

async function guardarCalidadesConfig() {
  const lista = Array.from(document.querySelectorAll("#cfg-calidades tr")).map((tr, i) => ({
    clave: tr.dataset.clave,
    etiqueta: tr.querySelector(".cfg-q-etiqueta").value,
    multiplicador: Number(tr.querySelector(".cfg-q-mult").value) || 1,
    orden: i + 1,
  }));
  try {
    configProduccion = await pedirApi("/config/calidades", { method: "PUT", body: JSON.stringify(lista) });
    alert("Calidades guardadas.");
  } catch (err) {
    alert(err.message);
  }
}

async function cargarSugerenciasTarifas() {
  const cont = document.getElementById("cfg-sugerencias");
  try {
    const lista = await pedirApi("/config/tarifas/sugerencias");
    cont.innerHTML = lista.length
      ? lista
          .map(
            (s) => `<div class="fila-diseno">
              <span><strong>${escaparHtml(s.material)}</strong> · ${s.cortes} corte(s) · estimado ${s.minutos_estimados.toFixed(1)} min, real ${s.minutos_reales.toFixed(1)} min</span>
              <span class="texto-suave">${escaparHtml(s.sugerencia)}</span>
              ${s.cortes >= 3 && Math.abs(s.factor - 1) >= 0.1 ? `<button type="button" class="btn-amarillo btn-sm" onclick="aplicarAjusteTarifas(${s.material_id}, ${s.factor})">Ajustar ×${s.factor}</button>` : ""}
            </div>`
          )
          .join("")
      : `<p class="texto-suave">Todavía no hay cortes cerrados con tiempo real.</p>`;
  } catch (err) {
    cont.innerHTML = `<p class="texto-error">${escaparHtml(err.message)}</p>`;
  }
}

async function aplicarAjusteTarifas(materialId, factor) {
  if (!confirm(`¿Multiplicar precios y tiempos de este material por ${factor}?`)) return;
  try {
    await pedirApi(`/config/tarifas/ajustar/${materialId}`, { method: "POST", body: JSON.stringify({ factor }) });
    await cargarConfiguracion();
  } catch (err) {
    alert(err.message);
  }
}

// ---------------------------------------------------------------- arranque

// ---------------------------------------------------------------- máquinas

async function cargarMaquinas() {
  const tbody = document.getElementById("lista-maquinas");
  if (!tbody || !estaEnLinea()) return;
  let datos;
  try {
    datos = await pedirApi("/maquinas");
  } catch (_) {
    return;
  }
  const selTipo = document.getElementById("maq-tipo");
  if (selTipo && !selTipo.options.length) selTipo.innerHTML = datos.tipos.map((t) => `<option>${escaparHtml(t)}</option>`).join("");
  const esAdmin = tieneAlgunRol([]);
  tbody.innerHTML = datos.maquinas.length
    ? datos.maquinas
        .map(
          (m) => `<tr data-id="${m.id}">
        <td data-label="Nombre">${esAdmin ? `<input value="${escaparHtml(m.nombre)}" data-campo="nombre" />` : escaparHtml(m.nombre)}</td>
        <td data-label="Tipo">${esAdmin ? `<select data-campo="tipo">${datos.tipos.map((t) => `<option ${t === m.tipo ? "selected" : ""}>${escaparHtml(t)}</option>`).join("")}${datos.tipos.includes(m.tipo) ? "" : `<option selected>${escaparHtml(m.tipo)}</option>`}</select>` : escaparHtml(m.tipo)}</td>
        <td data-label="Notas">${esAdmin ? `<input value="${escaparHtml(m.notas)}" data-campo="notas" />` : escaparHtml(m.notas)}</td>
        <td data-label="Activa"><span class="badge ${m.activo ? "verde" : "rojo"}">${m.activo ? "Sí" : "No"}</span></td>
        <td>${esAdmin ? `<button type="button" class="btn-verde btn-sm" onclick="guardarMaquina(${m.id})">💾</button>
          <button type="button" class="btn-secundario btn-sm" onclick="guardarMaquina(${m.id}, ${!m.activo})">${m.activo ? "Desactivar" : "Activar"}</button>` : ""}</td>
      </tr>`
        )
        .join("")
    : `<tr><td colspan="5" class="texto-suave">Sin máquinas. Agrega las que tienes (CO2, MOPA, CNC…).</td></tr>`;
}

async function guardarMaquina(id, activo) {
  const fila = document.querySelector(`#lista-maquinas tr[data-id="${id}"]`);
  const cuerpo = activo === undefined
    ? { nombre: fila.querySelector('[data-campo="nombre"]').value, tipo: fila.querySelector('[data-campo="tipo"]').value, notas: fila.querySelector('[data-campo="notas"]').value }
    : { activo };
  try {
    await pedirApi(`/maquinas/${id}`, { method: "PATCH", body: JSON.stringify(cuerpo) });
    await cargarMaquinas();
  } catch (err) {
    alert(err.message);
  }
}

async function agregarMaquina(e) {
  e.preventDefault();
  try {
    await pedirApi("/maquinas", {
      method: "POST",
      body: JSON.stringify({
        nombre: document.getElementById("maq-nombre").value,
        tipo: document.getElementById("maq-tipo").value,
        notas: document.getElementById("maq-notas").value,
      }),
    });
    document.getElementById("form-maquina").reset();
    await cargarMaquinas();
  } catch (err) {
    alert(err.message);
  }
}

function inicializarProduccion() {
  document.getElementById("form-maquina")?.addEventListener("submit", agregarMaquina);
  document.getElementById("btn-cotizar")?.addEventListener("click", calcularEstimado);
  document.getElementById("form-placa-manual")?.addEventListener("submit", agregarPlacaManual);
  document.getElementById("btn-bandeja")?.addEventListener("click", async () => {
    document.getElementById("panel-bandeja")?.classList.toggle("oculto");
    await cargarBandeja();
  });
  document.getElementById("btn-guardar-colores")?.addEventListener("click", guardarColoresConfig);
  document.getElementById("btn-guardar-generales")?.addEventListener("click", guardarGeneralesConfig);
  document.getElementById("btn-guardar-tarifas")?.addEventListener("click", guardarTarifasConfig);
  document.getElementById("btn-guardar-calidades")?.addEventListener("click", guardarCalidadesConfig);
  document.getElementById("btn-agregar-tarifa")?.addEventListener("click", () => {
    document.getElementById("cfg-tarifas").insertAdjacentHTML("beforeend", filaTarifa({}));
  });
  document.getElementById("select-apartado-rapido")?.addEventListener("change", (e) => {
    if (e.target.value === "tab-configuracion") cargarConfiguracion();
  });
  // La bandeja se revisa sola cada minuto para avisar de archivos nuevos.
  setInterval(() => token && estaEnLinea() && cargarBandeja(), 60000);
  if (token && estaEnLinea()) cargarBandeja();
}
