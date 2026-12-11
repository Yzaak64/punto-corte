// Ticket impreso: 1/4 de A4 (105 × 148.5 mm). Si no cabe, 1/2 A4 cortada en vertical
// (105 × 297 mm); si tampoco cabe, varias hojas de ese tamaño y se dice cuántas.
// Hoja blanca, todo en negro. El logo se sube en Configuración › Ticket impreso.

const HOJA_ANCHO_MM = 105;
const HOJA_CUARTO_MM = 148.5;
const HOJA_MEDIA_MM = 297;
const MARGEN_MM = 6;
const PX_POR_MM = 96 / 25.4;

// ---------------------------------------------------------------- logo

async function obtenerLogoEmpresa() {
  try {
    if (typeof estaEnLinea === "function" && !estaEnLinea()) throw new Error("sin conexión");
    const res = await apiFetch("/config/logo");
    if (res.status === 404) {
      localStorage.removeItem("logo_empresa");
      return "";
    }
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const blob = await res.blob();
    const url = await new Promise((ok, mal) => {
      const r = new FileReader();
      r.onload = () => ok(r.result);
      r.onerror = mal;
      r.readAsDataURL(blob);
    });
    try {
      localStorage.setItem("logo_empresa", url);
    } catch (_) {}
    return url;
  } catch (_) {
    return localStorage.getItem("logo_empresa") || "";
  }
}

// Reduce la imagen para que no pese (máx. 800 px), salvo SVG.
async function prepararLogo(archivo) {
  if (archivo.type === "image/svg+xml") return archivo;
  const img = await new Promise((ok, mal) => {
    const i = new Image();
    i.onload = () => ok(i);
    i.onerror = () => mal(new Error("No se pudo leer la imagen"));
    i.src = URL.createObjectURL(archivo);
  });
  const escala = Math.min(1, 800 / Math.max(img.width, img.height));
  const c = document.createElement("canvas");
  c.width = Math.round(img.width * escala);
  c.height = Math.round(img.height * escala);
  c.getContext("2d").drawImage(img, 0, 0, c.width, c.height);
  return await new Promise((ok) => c.toBlob(ok, "image/png"));
}

async function pintarLogoConfiguracion() {
  const vista = document.getElementById("cfg-logo-vista");
  if (!vista) return;
  const url = await obtenerLogoEmpresa();
  vista.innerHTML = url ? `<img src="${url}" alt="Logo de la empresa" />` : `<span class="texto-suave">Sin logo</span>`;
}

async function subirLogoEmpresa(archivo) {
  if (!archivo) return;
  try {
    const blob = await prepararLogo(archivo);
    const res = await apiFetch("/config/logo", { method: "PUT", headers: { "Content-Type": blob.type || archivo.type }, body: blob });
    if (!res.ok) throw new Error((await res.text()) || `HTTP ${res.status}`);
  } catch (err) {
    alert("No se pudo guardar el logo: " + err.message);
  }
  await pintarLogoConfiguracion();
}

async function quitarLogoEmpresa() {
  if (!confirm("¿Quitar el logo del ticket impreso?")) return;
  try {
    await apiFetch("/config/logo", { method: "DELETE" });
    localStorage.removeItem("logo_empresa");
  } catch (err) {
    alert(err.message);
  }
  await pintarLogoConfiguracion();
}

// ---------------------------------------------------------------- contenido

function lineasMaterialesImpreso(tk) {
  return (tk.materiales || []).map((m) => {
    const mat = m.material_id ? (materialesCache || []).find((x) => String(x.id) === String(m.material_id)) : null;
    const nombre = m.nombre_personalizado || mat?.nombre || "Material";
    const cant = Number(m.cantidad) || 1;
    const area = calcularAreaCm2(m.ancho_cm, m.alto_cm) * cant * (Number(m.unidades_piezas) || 1);
    return `${nombre} — ${formatearMedidasCm(m.ancho_cm, m.alto_cm)} × ${cant} (${area.toFixed(1)} cm²)`;
  });
}

