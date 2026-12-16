/* ==================== ACOMODOS Y CORTES ====================
   Lista de lo que se mandó a cortar: ticket, material, placa o pedacería (con su número:
   12 = placa 12, 12.1 = primera pedacería que salió de ella) y cuántas piezas. */

let acomodosDatos = [];
let acomodosTemporizador = null;

const ESTADOS_ACOMODO = {
  propuesto: ["Por revisar", "amarillo"],
  confirmado: ["Apartado · por cortar", "azul"],
  cortado: ["Cortado", "verde"],
  cancelado: ["Cancelado", "gris"],
  revertido: ["Revertido", "gris"],
};

function nombrePlacaAcomodo(a) {
  if (!a.placa_id) return "—";
  const etq = a.etiqueta || String(a.placa_id);
  if (a.placa_tipo === "retazo") {
    const padre = etq.includes(".") ? etq.slice(0, etq.lastIndexOf(".")) : "";
    return `Pedacería <strong>${escaparHtml(etq)}</strong>${padre ? ` <span class="texto-suave">(de la placa ${escaparHtml(padre)})</span>` : ""}`;
  }
  return `Placa <strong>${escaparHtml(etq)}</strong>`;
}

async function cargarAcomodos() {
  const tbody = document.getElementById("lista-acomodos");
  if (!tbody) return;
  const buscar = (document.getElementById("filtro-acomodos")?.value || "").trim();
  try {
    acomodosDatos = await pedirApi(`/acomodos?limite=500${buscar ? `&buscar=${encodeURIComponent(buscar)}` : ""}`);
  } catch (e) {
    tbody.innerHTML = `<tr><td colspan="8" class="texto-error">${escaparHtml(e.message)}</td></tr>`;
    return;
  }
  pintarAcomodos();
}

function pintarAcomodos() {
  const tbody = document.getElementById("lista-acomodos");
  if (!tbody) return;
  const estado = document.getElementById("filtro-acomodos-estado")?.value || "";
  const lista = (acomodosDatos || []).filter((a) => !estado || a.estado === estado);
  tbody.innerHTML = lista.length
    ? lista
        .map((a) => {
          const [txtEstado, color] = ESTADOS_ACOMODO[a.estado] || [a.estado, "gris"];
          const medida = a.ancho_mm ? ` <span class="texto-suave">${Math.round(a.ancho_mm / 10)}×${Math.round(a.alto_mm / 10)} cm</span>` : "";
          const ped = (a.pedaceria || []).length
            ? a.pedaceria.map((p) => `<span class="badge ${p.estado === "disponible" ? "verde" : "gris"}" title="${escaparHtml(p.estado)}">${escaparHtml(p.etiqueta)} · ${p.area_cm2} cm²</span>`).join(" ")
            : `<span class="texto-suave">${a.estado === "cortado" ? "ninguna" : "—"}</span>`;
          const valida = a.valida === false ? ` <span class="badge rojo" title="No cumplió margen o separación">no cumple</span>` : "";
          return `<tr>
            <td data-label="#">${a.id}</td>
            <td data-label="Fecha">${escaparHtml(a.fecha || "")}</td>
            <td data-label="Ticket"><a href="#" onclick="abrirModalTicket(${a.ticket_id}); return false;"><strong>${escaparHtml(a.folio || "")}</strong></a> <span class="texto-suave">${escaparHtml(a.cliente || "")}</span></td>
            <td data-label="Material">${escaparHtml(a.material || "")}</td>
            <td data-label="Placa / pedacería">${nombrePlacaAcomodo(a)}${medida}</td>
            <td data-label="Piezas"><strong>${a.piezas ?? 0}</strong></td>
            <td data-label="Estado"><span class="badge ${color}">${escaparHtml(txtEstado)}</span>${valida}${a.maquina ? ` <span class="texto-suave">${escaparHtml(a.maquina)}${a.minutos_reales ? ` · ${a.minutos_reales} min` : ""}</span>` : ""}</td>
            <td data-label="Pedacería que salió">${ped}</td>
          </tr>`;
        })
        .join("")
    : `<tr><td colspan="8" class="texto-suave">Todavía no hay acomodos${estado ? " con ese estado" : ""}.</td></tr>`;
}

