// Estado global único y utilidades compartidas (cm², lugar, link, pedacería, formatos y datalists)
let inventarioCache = [];
let materialesCache = [];
let proveedoresCache = [];
let ticketsCache = [];
let comprasCache = [];
let gastosCache = [];
let gastosPendientesCache = [];
let comprasPendientesCache = [];
let notificacionesCache = [];

window.materialesTicketActual = [];
window.ticketIdActual = null;
window.tipoGastoActual = "negocio";
window.unidadMedidaActual = "cm2";
window.proveedoresCostosCache = [];

let filtroTickets = "todos";
let modoEdicionInventario = false;
let modoEdicionMateriales = false;
let modoEdicionProveedores = false;
let imagenPegadaBlob = null;
let pendienteGuardarTicket = null;

function generarUuid() {
  if (window.crypto && typeof window.crypto.randomUUID === "function") {
    return window.crypto.randomUUID();
  }
  return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, (c) => {
    const r = (Math.random() * 16) | 0;
    const v = c === "x" ? r : (r & 0x3) | 0x8;
    return v.toString(16);
  });
}

function escaparHtml(texto) {
  return String(texto ?? "")
  .replace(/&/g, "&amp;")
  .replace(/</g, "&lt;")
  .replace(/>/g, "&gt;")
  .replace(/"/g, "&quot;")
  .replace(/'/g, "&#39;");
}

function formatearMoneda(valor) {
  const num = Number(valor);
  const seguro = Number.isFinite(num) ? num : 0;
  return new Intl.NumberFormat("es-MX", {
    style: "currency",
    currency: "MXN",
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(seguro);
}

function formatearFechaCorta(valor) {
  if (!valor) return "-";
  const texto = String(valor).trim();
  const fecha = new Date(texto.length <= 10 ? `${texto}T00:00:00` : texto);
  if (Number.isNaN(fecha.getTime())) return texto;
  return fecha.toLocaleDateString("es-MX", {
    year: "numeric",
    month: "short",
    day: "2-digit",
  });
}

function esEnlaceUrl(valor) {
  return /^https?:\/\/.+/i.test(String(valor || "").trim());
}

function extraerLugarYLink(lugarCampo, linkCampo, legacyCampo = "") {
  let lugar = String(lugarCampo || "").trim();
  let link = String(linkCampo || "").trim();
  const leg = String(legacyCampo || "").trim();

  if (!lugar && !link && leg) {
    if (esEnlaceUrl(leg)) link = leg;
    else lugar = leg;
  } else if (lugar && !link && esEnlaceUrl(lugar)) {
    link = lugar;
    lugar = "";
  }
  return { lugar, link };
}

function parsearMedidasCm(texto) {
  if (!texto) return { ancho: 0, alto: 0, areaCm2: 0 };
  const partes = String(texto)
  .replace(/×|x|X/g, "*")
  .split("*")
  .map((p) => parseFloat(p.trim()))
  .filter((n) => !Number.isNaN(n) && n > 0);

  if (partes.length >= 2) {
    return { ancho: partes[0], alto: partes[1], areaCm2: partes[0] * partes[1] };
  }
  if (partes.length === 1) {
    return { ancho: partes[0], alto: 0, areaCm2: partes[0] };
  }
  return { ancho: 0, alto: 0, areaCm2: 0 };
}

function calcularAreaCm2(ancho, alto, fallbackTexto = "") {
  const a = parseFloat(ancho) || 0;
  const b = parseFloat(alto) || 0;
  if (a > 0 && b > 0) return a * b;
  if (fallbackTexto) {
    return parsearMedidasCm(fallbackTexto).areaCm2;
  }
  return 0;
}

function formatearMedidasCm(ancho, alto, fallbackTexto = "") {
  const a = parseFloat(ancho) || 0;
  const b = parseFloat(alto) || 0;
  if (a > 0 && b > 0) return `${a} × ${b} cm`;
  if (fallbackTexto && String(fallbackTexto).trim()) return String(fallbackTexto).trim();
  return "-";
}

function coincideLugar(valorLugar, filtroLugar) {
  const q = String(filtroLugar || "").trim().toLowerCase();
  if (!q) return true;
  return String(valorLugar || "").toLowerCase().includes(q);
}

function renderLugarHtml(valor) {
  const limpio = String(valor || "").trim();
  return limpio ? `<strong>${escaparHtml(limpio)}</strong>` : "<small>-</small>";
}

function renderLinkHtml(valor, texto = "🔗 Abrir link") {
  const limpio = String(valor || "").trim();
  if (!limpio) return "<small>-</small>";
  if (!esEnlaceUrl(limpio)) return escaparHtml(limpio);
  const attrUrl = escaparHtml(limpio);
  return `<a href="#" onclick="event.preventDefault(); abrirEnlaceExterno('${attrUrl}')">${escaparHtml(texto)}</a>`;
}

async function abrirEnlaceExterno(url) {
  const limpio = String(url || "").trim();
  if (!esEnlaceUrl(limpio)) return;
  try {
    if (window.__TAURI__?.shell?.open) {
      return await window.__TAURI__.shell.open(limpio);
    }
    if (window.__TAURI__?.opener?.openUrl) {
      return await window.__TAURI__.opener.openUrl(limpio);
    }
  } catch (_) {}
  window.open(limpio, "_blank", "noopener,noreferrer");
}

function cerrarModal(id) {
  document.getElementById(id)?.classList.add("oculto");
}

function abrirModal(id) {
  document.getElementById(id)?.classList.remove("oculto");
}

function formatearEstado(estado) {
  const etiquetas = {
    urgente_pedido: "🚨 Para pedido (Urgente)",
    falta_stock: "📦 Falta en stock",
    pendiente_pago: "Pendiente de pago",
    por_disenar: "Por diseñar",
    por_cortar: "Por cortar",
  };
  if (etiquetas[estado]) return etiquetas[estado];
  return String(estado || "")
  .replace(/_/g, " ")
  .replace(/\b\w/g, (l) => l.toUpperCase());
}

function getBadgeColor(estado) {
  const map = {
    pendiente: "gris",
    cotizacion: "azul",
    por_disenar: "azul",
    por_cortar: "amarillo",
    correccion: "rojo",
    listo: "verde",
    entregado: "verde",
    pendiente_pago: "rojo",
    anticipo: "amarillo",
    pagado: "verde",
    comprado: "verde",
    urgente_pedido: "rojo",
    falta_stock: "amarillo",
  };
  return map[estado] || "gris";
}

function esMaterialPedaceria(mat) {
  if (!mat) return false;
  return Boolean(mat.es_pedaceria) || /unidad\/pedacer[ií]a/i.test(String(mat.nombre || ""));
}

function formatearNombrePedaceria(nombreBase) {
  const limpio = String(nombreBase || "Material").replace(/\s*\(Unidad\/Pedacer[ií]a\)\s*$/i, "").trim();
  return `${limpio} (Unidad/Pedaceria)`;
}

function buscarPedaceriaCompatible(nombreMaterial, anchoReq, altoReq) {
  const base = String(nombreMaterial || "")
  .replace(/\s*\(Unidad\/Pedacer[ií]a\)\s*$/i, "")
  .trim()
  .toLowerCase();
  const aReq = parseFloat(anchoReq) || 0;
  const hReq = parseFloat(altoReq) || 0;
  const areaReq = aReq * hReq;
  if (!base || areaReq <= 0) return null;

  return (
    (materialesCache || []).find((m) => {
      if (!esMaterialPedaceria(m)) return false;
      if ((Number(m.stock) || 0) <= 0) return false;
      const nom = String(m.nombre || "").toLowerCase();
      if (!nom.includes(base)) return false;
      const aDisp = Number(m.ancho_cm) || 0;
      const hDisp = Number(m.alto_cm) || 0;
      const cabeDirecto = aDisp >= aReq && hDisp >= hReq;
      const cabeRotado = aDisp >= hReq && hDisp >= aReq;
      return (cabeDirecto || cabeRotado) && aDisp * hDisp >= areaReq;
    }) || null
  );
}

function obtenerComprasPendientesTicket(ticketId, folio = "") {
  const idStr = String(ticketId || "").trim();
  const folioStr = String(folio || "").trim();
  return (comprasCache || []).filter((c) => {
    if (c.estado === "comprado") return false;
    const matchId = idStr && String(c.ticket_id || "") === idStr;
    const matchFolio = folioStr && String(c.ticket_folio || "") === folioStr;
    return matchId || matchFolio;
  });
}

function poblarDatalist(id, valores = []) {
  const dl = document.getElementById(id);
  if (!dl) return;
  const unicos = Array.from(
    new Set(
      (valores || [])
      .map((v) => String(v || "").trim())
      .filter(Boolean)
    )
  ).sort((a, b) => a.localeCompare(b, "es"));

  dl.innerHTML = unicos.map((v) => `<option value="${escaparHtml(v)}"></option>`).join("");
}

function actualizarDatalistsGlobales() {
  const lugares = [];
  const enlaces = [];
  const clientes = [];
  const descripciones = [];
  const invItems = [];
  const matItems = [];
  const provItems = [];
  const compItems = [];
  const balItems = [];

  (ticketsCache || []).forEach((t) => {
    const { lugar, link } = extraerLugarYLink(t.lugar, t.link, t.lugar_entrega);
    if (lugar) lugares.push(lugar);
    if (link) enlaces.push(link);
    if (t.cliente) clientes.push(t.cliente);
    if (t.descripcion) descripciones.push(t.descripcion);
    if (t.folio) balItems.push(t.folio);
  });

    (inventarioCache || []).forEach((item) => {
      const { lugar, link } = extraerLugarYLink(item.lugar, item.link);
      if (lugar) lugares.push(lugar);
      if (link) enlaces.push(link);
      if (item.nombre) invItems.push(item.nombre);
      if (item.codigo) invItems.push(item.codigo);
    });

      (materialesCache || []).forEach((mat) => {
        const { lugar, link } = extraerLugarYLink(mat.lugar, mat.link);
        if (lugar) lugares.push(lugar);
        if (link) enlaces.push(link);
        if (mat.nombre) matItems.push(mat.nombre);
        if (mat.codigo) matItems.push(mat.codigo);
        if (mat.proveedor) provItems.push(mat.proveedor);
      });

        (proveedoresCache || []).forEach((prov) => {
          const { lugar, link } = extraerLugarYLink(prov.lugar, prov.link);
          if (lugar) lugares.push(lugar);
          if (link) enlaces.push(link);
          if (prov.proveedor) provItems.push(prov.proveedor);
          if (prov.articulo || prov.nombre) provItems.push(prov.articulo || prov.nombre);
        });

          (comprasCache || []).forEach((c) => {
            const { lugar, link } = extraerLugarYLink(c.lugar, c.link);
            if (lugar) lugares.push(lugar);
            if (link) enlaces.push(link);
            if (c.articulo || c.nombre) compItems.push(c.articulo || c.nombre);
            if (c.proveedor) provItems.push(c.proveedor);
          });

            (gastosCache || []).forEach((g) => {
              const { lugar, link } = extraerLugarYLink(g.lugar, g.link);
              if (lugar) lugares.push(lugar);
              if (link) enlaces.push(link);
              if (g.concepto) balItems.push(g.concepto);
              if (g.categoria) balItems.push(g.categoria);
            });

              poblarDatalist("datalist-lugares", lugares);
              poblarDatalist("datalist-enlaces-compra", enlaces);
              poblarDatalist("datalist-tk-clientes", clientes);
              poblarDatalist("datalist-tk-descripciones", descripciones);
              poblarDatalist("datalist-inv", invItems);
              poblarDatalist("datalist-mat", matItems);
              poblarDatalist("datalist-prov", provItems);
              poblarDatalist("datalist-comp", compItems);
              poblarDatalist("datalist-bal", balItems);
}

/* ==================== UNIDADES DE MATERIAL ==================== */
// cm² = placas y láminas (se miden por ancho × alto). El resto se lleva en su propia unidad:
// pintura en litros, cinta en cm, argollas en piezas… "contenido" es lo que trae una presentación.
const UNIDADES_MATERIAL = [
  { valor: "cm2", etiqueta: "cm² (placa / lámina)" },
  { valor: "cm", etiqueta: "cm (lineal: cinta, varilla, cordón)" },
  { valor: "m", etiqueta: "m (lineal)" },
  { valor: "L", etiqueta: "L (litros)" },
  { valor: "ml", etiqueta: "ml (mililitros)" },
  { valor: "kg", etiqueta: "kg" },
  { valor: "g", etiqueta: "g (gramos)" },
  { valor: "pieza", etiqueta: "pieza" },
];

function esUnidadArea(unidad) {
  return ["", "cm2", "cm²", "placa"].includes(String(unidad || "").trim().toLowerCase());
}

function textoUnidad(unidad) {
  return esUnidadArea(unidad) ? "cm²" : String(unidad || "pieza");
}

function opcionesUnidadHtml(seleccion, incluirArea = true) {
  return UNIDADES_MATERIAL.filter((u) => incluirArea || u.valor !== "cm2")
    .map((u) => `<option value="${u.valor}" ${String(seleccion || "cm2") === u.valor ? "selected" : ""}>${u.etiqueta}</option>`)
    .join("");
}

// Tamaño de una presentación: cm² de la placa, o litros/cm/piezas del envase.
function presentacionMaterial(mat) {
  if (!mat) return 0;
  if (esUnidadArea(mat.unidad)) return (Number(mat.ancho_cm) || 0) * (Number(mat.alto_cm) || 0);
  return Number(mat.contenido) > 0 ? Number(mat.contenido) : 1;
}

// Costo real (sin margen) de una unidad: $ por cm², por litro, por pieza…
function costoUnitarioMaterial(mat) {
  const p = presentacionMaterial(mat);
  return p > 0 ? (Number(mat?.costo_placa) || 0) / p : 0;
}

function formatearCantidadUnidad(valor, unidad) {
  const n = Number(valor) || 0;
  if (esUnidadArea(unidad)) return `${n.toLocaleString("es-MX", { maximumFractionDigits: 1 })} cm²`;
  return `${n.toLocaleString("es-MX", { minimumFractionDigits: n % 1 ? 3 : 0, maximumFractionDigits: 3 })} ${unidad || "pieza"}`;
}

// Costo extra: rojo si el material salió más caro (pérdida para el local), verde si salió más barato.
function htmlCostoExtra(extra) {
  const v = Math.round((Number(extra) || 0) * 100) / 100;
  if (Math.abs(v) < 0.005) return `<span class="texto-suave">$0.00</span>`;
  return v > 0
    ? `<span class="monto-extra-rojo" title="El material costó más de lo estimado">−${formatearMoneda(v)}</span>`
    : `<span class="monto-extra-verde" title="El material costó menos de lo estimado">+${formatearMoneda(-v)}</span>`;
}