const CSS_TICKET_IMPRESO = `
  .ticket-impreso { box-sizing: border-box; width: ${HOJA_ANCHO_MM}mm; padding: ${MARGEN_MM}mm; background: #fff; color: #000;
    font-family: "Helvetica Neue", Arial, sans-serif; font-size: 9pt; line-height: 1.35; }
  .ticket-impreso * { color: #000 !important; }
  .ti-logo { text-align: center; margin-bottom: 2.5mm; }
  .ti-logo img { max-width: 55mm; max-height: 22mm; object-fit: contain; }
  .ti-folio { text-align: center; font-size: 15pt; font-weight: 800; letter-spacing: 0.04em; border-top: 0.6pt solid #000; border-bottom: 0.6pt solid #000; padding: 1.5mm 0; margin-bottom: 2.5mm; }
  .ti-hojas { text-align: center; font-size: 7.5pt; margin: -1.5mm 0 2mm; }
  .ti-dato { margin: 0 0 1.4mm; }
  .ti-dato b { font-weight: 700; }
  .ti-sub { font-weight: 700; margin: 2.5mm 0 1mm; }
  .ti-mats { margin: 0 0 1mm; padding-left: 4.5mm; }
  .ti-mats li { margin: 0 0 0.8mm; }
  .ti-firmas { margin-top: 3mm; }
  .ti-firmas .ti-dato { border-bottom: 0.4pt dotted #000; padding-bottom: 1mm; }
  .ti-totales { margin-top: 3mm; border-top: 0.6pt solid #000; padding-top: 2mm; display: grid; grid-template-columns: 1fr 1fr 1fr; text-align: center; gap: 1mm; }
  .ti-totales span { display: block; font-size: 7pt; text-transform: uppercase; letter-spacing: 0.05em; }
  .ti-totales strong { font-size: 10pt; }
`;

function htmlTicketImpreso(tk, logo, hojas = 1) {
  const e = escaparHtml;
  const lugar = [tk.lugar, tk.link].filter((x) => x && String(x).trim()).join(" · ") || "-";
  const mats = lineasMaterialesImpreso(tk);
  const tel = tk.telefono ? ` (${e(tk.telefono)})` : "";
  return `<div class="ticket-impreso">
    ${logo ? `<div class="ti-logo"><img src="${logo}" alt="" /></div>` : ""}
    <div class="ti-folio">Folio: ${e(tk.folio || `TK-${tk.id}`)}</div>
    ${hojas > 1 ? `<div class="ti-hojas">Este ticket ocupa ${hojas} hojas</div>` : ""}
    <p class="ti-dato"><b>Cliente:</b> ${e(tk.cliente || "-")}${tel}</p>
    <p class="ti-dato"><b>Descripción:</b> ${e(tk.descripcion || "-")}</p>
    <p class="ti-dato"><b>Lugar / Link:</b> ${e(lugar)}</p>
    <p class="ti-dato"><b>Fecha tentativa:</b> ${e(formatearFechaCorta(tk.fecha_tentativa))}</p>
    <p class="ti-dato"><b>Fecha evento / final:</b> ${e(formatearFechaCorta(tk.fecha_evento))}</p>
    <div class="ti-sub">Materiales:</div>
    ${mats.length ? `<ul class="ti-mats">${mats.map((l) => `<li>${e(l)}</li>`).join("")}</ul>` : `<p class="ti-dato">-</p>`}
    <div class="ti-firmas">
      <p class="ti-dato"><b>Responsable diseño:</b> ${e(tk.disenador || "")}</p>
      <p class="ti-dato"><b>Responsable corte:</b> ${e(tk.operador || "")}</p>
    </div>
    <div class="ti-totales">
      <div><span>Total</span><strong>${formatearMoneda(tk.total)}</strong></div>
      <div><span>Pagado</span><strong>${formatearMoneda(tk.monto_pagado)}</strong></div>
      <div><span>Saldo</span><strong>${formatearMoneda(tk.saldo)}</strong></div>
    </div>
  </div>`;
}

// Alto del contenido en mm (sin márgenes), medido fuera de pantalla.
async function medirTicketMm(html) {
  const caja = document.createElement("div");
  caja.style.cssText = "position:fixed; left:-10000px; top:0; visibility:hidden;";
  caja.innerHTML = `<style>${CSS_TICKET_IMPRESO}</style>${html}`;
  document.body.appendChild(caja);
  const imgs = [...caja.querySelectorAll("img")];
  await Promise.all(imgs.map((i) => (i.complete ? null : new Promise((ok) => ((i.onload = ok), (i.onerror = ok))))));
  const alto = caja.querySelector(".ticket-impreso").getBoundingClientRect().height / PX_POR_MM - 2 * MARGEN_MM;
  caja.remove();
  return alto;
}