document.addEventListener("DOMContentLoaded", () => {
  // Los parciales se cargan después: se engancha con delegación.
  document.addEventListener("click", (e) => {
    if (e.target?.id === "btn-recargar-acomodos") cargarAcomodos();
  });
  document.addEventListener("input", (e) => {
    if (e.target?.id === "filtro-acomodos") {
      clearTimeout(acomodosTemporizador);
      acomodosTemporizador = setTimeout(cargarAcomodos, 350);
    }
  });
  document.addEventListener("change", (e) => {
    if (e.target?.id === "filtro-acomodos-estado") pintarAcomodos();
  });
});

/* ==================== REVISIÓN DE PEDACERÍA SIN USAR ====================
   Cada cierto tiempo (Configuración › días sin usarse) el POS avisa de la pedacería que no se ha
   usado. Aquí se decide: Conservar (vuelve a contar desde hoy), Merma (se queda registrada pero ya
   no se ofrece para acomodos) o Desechar (se da de baja: su costo cuenta como pérdida en el Balance). */

let revisionPedaceria = { dias: 0, lista: [] };

async function cargarPedaceriaSinUso() {
  try {
    revisionPedaceria = await pedirApi("/placas/sin-uso");
  } catch (_) {
    revisionPedaceria = { dias: 0, lista: [] };
  }
  return revisionPedaceria;
}

async function abrirRevisionPedaceria() {
  abrirModal("modal-revision-pedaceria");
  const tbody = document.getElementById("lista-revision-pedaceria");
  if (tbody) tbody.innerHTML = `<tr><td colspan="7" class="texto-suave">Cargando…</td></tr>`;
  await cargarPedaceriaSinUso();
  pintarRevisionPedaceria();
}

function pintarRevisionPedaceria() {
  const tbody = document.getElementById("lista-revision-pedaceria");
  const intro = document.getElementById("revision-pedaceria-intro");
  const { dias, lista } = revisionPedaceria || { dias: 0, lista: [] };
  if (intro) {
    intro.innerHTML = dias > 0
      ? `Pedacería y placas ya cortadas que llevan <strong>más de ${dias} días</strong> sin usarse. Revisa en tu stock y decide:
         <strong>Conservar</strong> (vuelve a contar desde hoy), <strong>Merma</strong> (se queda registrada pero ya no se ofrece para acomodos)
         o <strong>Desechar</strong> (se da de baja y su costo cuenta como pérdida en el Balance). Los días se cambian en Configuración.`
      : `La revisión está apagada (Configuración › días sin usarse = 0).`;
  }
  if (!tbody) return;
  const total = (lista || []).reduce((s, p) => s + (Number(p.valor) || 0), 0);
  tbody.innerHTML = (lista || []).length
    ? lista
        .map(
          (p) => `<tr data-placa="${p.id}">
            <td data-label="Material">${escaparHtml(p.material)}</td>
            <td data-label="Pedacería"><strong>${p.tipo === "retazo" ? "Pedacería" : "Placa"} ${escaparHtml(p.etiqueta || "#" + p.id)}</strong>
              ${p.chica_para_material ? `<br><span class="badge amarillo" title="Es más chica que la medida de merma de este material">más chica que la merma del material</span>` : ""}</td>
            <td data-label="Medida">${Math.round(p.ancho_mm / 10)}×${Math.round(p.alto_mm / 10)} cm</td>
            <td data-label="Área">${p.area_cm2} cm²</td>
            <td data-label="Último uso">${escaparHtml(p.ultimo_uso || "")} <span class="texto-suave">(${p.dias} días)</span></td>
            <td data-label="Valor aprox.">${p.valor != null ? formatearMoneda(p.valor) : "—"}</td>
            <td data-label="Decisión" style="white-space:nowrap;">
              <button type="button" class="btn-secundario btn-sm" onclick="decidirPedaceria(${p.id}, 'conservar')">Conservar</button>
              <button type="button" class="btn-secundario btn-sm" onclick="decidirPedaceria(${p.id}, 'merma')">Merma</button>
              <button type="button" class="btn-rojo btn-sm" onclick="decidirPedaceria(${p.id}, 'desechar')">Desechar</button>
            </td>
          </tr>`
        )
        .join("") +
      `<tr><td colspan="5" style="text-align:right;"><strong>Total en revisión (${lista.length})</strong></td><td><strong>${formatearMoneda(total)}</strong></td><td></td></tr>`
    : `<tr><td colspan="7" class="texto-suave">${dias > 0 ? "No hay pedacería pendiente de revisar. 👍" : "—"}</td></tr>`;
}