// Elige el tamaño de hoja: { altoHoja, hojas, nombre }.
async function tamanoTicket(tk, logo) {
  const alto = await medirTicketMm(htmlTicketImpreso(tk, logo));
  const utilCuarto = HOJA_CUARTO_MM - 2 * MARGEN_MM;
  const utilMedia = HOJA_MEDIA_MM - 2 * MARGEN_MM;
  if (alto <= utilCuarto) return { altoHoja: HOJA_CUARTO_MM, hojas: 1, nombre: "1/4 de hoja" };
  return { altoHoja: HOJA_MEDIA_MM, hojas: Math.max(1, Math.ceil(alto / utilMedia)), nombre: "1/2 hoja (vertical)" };
}

async function imprimirTicket(tk) {
  const logo = await obtenerLogoEmpresa();
  const t = await tamanoTicket(tk, logo);
  const html = htmlTicketImpreso(tk, logo, t.hojas);
  const doc = `<!DOCTYPE html><html lang="es"><head><meta charset="utf-8"><title>Ticket ${escaparHtml(tk.folio || "")}</title>
    <style>
      @page { size: ${HOJA_ANCHO_MM}mm ${t.altoHoja}mm; margin: ${MARGEN_MM}mm; }
      html, body { margin: 0; padding: 0; background: #fff; }
      ${CSS_TICKET_IMPRESO}
      .ticket-impreso { padding: 0; width: ${HOJA_ANCHO_MM - 2 * MARGEN_MM}mm; }
      @media print { .ticket-impreso { break-inside: auto; } .ti-totales, .ti-firmas { break-inside: avoid; } }
    </style></head><body>${html}</body></html>`;
  if (esAndroidApp()) {
    // En Android se imprime con el sistema (impresora o PDF); las imágenes van dentro del HTML.
    const docAndroid = await incrustarImagenes(doc);
    window.PuntoCorteAndroid.imprimir(docAndroid, `Ticket ${tk.folio || ""}`, HOJA_ANCHO_MM, t.altoHoja);
    return t;
  }
  const marco = document.createElement("iframe");
  marco.style.cssText = "position:fixed; right:0; bottom:0; width:0; height:0; border:0;";
  document.body.appendChild(marco);
  marco.contentDocument.open();
  marco.contentDocument.write(doc);
  marco.contentDocument.close();
  const imgs = [...marco.contentDocument.images];
  await Promise.all(imgs.map((i) => (i.complete ? null : new Promise((ok) => ((i.onload = ok), (i.onerror = ok))))));
  marco.contentWindow.focus();
  marco.contentWindow.print();
  setTimeout(() => marco.remove(), 60000);
  return t;
}

// Vista previa dentro del modal del comprobante.
async function pintarVistaTicket(tk) {
  const cont = document.getElementById("contenido-comprobante");
  if (!cont) return;
  const logo = await obtenerLogoEmpresa();
  const t = await tamanoTicket(tk, logo);
  cont.innerHTML = `<style>${CSS_TICKET_IMPRESO}
      .vista-hoja { background:#fff; margin: 0 auto; width:${HOJA_ANCHO_MM}mm; min-height:${t.altoHoja}mm; box-shadow: 0 2px 12px rgba(0,0,0,.35); }</style>
    <p class="texto-suave" style="text-align:center; margin-top:0;">Se imprime en ${t.nombre} (${HOJA_ANCHO_MM} × ${t.altoHoja} mm)${t.hojas > 1 ? ` · ${t.hojas} hojas` : ""}</p>
    <div class="vista-hoja">${htmlTicketImpreso(tk, logo, t.hojas)}</div>`;
}

function inicializarTicketImpreso() {
  document.getElementById("cfg-logo-archivo")?.addEventListener("change", (e) => {
    subirLogoEmpresa(e.target.files[0]);
    e.target.value = "";
  });
  document.getElementById("btn-quitar-logo")?.addEventListener("click", quitarLogoEmpresa);
}


// Cambia las imágenes blob:/relativas por data: para que el HTML se pueda imprimir en otra vista.
async function incrustarImagenes(html) {
  const srcs = [...new Set([...html.matchAll(/<img[^>]+src="([^"]+)"/g)].map((m) => m[1]).filter((u) => !u.startsWith("data:")))];
  for (const src of srcs) {
    try {
      const res = await fetch(src.replace(/&amp;/g, "&"));
      const blob = await res.blob();
      const datos = await new Promise((ok) => { const r = new FileReader(); r.onload = () => ok(r.result); r.readAsDataURL(blob); });
      html = html.split(`src="${src}"`).join(`src="${datos}"`);
    } catch (_) { /* si no se puede, se queda como estaba */ }
  }
  return html;
}