async function decidirPedaceria(id, decision) {
  const p = (revisionPedaceria.lista || []).find((x) => x.id === id);
  const nombre = p ? `${p.tipo === "retazo" ? "la pedacería" : "la placa"} ${p.etiqueta} de ${p.material}` : `#${id}`;
  try {
    if (decision === "conservar") {
      await pedirApi(`/placas/${id}/conservar`, { method: "POST" });
    } else if (decision === "merma") {
      await pedirApi(`/placas/${id}/estado`, { method: "POST", body: JSON.stringify({ estado: "merma" }) });
    } else {
      if (!confirm(`¿Desechar ${nombre}?\n\nSe da de baja y su costo cuenta como material perdido en el Balance. Se puede restaurar después en el material › Placas y pedacería.`)) return;
      await pedirApi(`/placas/${id}/eliminar`, { method: "POST", body: JSON.stringify({ motivo: "Revisión de pedacería sin usar: desechada" }) });
    }
  } catch (e) {
    alert("No se pudo: " + e.message);
    return;
  }
  revisionPedaceria.lista = (revisionPedaceria.lista || []).filter((x) => x.id !== id);
  pintarRevisionPedaceria();
  if (typeof renderizarNotificaciones === "function") renderizarNotificaciones();
}

// Lista para imprimir y llevarla al stock.
function imprimirRevisionPedaceria() {
  const { dias, lista } = revisionPedaceria || { dias: 0, lista: [] };
  const filas = (lista || [])
    .map((p) => `<tr><td>☐</td><td>${escaparHtml(p.material)}</td><td>${p.tipo === "retazo" ? "Pedacería" : "Placa"} ${escaparHtml(p.etiqueta)}</td>
      <td>${Math.round(p.ancho_mm / 10)}×${Math.round(p.alto_mm / 10)} cm</td><td>${p.area_cm2} cm²</td><td>${escaparHtml(p.ultimo_uso || "")} (${p.dias} d)</td>
      <td>${p.valor != null ? formatearMoneda(p.valor) : ""}</td><td></td></tr>`)
    .join("");
  const w = window.open("", "_blank");
  if (!w) {
    alert("El navegador bloqueó la ventana para imprimir.");
    return;
  }
  w.document.write(`<!DOCTYPE html><html lang="es"><head><meta charset="UTF-8"><title>Pedacería sin usar</title>
    <style>body{font-family:sans-serif;font-size:12px;margin:18px}table{border-collapse:collapse;width:100%}th,td{border:1px solid #999;padding:4px 6px;text-align:left}th{background:#eee}</style>
    </head><body><h2>Pedacería sin usar (más de ${dias} días) · ${new Date().toLocaleDateString()}</h2>
    <p>Marca en el stock qué se conserva (C), pasa a merma (M) o se desecha (D), y luego regístralo en el POS.</p>
    <table><thead><tr><th>✓</th><th>Material</th><th>Pedacería</th><th>Medida</th><th>Área</th><th>Último uso</th><th>Valor aprox.</th><th>C / M / D</th></tr></thead>
    <tbody>${filas || '<tr><td colspan="8">Nada pendiente.</td></tr>'}</tbody></table></body></html>`);
  w.document.close();
  w.focus();
  w.print();
}
