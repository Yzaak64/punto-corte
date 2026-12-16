// Gestión de tickets, corte láser, 3 espacios (Inventario, Materiales, Otro), pedacería y comprobantes

const ESTADOS_DISPARO_COMPRA = new Set(["por_disenar", "por_cortar", "correccion"]);
const ESTADOS_BLOQUEADOS_SIN_COMPRA = new Set(["listo", "entregado"]);

function normalizarTicket(tk = {}) {
    const { lugar, link } = extraerLugarYLink(tk.lugar, tk.link, tk.lugar_entrega);
    const total = Number(tk.total ?? tk.precio_total ?? 0) || 0;
    const anticipo = Number(tk.anticipo ?? tk.abono ?? 0) || 0;
    const montoPagado =
    tk.monto_pagado != null ? Number(tk.monto_pagado) || 0 : anticipo;
    const abonadoEfectivo = Math.max(anticipo, montoPagado);
    const saldo =
    tk.saldo != null ? Number(tk.saldo) || 0 : Math.max(0, total - abonadoEfectivo);

    return {
        ...tk,
        lugar,
        link,
        fecha_tentativa: tk.fecha_tentativa || tk.fecha_entrega_tentativa || "",
        total,
        anticipo,
        monto_pagado: abonadoEfectivo,
        saldo,
        estado_produccion: tk.estado_produccion || tk.estado || "pendiente",
        estado_pago: tk.estado_pago || "pendiente_pago",
        inventario_items: Array.isArray(tk.inventario_items) ? tk.inventario_items : [],
        materiales: Array.isArray(tk.materiales) ? tk.materiales : [],
        archivos: Array.isArray(tk.archivos) ? tk.archivos : [],
    };
}

async function cargarTickets() {
    try {
        if (navigator.onLine && token) {
            const res = await apiFetch("/tickets");
            if (res.ok) {
                const data = await res.json();
                const lista = Array.isArray(data) ? data : data.tickets || [];
                ticketsCache = lista.map(normalizarTicket);
                guardarCacheLocal("tickets", ticketsCache);
            }
        }
    } catch (_) {
        if (!ticketsCache.length) {
            ticketsCache = cargarCacheLocal("tickets", []).map(normalizarTicket);
        }
    }

    actualizarDatalistsGlobales();
    renderizarTickets();
    if (typeof renderizarNotificaciones === "function") {
        renderizarNotificaciones();
    }
}

function obtenerTicketsFiltrados() {
    const qCliente = (document.getElementById("filtro-tk-cliente")?.value || "").trim().toLowerCase();
    const qDesc = (document.getElementById("filtro-tk-descripcion")?.value || "").trim().toLowerCase();
    const qLugar = (document.getElementById("filtro-tk-lugar")?.value || "").trim();

    return (ticketsCache || []).filter((tk) => {
        if (filtroTickets && filtroTickets !== "todos") {
            if (filtroTickets === "pendiente_pago") {
                // Solo tickets ya en "listo" con saldo pendiente por liquidar
                if (tk.estado_produccion !== "listo") return false;
                if (Number(tk.saldo) <= 0 || tk.estado_pago === "pagado") return false;
            } else if (tk.estado_produccion !== filtroTickets) {
                return false;
            }
        }

        if (qCliente) {
            const textoCliente = `${tk.folio || ""} ${tk.cliente || ""} ${tk.telefono || ""}`.toLowerCase();
            if (!textoCliente.includes(qCliente)) return false;
        }

        if (qDesc) {
            const textoDesc = `${tk.descripcion || ""} ${tk.folio || ""} ${tk.notas || ""}`.toLowerCase();
            if (!textoDesc.includes(qDesc)) return false;
        }

        if (!coincideLugar(tk.lugar, qLugar)) return false;

        return true;
    });
}

function renderizarTickets() {
    const tbody = document.getElementById("lista-tickets");
    if (!tbody) return;

    const thMontos = document.getElementById("th-tk-montos");
    const esVistaPendientePago = filtroTickets === "pendiente_pago";
    if (thMontos) {
        thMontos.textContent = esVistaPendientePago ? "Falta por liquidar" : "Total / Saldo";
    }

    const filtrados = obtenerTicketsFiltrados();
    if (!filtrados.length) {
        tbody.innerHTML = `<tr><td colspan="12" class="texto-suave">No hay tickets que coincidan con el filtro.</td></tr>`;
        return;
    }

    tbody.innerHTML = filtrados
    .map((tk) => {
        const folio = escaparHtml(tk.folio || `TK-${tk.id}`);
        const badgeProd = `<span class="badge ${getBadgeColor(tk.estado_produccion)}">${escaparHtml(formatearEstado(tk.estado_produccion))}</span>`;
        const badgePago = `<span class="badge ${getBadgeColor(tk.estado_pago)}">${escaparHtml(formatearEstado(tk.estado_pago))}</span>`;
        const responsables =
        [
            tk.disenador ? `Dis: ${escaparHtml(tk.disenador)}` : "",
         tk.operador ? `Op: ${escaparHtml(tk.operador)}` : "",
        ]
        .filter(Boolean)
        .join(" · ") || "-";

        const pendientesPrecio = Array.isArray(tk.precios_pendientes) ? tk.precios_pendientes : [];
        const lineaExtra = pendientesPrecio.length
        ? `<div><span class="badge badge-pendiente-precio" title="${escaparHtml(pendientesPrecio.join(", "))}">⚠ Precio pendiente</span></div>`
        : Math.abs(Number(tk.costo_extra) || 0) >= 0.005
        ? `<div><small>Costo extra: ${htmlCostoExtra(tk.costo_extra)}</small></div>`
        : "";
        const celdaMontos = esVistaPendientePago
        ? `<div><strong class="texto-error">${formatearMoneda(tk.saldo)}</strong></div>${lineaExtra}`
        : `<div><small class="texto-suave">Total cobrado</small> <strong>${formatearMoneda(tk.total)}</strong></div><div><small class="texto-suave">Resto a pagar</small> ${formatearMoneda(tk.saldo)}</div>${lineaExtra}`;

        const pendientesCompra =
        typeof obtenerComprasPendientesTicket === "function"
        ? obtenerComprasPendientesTicket(tk.id, tk.folio)
        : [];
        const badgeCompra = pendientesCompra.length
        ? ` <div><span class="badge rojo">🛒 ${pendientesCompra.length} por comprar</span></div>`
        : "";

        return `
        <tr>
        <td data-label="Folio"><strong>${folio}</strong></td>
        <td data-label="Cliente">
        <div><strong>${escaparHtml(tk.cliente || "-")}</strong></div>
        ${tk.telefono ? `<small class="texto-suave">${escaparHtml(tk.telefono)}</small>` : ""}
        </td>
        <td data-label="Descripción" class="td-desc">${escaparHtml(tk.descripcion || "-")}${badgeCompra}</td>
        <td data-label="Lugar">${renderLugarHtml(tk.lugar)}</td>
        <td data-label="Link">${renderLinkHtml(tk.link, "🔗 Enlace")}</td>
        <td data-label="Fecha Tentativa">${escaparHtml(formatearFechaCorta(tk.fecha_tentativa))}</td>
        <td data-label="Fecha Evento / Final">${escaparHtml(formatearFechaCorta(tk.fecha_evento))}</td>
        <td data-label="Estado Prod.">${badgeProd}</td>
        <td data-label="Estado Pago">${badgePago}</td>
        <td data-label="${esVistaPendientePago ? "Falta por liquidar" : "Total / Saldo"}">${celdaMontos}</td>
        <td data-label="Responsables"><small>${responsables}</small></td>
        <td data-label="Acciones">
        <div style="display:flex; flex-wrap:wrap; gap:4px;">
        <button type="button" class="btn-secundario btn-sm" onclick="abrirModalTicket('${escaparHtml(tk.id)}')">✏️</button>
        <button type="button" class="btn-primario btn-sm" title="Diseños tentativos, cotización y archivos de producción" onclick="abrirModalDisenos('${escaparHtml(tk.id)}')">📁</button>
        <button type="button" class="btn-amarillo btn-sm" onclick="abrirModalCorreccion('${escaparHtml(tk.id)}')">🔧</button>
        <button type="button" class="btn-verde btn-sm" onclick="abrirComprobanteTicket('${escaparHtml(tk.id)}')">🧾</button>
        <button type="button" class="btn-rojo btn-sm" onclick="eliminarTicket('${escaparHtml(tk.id)}')">🗑️</button>
        </div>
        </td>
        </tr>
        `;
    })
    .join("");
}

function obtenerCostoCm2Material(mat) {
    if (!mat) return 0;
    if (typeof calcularCostoCm2ConFactor === "function") {
        return calcularCostoCm2ConFactor(mat);
    }
    const area = calcularAreaCm2(mat.ancho_cm || mat.ancho, mat.alto_cm || mat.alto, mat.medidas);
    const costoPlaca = Number(mat.costo_placa ?? mat.costo ?? 0) || 0;
    return area > 0 ? (costoPlaca / area) * 2 : 0;
}

/* ==================== ESPACIO 1: INVENTARIO EN TICKET ==================== */
function agregarFilaInventarioTicket(item = {}) {
    if (!Array.isArray(window.inventarioTicketActual)) {
        window.inventarioTicketActual = [];
    }
    const prodId = item.producto_id || (inventarioCache[0]?.id ?? "");
    const prod = (inventarioCache || []).find((p) => String(p.id) === String(prodId));
    window.inventarioTicketActual.push({
        uid: item.uid || generarUuid(),
        producto_id: prodId,
        cantidad: Number(item.cantidad ?? 1) || 1,
        precio_unitario: Number(item.precio_unitario ?? prod?.precio ?? 0) || 0,
        precio_estimado: Boolean(prod?.precio_es_estimado),
        costo_unit_estimado: prod?.precio_es_estimado ? Number(prod.costo) || 0 : null,
    });
    renderizarInventarioTicket();
}

function eliminarFilaInventarioTicket(uid) {
    window.inventarioTicketActual = (window.inventarioTicketActual || []).filter((i) => i.uid !== uid);
    renderizarInventarioTicket();
}

function actualizarCampoInventarioTicket(uid, campo, valor) {
    const fila = (window.inventarioTicketActual || []).find((i) => i.uid === uid);
    if (!fila) return;
    if (campo === "producto_id") {
        fila.producto_id = valor;
        const prod = (inventarioCache || []).find((p) => String(p.id) === String(valor));
        if (prod) {
            fila.precio_unitario = Number(prod.precio) || 0;
            fila.precio_estimado = Boolean(prod.precio_es_estimado);
            fila.costo_unit_estimado = prod.precio_es_estimado ? Number(prod.costo) || 0 : null;
        }
    } else {
        fila[campo] = parseFloat(valor) || 0;
    }
    renderizarInventarioTicket();
}

function renderizarInventarioTicket() {
    const cont = document.getElementById("contenedor-inventario-ticket");
    if (!cont) return;

    const lista = window.inventarioTicketActual || [];
    if (!lista.length) {
        cont.innerHTML = `<p class="texto-suave">Sin productos terminados de stock/inventario agregados.</p>`;
        recalcularTotalesTicket();
        return;
    }

    cont.innerHTML = lista
    .map((fila) => {
        const opciones = (inventarioCache || [])
        .map((p) => {
            const sel = String(p.id) === String(fila.producto_id) ? "selected" : "";
            return `<option value="${escaparHtml(p.id)}" ${sel}>${escaparHtml(p.nombre || p.codigo || "Producto")} (Stock: ${p.stock ?? 0} ${escaparHtml(p.unidad || "pieza")} · ${formatearMoneda(p.precio || 0)}${p.precio_es_estimado ? " · ⚠ costo estimado" : ""})</option>`;
        })
        .join("");
        const subtotal = (Number(fila.cantidad) || 1) * (Number(fila.precio_unitario) || 0);

        return `
        <div class="fila-form" data-uid="${escaparHtml(fila.uid)}">
        <div>
        <label>Producto en stock</label>
        <select onchange="actualizarCampoInventarioTicket('${escaparHtml(fila.uid)}', 'producto_id', this.value)">
        ${opciones}
        </select>
        </div>
        <div>
        <label>Cantidad</label>
        <input type="number" step="1" min="1" value="${fila.cantidad}" onchange="actualizarCampoInventarioTicket('${escaparHtml(fila.uid)}', 'cantidad', this.value)" />
        </div>
        <div>
        <label>Precio unitario ($)</label>
        <input type="number" step="0.01" min="0" value="${fila.precio_unitario}" onchange="actualizarCampoInventarioTicket('${escaparHtml(fila.uid)}', 'precio_unitario', this.value)" />
        </div>
        <div>
        <label>Subtotal (${formatearMoneda(subtotal)})</label>
        <button type="button" class="btn-rojo btn-sm" onclick="eliminarFilaInventarioTicket('${escaparHtml(fila.uid)}')">Quitar</button>
        </div>
        </div>
        `;
    })
    .join("");

    recalcularTotalesTicket();
}

/* ==================== MATERIALES DEL TICKET ==================== */
// Cada fila es un material del catálogo. Lo que se captura depende de su unidad:
// cm² → ancho × alto × piezas; L, cm, piezas… → cantidad por pieza × piezas.
// Si el material tiene precio estimado, la fila guarda ese costo para mostrar después
// la diferencia (costo extra) cuando se registre el precio real en Compras.

// Un material creado con "Otro" tiene primero un id temporal; al subirse recibe el definitivo.
function idMaterialReal(id) {
    if (typeof esIdLocal === "function" && esIdLocal(id) && typeof leerMapaIds === "function") {
        const real = leerMapaIds()[id];
        if (real != null) return real;
    }
    return id;
}

function materialPorId(id) {
    const real = idMaterialReal(id);
    return (materialesCache || []).find((m) => String(m.id) === String(real)) || (materialesCache || []).find((m) => String(m.id) === String(id));
}

function proveedoresDeMaterial(mat) {
    if (!mat) return [];
    const nombres = new Set();
    if (mat.proveedor) nombres.add(mat.proveedor);
    (proveedoresCache || []).forEach((p) => {
        if (String(p.material_id || "") === String(mat.id) || String(p.articulo || "").toLowerCase() === String(mat.nombre || "").toLowerCase()) {
            if (p.proveedor) nombres.add(p.proveedor);
        }
    });
    return [...nombres];
}

// Filtros de la sección: proveedor ↔ material se limitan entre sí.
function leerFiltrosMaterialTicket() {
    return {
        proveedor: (document.getElementById("tk-filtro-proveedor")?.value || "").trim(),
        texto: (document.getElementById("tk-filtro-material")?.value || "").trim().toLowerCase(),
    };
}

function materialesFiltradosTicket() {
    const f = leerFiltrosMaterialTicket();
    return (materialesCache || []).filter((m) => {
        if (f.texto && !`${m.nombre || ""} ${m.codigo || ""}`.toLowerCase().includes(f.texto)) return false;
        if (f.proveedor && !proveedoresDeMaterial(m).includes(f.proveedor)) return false;
        return true;
    });
}

function actualizarFiltrosMaterialTicket() {
    const sel = document.getElementById("tk-filtro-proveedor");
    if (!sel) return;
    const f = leerFiltrosMaterialTicket();
    const base = f.texto
        ? (materialesCache || []).filter((m) => `${m.nombre || ""} ${m.codigo || ""}`.toLowerCase().includes(f.texto))
        : materialesCache || [];
    const nombres = new Set();
    base.forEach((m) => proveedoresDeMaterial(m).forEach((p) => nombres.add(p)));
    if (!f.texto) (proveedoresCache || []).forEach((p) => p.proveedor && nombres.add(p.proveedor));
    const lista = [...nombres].sort((a, b) => a.localeCompare(b));
    sel.innerHTML = `<option value="">Todos los proveedores</option>` + lista.map((p) => `<option ${p === f.proveedor ? "selected" : ""}>${escaparHtml(p)}</option>`).join("");
    if (f.proveedor && !lista.includes(f.proveedor)) sel.value = "";
    const info = document.getElementById("tk-filtro-info");
    if (info) {
        const n = materialesFiltradosTicket().length;
        info.textContent = f.proveedor || f.texto ? `${n} material(es) coinciden` : "";
    }
}

function etiquetaMaterialOpcion(m) {
    const stock = esUnidadArea(m.unidad)
        ? `libre ${Number(m.area_disponible_cm2 ?? 0).toLocaleString("es-MX")} cm²`
        : `libre ${formatearCantidadUnidad(m.disponible ?? m.stock ?? 0, m.unidad)}`;
    if (m.en_catalogo === false) return `🛒 ${m.nombre || "Material"} · por comprar${m.precio_es_estimado ? " · ⚠ precio estimado" : ""}`;
    return `${m.nombre || m.codigo || "Material"} · ${stock}${m.precio_es_estimado ? " · ⚠ precio estimado" : ""}`;
}

// Acomodo (SVG) vigente de un material en este ticket.
function acomodoDeMaterial(mat) {
    if (!mat) return null;
    return (window.acomodosTicket || []).find((a) => String(a.material_id) === String(mat.id) && a.area_cm2 > 0) || null;
}

// Cuánto se usa en total, en la unidad del material.
function usoTotalFila(fila, mat = materialPorId(fila.material_id)) {
    const unidad = mat?.unidad || fila.unidad;
    // Con SVG de corte, la medida sale del archivo.
    const acomodo = esUnidadArea(unidad) && (fila.material_uso || "Nuevo") !== "Extra" && fila.usar_svg !== false ? acomodoDeMaterial(mat) : null;
    if (acomodo) return Number(acomodo.area_cm2) || 0;
    const cant = Number(fila.cantidad) || 0;
    const piezas = Number(fila.unidades_piezas) || 1;
    if (fila.modo_cobro === "paquete" && (fila.material_uso || "Nuevo") === "Nuevo") return presentacionMaterial(mat) * cant;
    if (esUnidadArea(unidad)) return calcularAreaCm2(fila.ancho_cm, fila.alto_cm) * cant * piezas;
    return cant * piezas;
}

function calcularCostoFilaMaterial(fila) {
    const uso = fila.material_uso || "Nuevo";
    if (uso === "Extra") return Number(fila.costo_manual) || 0;
    const mat = materialPorId(fila.material_id);
    if (!mat) return (Number(fila.costo_manual) || 0) * (Number(fila.cantidad) || 1);
    if (fila.modo_cobro === "paquete" && uso === "Nuevo") return (Number(mat.costo_placa) || 0) * (Number(fila.cantidad) || 1);
    if (esUnidadArea(mat.unidad)) return usoTotalFila(fila, mat) * obtenerCostoCm2Material(mat);
    const factor = Number(mat.factor_multiplicador) > 0 ? Number(mat.factor_multiplicador) : MULTIPLICADOR_COSTO_CM2;
    return usoTotalFila(fila, mat) * costoUnitarioMaterial(mat) * factor;
}

// Al elegir un material: se toma su unidad y, si su precio es estimado, se guarda ese costo.
function asignarMaterialAFila(fila, mat) {
    fila.material_id = mat ? mat.id : "";
    fila.nombre_personalizado = mat?.nombre || fila.nombre_personalizado || "";
    fila.unidad = mat?.unidad || "cm2";
    fila.precio_estimado = Boolean(mat?.precio_es_estimado);
    fila.costo_unit_estimado = mat?.precio_es_estimado ? costoUnitarioMaterial(mat) : null;
    if (!esUnidadArea(fila.unidad)) {
        fila.material_uso = "Nuevo";
        if (fila.modo_cobro !== "paquete") fila.modo_cobro = "unidad";
    }
}

function agregarFilaMaterialTicket(item = {}) {
    const candidatos = materialesFiltradosTicket();
    const mat = materialPorId(item.material_id) || candidatos[0] || null;
    if (!mat && !item.material_id) {
        alert("No hay materiales que coincidan. Usa «✨ Otro» para crear uno nuevo.");
        return;
    }
    const fila = {
        uid: item.uid || generarUuid(),
        origen: "Materiales",
        material_uso: item.material_uso || "Nuevo",
        modo_cobro: item.modo_cobro || "unidad",
        ancho_cm: Number(item.ancho_cm ?? 0) || 0,
        alto_cm: Number(item.alto_cm ?? 0) || 0,
        cantidad: Number(item.cantidad ?? 1) || 1,
        unidades_piezas: Number(item.unidades_piezas ?? 1) || 1,
        costo_manual: Number(item.costo_manual ?? 0) || 0,
    };
    asignarMaterialAFila(fila, mat);
    if (!mat) fila.material_id = item.material_id;
    window.materialesTicketActual.push(fila);
    renderizarMaterialesTicket();
}

function eliminarFilaMaterialTicket(uid) {
    window.materialesTicketActual = (window.materialesTicketActual || []).filter((m) => m.uid !== uid);
    renderizarMaterialesTicket();
}

function actualizarCampoMaterialTicket(uid, campo, valor) {
    const fila = (window.materialesTicketActual || []).find((m) => m.uid === uid);
    if (!fila) return;
    if (campo === "material_id") {
        asignarMaterialAFila(fila, materialPorId(valor));
    } else if (campo === "material_uso" || campo === "modo_cobro") {
        fila[campo] = valor;
    } else {
        fila[campo] = parseFloat(valor) || 0;
    }
    renderizarMaterialesTicket();
}

function actualizarAvisoPedaceriaTicket() {
    const avisoEl = document.getElementById("aviso-pedaceria-ticket");
    if (!avisoEl) return;
    const fila = (window.materialesTicketActual || []).find((f) => {
        const m = materialPorId(f.material_id);
        return m && (f.material_uso || "Nuevo") === "Nuevo" && esUnidadArea(m.unidad);
    });
    if (!fila) {
        avisoEl.textContent = "";
        return;
    }
    const compatible = buscarPedaceriaCompatible(fila.nombre_personalizado, fila.ancho_cm, fila.alto_cm);
    const areaReq = usoTotalFila(fila);
    avisoEl.textContent = compatible
        ? `Para ${areaReq.toFixed(1)} cm² sí hay pedacería disponible: "${compatible.nombre}" (${formatearMedidasCm(compatible.ancho_cm, compatible.alto_cm)}).`
        : `Área de trabajo: ${areaReq.toFixed(1)} cm². En TraceDraw, el panel › Corte › Elegir espacio recomienda la pedacería o placa más adecuada.`;
}

function celdaMedidaFila(fila, mat) {
    const u = escaparHtml(fila.uid);
    const unidad = mat?.unidad || fila.unidad;
    const uso = fila.material_uso || "Nuevo";
    if (uso === "Extra") return `<small class="texto-suave">Costo manual</small>`;
    const acomodo = esUnidadArea(unidad) ? acomodoDeMaterial(mat) : null;
    const casilla = acomodo
        ? `<label class="casilla-rol" title="Desmarca para escribir la medida a mano"><input type="checkbox" ${fila.usar_svg !== false ? "checked" : ""} onchange="usarMedidaSvg('${u}', this.checked)" /> Usar medida del SVG</label>`
        : "";
    if (acomodo && fila.usar_svg !== false) {
        return `<strong>Según el SVG</strong><div><small class="texto-suave">${acomodo.piezas || "?"} pieza(s) · ${Number(acomodo.area_cm2).toLocaleString("es-MX")} cm²</small></div>${casilla}`;
    }
    if (acomodo) {
        return celdaMedidaManual(fila, mat, unidad, uso, u) + casilla;
    }
    return celdaMedidaManual(fila, mat, unidad, uso, u);
}

function usarMedidaSvg(uid, usar) {
    const fila = (window.materialesTicketActual || []).find((m) => m.uid === uid);
    if (!fila) return;
    fila.usar_svg = usar;
    renderizarMaterialesTicket();
}

function celdaMedidaManual(fila, mat, unidad, uso, u) {
    if (fila.modo_cobro === "paquete" && uso === "Nuevo") {
        return `<div class="uso-fila"><input type="number" step="1" min="1" value="${fila.cantidad}" onchange="actualizarCampoMaterialTicket('${u}', 'cantidad', this.value)" /> <span>presentación(es)</span></div>`;
    }
    if (esUnidadArea(unidad)) {
        return `
        <div class="uso-fila">
          <input type="number" step="0.01" min="0" placeholder="Ancho" value="${fila.ancho_cm}" onchange="actualizarCampoMaterialTicket('${u}', 'ancho_cm', this.value)" title="Ancho de la pieza (cm)" />
          <span>×</span>
          <input type="number" step="0.01" min="0" placeholder="Alto" value="${fila.alto_cm}" onchange="actualizarCampoMaterialTicket('${u}', 'alto_cm', this.value)" title="Alto de la pieza (cm)" />
          <span>cm ×</span>
          <input type="number" step="1" min="1" value="${fila.unidades_piezas || 1}" onchange="actualizarCampoMaterialTicket('${u}', 'unidades_piezas', this.value)" title="Piezas" />
          <span>pzas</span>
        </div>`;
    }
    const paso = ["pieza"].includes(unidad) ? "1" : "0.001";
    return `
    <div class="uso-fila">
      <input type="number" step="${paso}" min="0" value="${fila.cantidad}" onchange="actualizarCampoMaterialTicket('${u}', 'cantidad', this.value)" title="Cantidad por pieza" />
      <span>${escaparHtml(unidad)} ×</span>
      <input type="number" step="1" min="1" value="${fila.unidades_piezas || 1}" onchange="actualizarCampoMaterialTicket('${u}', 'unidades_piezas', this.value)" title="Piezas" />
      <span>pzas</span>
    </div>`;
}

/* ---------- Corte: espacio (placa nueva o pedacería) → TraceDraw → SVG acomodado ---------- */
window.acomodosTicket = window.acomodosTicket || [];

function ticketGuardadoId() {
    const id = window.ticketIdActual;
    return id && !String(id).startsWith("local") ? id : null;
}

async function cargarAcomodosTicket() {
    const id = ticketGuardadoId();
    window.acomodosTicket = [];
    if (!id || !estaEnLinea()) return;
    try {
        const res = await apiFetch(`/tickets/${id}/acomodos`);
        if (res.ok) window.acomodosTicket = await res.json();
    } catch (_) {}
    renderizarMaterialesTicket();
}

function celdaCorteFila(fila, mat) {
    const u = escaparHtml(fila.uid);
    if (!mat || !esUnidadArea(mat.unidad) || (fila.material_uso || "Nuevo") === "Extra") {
        return `<small class="texto-suave">Sin SVG: otro proceso</small>`;
    }
    const acomodo = (window.acomodosTicket || []).find((a) => String(a.material_id) === String(mat.id));
    if (acomodo) {
        if (acomodo.estado === "cortado") {
            return `<span class="badge verde">✂ Cortado</span><div><small class="texto-suave">${escaparHtml(acomodo.maquina || "")} · ${acomodo.minutos_laser ?? "?"} min</small></div>`;
        }
        if (acomodo.estado === "confirmado") {
            return `<span class="badge azul">✓ SVG listo · por cortar</span>
                <div><button type="button" class="btn-secundario btn-sm" onclick="abrirAcomodo(${acomodo.id})">Ver</button></div>`;
        }
        return `<span class="badge amarillo">⚠ Revisar acomodo</span>
            <div><button type="button" class="btn-amarillo btn-sm" onclick="abrirAcomodo(${acomodo.id})">Revisar</button></div>`;
    }
    if (!ticketGuardadoId()) return `<small class="texto-suave">Guarda el ticket para pasarlo a TraceDraw</small>`;
    return `<small class="texto-suave">En TraceDraw: panel › Corte con folio ${escaparHtml(window.ticketFolioActual || "")}</small>`;
}

function renderizarMaterialesTicket() {
    const tbody = document.getElementById("contenedor-materiales-ticket");
    if (!tbody) return;
    actualizarFiltrosMaterialTicket();

    const lista = window.materialesTicketActual || [];
    lista.forEach((f) => (f.material_id = idMaterialReal(f.material_id)));
    if (!lista.length) {
        tbody.innerHTML = `<tr><td colspan="8" class="texto-suave">Sin materiales. Elige proveedor o busca y usa «➕ Agregar material», o «✨ Otro» si no existe.</td></tr>`;
        actualizarAvisoPedaceriaTicket();
        recalcularTotalesTicket();
        return;
    }
    const filtrados = materialesFiltradosTicket();

    tbody.innerHTML = lista
        .map((fila) => {
            const u = escaparHtml(fila.uid);
            const mat = materialPorId(fila.material_id);
            const unidad = mat?.unidad || fila.unidad || "cm2";
            const esArea = esUnidadArea(unidad);
            const uso = fila.material_uso || "Nuevo";
            const opciones = [...filtrados];
            if (mat && !opciones.includes(mat)) opciones.unshift(mat);
            const opcionesHtml =
                (mat ? "" : `<option value="${escaparHtml(fila.material_id)}" selected>${escaparHtml(fila.nombre_personalizado || "Material")}</option>`) +
                opciones.map((m) => `<option value="${escaparHtml(m.id)}" ${String(m.id) === String(fila.material_id) ? "selected" : ""}>${escaparHtml(etiquetaMaterialOpcion(m))}</option>`).join("");

            const selectUso = esArea
                ? `<select onchange="actualizarCampoMaterialTicket('${u}', 'material_uso', this.value)">
                     <option value="Nuevo" ${uso === "Nuevo" ? "selected" : ""}>Nuevo</option>
                     <option value="Pedaceria" ${uso === "Pedaceria" ? "selected" : ""}>Pedacería</option>
                     <option value="Extra" ${uso === "Extra" ? "selected" : ""}>Extra (costo manual)</option>
                   </select>`
                : "";
            const selectCobro = uso === "Nuevo"
                ? `<select onchange="actualizarCampoMaterialTicket('${u}', 'modo_cobro', this.value)" style="margin-top:4px;">
                     <option value="unidad" ${fila.modo_cobro !== "paquete" ? "selected" : ""}>${esArea ? "Por medida" : "Por cantidad"}</option>
                     <option value="paquete" ${fila.modo_cobro === "paquete" ? "selected" : ""}>${esArea ? "Placa completa" : "Presentación completa"}</option>
                   </select>`
                : "";
            const costo = calcularCostoFilaMaterial(fila);
            const celdaCosto = uso === "Extra"
                ? `<input type="number" step="0.01" min="0" value="${fila.costo_manual}" onchange="actualizarCampoMaterialTicket('${u}', 'costo_manual', this.value)" />`
                : `<strong>${formatearMoneda(costo)}</strong>`;
            const provs = proveedoresDeMaterial(mat);
            const celdaProveedor = mat
                ? `${provs.length ? escaparHtml(provs.join(", ")) : `<span class="badge amarillo">Sin proveedor</span>`}
                   ${mat.precio_es_estimado ? `<div><span class="badge badge-pendiente-precio">Precio estimado</span></div>` : ""}
                   ${mat.lugar ? `<div><small class="texto-suave">${escaparHtml(mat.lugar)}</small></div>` : ""}`
                : `<span class="badge amarillo">No está en el catálogo</span>`;

            return `
            <tr data-uid="${u}">
              <td data-label="Material"><select onchange="actualizarCampoMaterialTicket('${u}', 'material_id', this.value)">${opcionesHtml}</select></td>
              <td data-label="Uso">${selectUso}${selectCobro}</td>
              <td data-label="Medida / cantidad">${celdaMedidaFila(fila, mat)}</td>
              <td data-label="Total usado">${uso === "Extra" ? "-" : escaparHtml(formatearCantidadUnidad(usoTotalFila(fila, mat), unidad))}</td>
              <td data-label="Costo ($)">${celdaCosto}</td>
              <td data-label="Proveedor">${celdaProveedor}</td>
              <td data-label="Corte (SVG)">${celdaCorteFila(fila, mat)}</td>
              <td data-label=""><button type="button" class="btn-rojo btn-sm" title="Quitar" onclick="eliminarFilaMaterialTicket('${u}')">🗑</button></td>
            </tr>`;
        })
        .join("");

    actualizarAvisoPedaceriaTicket();
    recalcularTotalesTicket();
}

// Precios que faltan y costo extra con lo que hay ahora en el modal.
function revisarCostosTicketLocal() {
    const pendientes = [];
    let extra = 0;
    (window.materialesTicketActual || []).forEach((fila) => {
        if ((fila.material_uso || "Nuevo") === "Extra") return;
        const mat = materialPorId(fila.material_id);
        if (!mat) return pendientes.push(fila.nombre_personalizado || "Material");
        if (mat.precio_es_estimado) return pendientes.push(mat.nombre);
        if (fila.precio_estimado && fila.costo_unit_estimado != null) {
            extra += usoTotalFila(fila, mat) * (costoUnitarioMaterial(mat) - Number(fila.costo_unit_estimado));
        }
    });
    (window.inventarioTicketActual || []).forEach((item) => {
        const prod = (inventarioCache || []).find((p) => String(p.id) === String(item.producto_id));
        if (!prod) return;
        if (prod.precio_es_estimado) return pendientes.push(prod.nombre);
        if (item.precio_estimado && item.costo_unit_estimado != null) {
            extra += (Number(item.cantidad) || 1) * ((Number(prod.costo) || 0) - Number(item.costo_unit_estimado));
        }
    });
    return { pendientes: [...new Set(pendientes)], extra: Math.round(extra * 100) / 100 };
}

function recalcularTotalesTicket() {
    let areaTotal = 0;
    let costoMaterialTotal = 0;
    (window.materialesTicketActual || []).forEach((fila) => {
        const mat = materialPorId(fila.material_id);
        if (esUnidadArea(mat?.unidad || fila.unidad) && (fila.material_uso || "Nuevo") !== "Extra") areaTotal += usoTotalFila(fila, mat);
        costoMaterialTotal += calcularCostoFilaMaterial(fila);
    });
    let subtotalInventario = 0;
    (window.inventarioTicketActual || []).forEach((item) => {
        subtotalInventario += (Number(item.cantidad) || 1) * (Number(item.precio_unitario) || 0);
    });
    // Corte + Diseño + Mano de obra: lo que cuesta hacer el trabajo (cada uno por separado en el Balance).
    const manoObra = ["tk-costo-corte", "tk-costo-diseno", "tk-mano-obra"]
        .reduce((s, id) => s + (parseFloat(document.getElementById(id)?.value) || 0), 0);

    const inputArea = document.getElementById("tk-area-total");
    const inputCostoMat = document.getElementById("tk-costo-material");
    if (inputArea) inputArea.value = `${areaTotal.toFixed(1)} cm²`;
    if (inputCostoMat) inputCostoMat.value = formatearMoneda(costoMaterialTotal + subtotalInventario + manoObra);

    const total = parseFloat(document.getElementById("tk-total")?.value) || 0;
    const anticipo = parseFloat(document.getElementById("tk-anticipo")?.value) || 0;
    const pagado = parseFloat(document.getElementById("tk-monto-pagado")?.value) || 0;
    const abonado = Math.max(anticipo, pagado);
    const resto = Math.max(0, total - abonado);
    const inputSaldo = document.getElementById("tk-saldo");
    if (inputSaldo) inputSaldo.value = formatearMoneda(resto);

    const { pendientes, extra } = revisarCostosTicketLocal();
    const resumen = document.getElementById("tk-resumen-cobro");
    if (resumen) {
        resumen.innerHTML = `
          <div><small>Total cobrado</small><strong>${formatearMoneda(total)}</strong></div>
          <div><small>Pagado</small><strong>${formatearMoneda(abonado)}</strong></div>
          <div><small>Resto a pagar</small><strong>${formatearMoneda(resto)}</strong></div>
          <div><small>Costo extra de material</small><strong>${pendientes.length ? `<span class="badge badge-pendiente-precio">Pendiente</span>` : htmlCostoExtra(extra)}</strong></div>`;
    }
    const aviso = document.getElementById("tk-aviso-precios");
    if (aviso) {
        aviso.classList.toggle("oculto", !pendientes.length);
        aviso.innerHTML = pendientes.length
            ? `⚠️ Precio estimado en: <strong>${escaparHtml(pendientes.join(", "))}</strong>. El ticket no podrá pasar a Listo ni Entregado hasta registrar el precio real al comprarlo (Compras → Editar).`
            : "";
    }
}

/* ==================== MODAL "OTRO" (MATERIAL NUEVO DESDE EL TICKET) ==================== */
function abrirModalOtroTicket() {
    document.getElementById("form-otro-ticket")?.reset();
    const sel = document.getElementById("otro-unidad");
    if (sel) sel.innerHTML = opcionesUnidadHtml("cm2");
    const buscado = document.getElementById("tk-filtro-material")?.value || "";
    const art = document.getElementById("otro-articulo");
    if (art && buscado) art.value = buscado;
    const prov = document.getElementById("otro-proveedor");
    if (prov) prov.value = document.getElementById("tk-filtro-proveedor")?.value || "";
    actualizarCamposOtroTicket();
    abrirModal("modal-otro-ticket");
}

function actualizarCamposOtroTicket() {
    const unidad = document.getElementById("otro-unidad")?.value || "cm2";
    const esArea = esUnidadArea(unidad);
    document.getElementById("otro-bloque-medidas")?.classList.toggle("oculto", !esArea);
    document.getElementById("otro-bloque-contenido")?.classList.toggle("oculto", esArea);
    const et = document.getElementById("otro-etiqueta-contenido");
    if (et) et.textContent = `Cuánto trae una presentación (${unidad})`;
    const precio = parseFloat(document.getElementById("otro-precio")?.value) || 0;
    const chk = document.getElementById("otro-precio-estimado");
    if (chk && precio <= 0) chk.checked = true;
}

// Material nuevo: no se tiene, así que va a Compras (pendiente, urgente, ligado al ticket) y a Proveedores.
// En Materiales aparece hasta que se marque como comprado; lo que use este ticket queda apartado para él.
async function guardarOtroDesdeTicket(e) {
    e.preventDefault();
    const val = (id) => (document.getElementById(id)?.value || "").trim();
    const articulo = val("otro-articulo");
    if (!articulo) return;
    const unidad = val("otro-unidad") || "cm2";
    const esArea = esUnidadArea(unidad);
    const precio = parseFloat(val("otro-precio")) || 0;
    const estimado = Boolean(document.getElementById("otro-precio-estimado")?.checked) || precio <= 0;
    const ticketId = window.ticketIdActual && !String(window.ticketIdActual).startsWith("local-") ? window.ticketIdActual : null;
    const idLocal = `mat-${Date.now()}`;
    const compra = {
        articulo,
        unidad: esArea ? "placa" : unidad,
        ancho_cm: esArea ? parseFloat(val("otro-ancho")) || 0 : 0,
        alto_cm: esArea ? parseFloat(val("otro-alto")) || 0 : 0,
        contenido: esArea ? null : parseFloat(val("otro-contenido")) || 1,
        cantidad: 1,
        precio_unitario: precio,
        costo_estimado: precio,
        precio_es_estimado: estimado,
        proveedor: val("otro-proveedor"),
        telefono: val("otro-telefono"),
        lugar: val("otro-lugar"),
        link: val("otro-link"),
        estado: "pendiente",
        prioridad: "urgente",
        motivo_compra: "nuevo",
        ticket_id: ticketId,
        _material_local: idLocal,
    };

    let materialId = null;
    if (estaEnLinea()) {
        try {
            const res = await apiFetch("/compras", { method: "POST", body: JSON.stringify(compra) });
            if (!res.ok) return alert(await leerError(res));
            const datos = await res.json();
            materialId = datos.material_id;
            await Promise.allSettled([cargarMateriales(), cargarProveedores(), typeof cargarCompras === "function" ? cargarCompras() : null]);
        } catch (_) {}
    }
    if (materialId == null) {
        // Sin conexión: se usa un material temporal y la compra se sube después.
        materialId = idLocal;
        materialesCache.unshift(normalizarMaterial({
            id: idLocal, nombre: articulo, unidad: esArea ? "cm2" : unidad, ancho_cm: compra.ancho_cm, alto_cm: compra.alto_cm,
            contenido: compra.contenido, costo_placa: precio, precio_es_estimado: estimado, proveedor: compra.proveedor, en_catalogo: false, stock: 0,
        }));
        guardarCacheLocal("materiales", materialesCache);
        encolarOperacionOffline({ endpoint: "/compras", method: "POST", body: compra, descripcion: `Material nuevo por comprar: ${articulo}` });
    }
    mostrarAvisoSistema("Agregado a Compras", `«${articulo}» quedó en Compras y en Proveedores. Aparecerá en Materiales cuando se marque como comprado.`);
    agregarFilaMaterialTicket({ material_id: materialId, cantidad: 1, unidades_piezas: 1 });
    cerrarModal("modal-otro-ticket");
}

/* ==================== VALIDACIÓN Y DISPARO A COMPRAS ==================== */
function procesarRequerimientosCompraTicket(ticketObj) {
    // Las compras urgentes ahora las crea el servidor al reservar el material del pedido
    // (cuando hay anticipo o el ticket pasa a Diseño/Corte/Corrección y el material no alcanza).
    // Aquí ya no se generan para no duplicarlas.
    return ticketObj;
}

function validarAvanceEstadoTicket(payload) {
    // No se cierra un ticket sin los precios reales de todo lo que usa (el servidor también lo revisa).
    const estadoProd = payload.estado_produccion || "pendiente";
    if (!ESTADOS_BLOQUEADOS_SIN_COMPRA.has(estadoProd)) return "";
    const { pendientes } = revisarCostosTicketLocal();
    if (!pendientes.length) return "";
    return `No se puede pasar a "${formatearEstado(estadoProd)}" todavía: faltan los precios reales de ${pendientes.join(", ")}. Regístralos al comprar (Compras → Editar).`;
}

function actualizarAvisoBloqueoEnModal() {
    const box = document.getElementById("alerta-bloqueo-compras-ticket");
    if (!box) return;
    const payload = construirPayloadTicket();
    const msg = validarAvanceEstadoTicket(payload);
    if (msg) {
        box.classList.remove("oculto");
        box.innerHTML = `<strong>⚠️ Bloqueo de estado:</strong> ${escaparHtml(msg)}`;
    } else {
        box.classList.add("oculto");
        box.innerHTML = "";
    }
}

/* ==================== MODAL Y GUARDADO DE TICKET ==================== */
function ocultarConfirmacionTicket() {
    pendienteGuardarTicket = null;
    document.getElementById("confirmacion-guardado-box")?.classList.add("oculto");
}

function abrirModalTicket(ticketId = null) {
    ocultarConfirmacionTicket();
    limpiarImagenesReferencia();
    const inputDisenos = document.getElementById("tk-archivos");
    if (inputDisenos) inputDisenos.value = "";

    const form = document.getElementById("form-ticket");
    form?.reset();

    const tk = ticketId ? (ticketsCache || []).find((t) => String(t.id) === String(ticketId)) : null;
    window.ticketIdActual = tk ? tk.id : null;
    window.ticketFolioActual = tk ? tk.folio : "";

    document.getElementById("titulo-modal-ticket").textContent = tk
    ? `Editar Ticket ${tk.folio || `#${tk.id}`}`
    : "Nuevo Ticket de Corte / Pedido";
    document.getElementById("tk-id").value = tk ? tk.id : "";
    document.getElementById("tk-cliente").value = tk?.cliente || "";
    document.getElementById("tk-telefono").value = tk?.telefono || "";
    document.getElementById("tk-descripcion").value = tk?.descripcion || "";
    document.getElementById("tk-lugar").value = tk?.lugar || "";
    document.getElementById("tk-link").value = tk?.link || "";
    document.getElementById("tk-fecha-tentativa").value = tk?.fecha_tentativa
    ? String(tk.fecha_tentativa).slice(0, 10)
    : "";
    document.getElementById("tk-fecha-evento").value = tk?.fecha_evento
    ? String(tk.fecha_evento).slice(0, 10)
    : "";
    document.getElementById("tk-estado-produccion").value = tk?.estado_produccion || "pendiente";
    document.getElementById("tk-estado-pago").value = tk?.estado_pago || "pendiente_pago";
    document.getElementById("tk-disenador").value = tk?.disenador || "";
    document.getElementById("tk-operador").value = tk?.operador || "";
    document.getElementById("tk-costo-corte").value = tk?.costo_corte ?? 0;
    document.getElementById("tk-costo-diseno").value = tk?.costo_diseno ?? 0;
    document.getElementById("tk-mano-obra").value = tk?.mano_obra ?? 0;
    document.getElementById("tk-total").value = tk?.total ?? 0;
    document.getElementById("tk-anticipo").value = tk?.anticipo ?? 0;
    document.getElementById("tk-monto-pagado").value = tk?.monto_pagado ?? tk?.anticipo ?? 0;
    document.getElementById("tk-notas").value = tk?.notas || "";

    pintarDisenosTicket(tk);
    if (tk) cargarImagenesReferenciaTicket(tk);

    // Filas viejas con origen "Inventario" pasan a la sección de productos.
    const filasViejas = tk?.materiales || [];
    window.inventarioTicketActual = [
        ...(tk?.inventario_items || []),
        ...filasViejas.filter((m) => m.origen === "Inventario").map((m) => ({ producto_id: m.material_id, cantidad: m.cantidad })),
    ].map((i) => ({
        ...i,
        uid: generarUuid(),
        producto_id: i.producto_id || i.id || (inventarioCache[0]?.id ?? ""),
        cantidad: Number(i.cantidad ?? 1) || 1,
        precio_unitario: Number(i.precio_unitario ?? i.precio ?? 0) || 0,
    }));

    window.materialesTicketActual = filasViejas
        .filter((m) => m.origen !== "Inventario")
        .map((m) => ({
            ...m,
            uid: generarUuid(),
            origen: "Materiales",
            material_id: m.material_id || m.id || "",
            material_uso: m.material_uso || "Nuevo",
            modo_cobro: m.modo_cobro || "unidad",
            ancho_cm: Number(m.ancho_cm ?? m.ancho ?? 0) || 0,
            alto_cm: Number(m.alto_cm ?? m.alto ?? 0) || 0,
            cantidad: Number(m.cantidad ?? 1) || 1,
            unidades_piezas: Number(m.unidades_piezas ?? m.piezas ?? 1) || 1,
            costo_manual: Number(m.costo_manual ?? m.costo_parcial ?? 0) || 0,
        }));
    window.acomodosTicket = [];
    cargarAcomodosTicket();
    const fProv = document.getElementById("tk-filtro-proveedor");
    const fMat = document.getElementById("tk-filtro-material");
    if (fProv) fProv.value = "";
    if (fMat) fMat.value = "";

    renderizarInventarioTicket();
    renderizarMaterialesTicket();
    actualizarAvisoBloqueoEnModal();
    abrirModal("modal-ticket");
}

function construirPayloadTicket() {
    const total = parseFloat(document.getElementById("tk-total")?.value) || 0;
    const anticipo = parseFloat(document.getElementById("tk-anticipo")?.value) || 0;
    const montoPagado = parseFloat(document.getElementById("tk-monto-pagado")?.value) || 0;
    const abonado = Math.max(anticipo, montoPagado);
    const existente = (ticketsCache || []).find(
        (t) => String(t.id) === String(document.getElementById("tk-id")?.value || "")
    );

    return {
        id: document.getElementById("tk-id")?.value || null,
        folio: existente?.folio || null,
        cliente: (document.getElementById("tk-cliente")?.value || "").trim(),
        telefono: (document.getElementById("tk-telefono")?.value || "").trim(),
        fecha_tentativa: document.getElementById("tk-fecha-tentativa")?.value || null,
        fecha_evento: document.getElementById("tk-fecha-evento")?.value || null,
        descripcion: (document.getElementById("tk-descripcion")?.value || "").trim(),
        lugar: (document.getElementById("tk-lugar")?.value || "").trim(),
        link: (document.getElementById("tk-link")?.value || "").trim(),
        estado_produccion: document.getElementById("tk-estado-produccion")?.value || "pendiente",
        estado_pago: document.getElementById("tk-estado-pago")?.value || "pendiente_pago",
        disenador: (document.getElementById("tk-disenador")?.value || "").trim(),
        operador: (document.getElementById("tk-operador")?.value || "").trim(),
        costo_corte: parseFloat(document.getElementById("tk-costo-corte")?.value) || 0,
        costo_diseno: parseFloat(document.getElementById("tk-costo-diseno")?.value) || 0,
        mano_obra: parseFloat(document.getElementById("tk-mano-obra")?.value) || 0,
        total,
        anticipo,
        monto_pagado: abonado,
        saldo: Math.max(0, total - abonado),
        notas: (document.getElementById("tk-notas")?.value || "").trim(),
        inventario_items: (window.inventarioTicketActual || []).map(({ uid, ...rest }) => rest),
        materiales: (window.materialesTicketActual || []).map(({ uid, ...rest }) => ({
            ...rest,
            segun_svg: Boolean(acomodoDeMaterial(materialPorId(rest.material_id))) && (rest.material_uso || "Nuevo") !== "Extra" && rest.usar_svg !== false,
            material_id: idMaterialReal(rest.material_id),
            uso_total: Math.round(usoTotalFila(rest) * 1000) / 1000,
            costo_parcial: calcularCostoFilaMaterial(rest),
        })),
    };
}

function aplicarConsumoYPedaceriaAlGuardar(payload) {
    // La pedacería real se registra al cerrar el corte (regiones cian y piezas sueltas),
    // con su forma y medida exactas. Guardar el ticket ya no crea retazos estimados.
    return (payload.materiales || [])
        .filter((fila) => (fila.material_uso || "Nuevo") === "Pedaceria")
        .map((fila) => fila.nombre_personalizado || "Pedacería");
}

async function ejecutarGuardadoTicket(payload) {
    const motivoBloqueo = validarAvanceEstadoTicket(payload);
    if (motivoBloqueo) {
        alert(motivoBloqueo);
        return;
    }

    const esEdicion = Boolean(payload.id) && !String(payload.id).startsWith("local-");
    const endpoint = esEdicion ? `/tickets/${payload.id}` : "/tickets";
    const method = esEdicion ? "PATCH" : "POST";

    let enviadoOnline = false;
    let idServidor = esEdicion ? payload.id : null;
    let datosServidor = null;
    if (estaEnLinea() && token) {
        try {
            const res = await apiFetch(endpoint, { method, body: JSON.stringify(payload) });
            if (res.ok) {
                enviadoOnline = true;
                const datos = await res.json().catch(() => null);
                if (datos && (datos.id ?? datos.ticket_id) != null) idServidor = datos.id ?? datos.ticket_id;
                datosServidor = datos;
            } else if (res.status >= 400 && res.status < 500) {
                // El servidor rechazó el cambio (por ejemplo, faltan precios reales o cerrar el corte).
                const mensaje = await leerError(res);
                const pendiente = mensaje.match(/acomodo #(\d+)/);
                if (pendiente && confirm(`${mensaje}\n\n¿Abrir ahora el cierre del corte?`)) {
                    abrirAcomodo(Number(pendiente[1]), true);
                } else if (!pendiente) {
                    alert(mensaje);
                }
                return;
            }
        } catch (_) {
            enviadoOnline = false;
        }
    }

    const registroLocal = datosServidor ? normalizarTicket(datosServidor) : normalizarTicket({
        ...payload,
        id: idServidor || payload.id || `local-${Date.now()}`,
                                           folio: payload.folio || `LOC-${String(Date.now()).slice(-5)}`,
    });

    const pedacerias = aplicarConsumoYPedaceriaAlGuardar(registroLocal);
    registroLocal.hubo_pedaceria = pedacerias.length > 0;
    registroLocal.detalle_pedaceria = pedacerias.join(", ");

    procesarRequerimientosCompraTicket(registroLocal);

    if (!enviadoOnline) {
        const idx = ticketsCache.findIndex((t) => String(t.id) === String(registroLocal.id));
        if (idx >= 0) ticketsCache[idx] = registroLocal;
        else ticketsCache.unshift(registroLocal);

        guardarCacheLocal("tickets", ticketsCache);
        encolarOperacionOffline({
            endpoint,
            method,
            body: registroLocal,
            descripcion: `${esEdicion ? "Actualizar" : "Crear"} ticket ${registroLocal.folio} (${registroLocal.cliente})`,
        });
    } else {
        const idx = ticketsCache.findIndex((t) => String(t.id) === String(registroLocal.id));
        if (idx >= 0) ticketsCache[idx] = registroLocal;
        else ticketsCache.unshift(registroLocal);
        guardarCacheLocal("tickets", ticketsCache);
    }

    ocultarConfirmacionTicket();
    // Imágenes de referencia y archivos de diseño: se suben aparte, ya con el id del ticket.
    await sincronizarImagenesReferencia(registroLocal.id);
    await subirArchivosDisenoTicket(registroLocal.id);
    limpiarImagenesReferencia();
    cerrarModal("modal-ticket");

    actualizarDatalistsGlobales();
    renderizarTickets();
    if (typeof renderizarMateriales === "function") renderizarMateriales();
    if (typeof renderizarCompras === "function") renderizarCompras();
    if (typeof renderizarNotificaciones === "function") renderizarNotificaciones();
}

function abrirModalCorreccion(ticketId) {
    const tk = (ticketsCache || []).find((t) => String(t.id) === String(ticketId));
    if (!tk) return;
    document.getElementById("corr-ticket-id").value = tk.id;
    document.getElementById("corr-motivo").value = "";
    abrirModal("modal-correccion");
}

async function eliminarTicket(ticketId) {
    const tk = (ticketsCache || []).find((t) => String(t.id) === String(ticketId));
    const folio = tk?.folio || `#${ticketId}`;
    if (!confirm(`¿Eliminar el ticket ${folio}?`)) return;

    ticketsCache = (ticketsCache || []).filter((t) => String(t.id) !== String(ticketId));
    guardarCacheLocal("tickets", ticketsCache);
    renderizarTickets();

    if (navigator.onLine && token && !String(ticketId).startsWith("local-")) {
        try {
            await apiFetch(`/tickets/${ticketId}`, { method: "DELETE" });
        } catch (_) {
            encolarOperacionOffline({
                endpoint: `/tickets/${ticketId}`,
                method: "DELETE",
                descripcion: `Eliminar ticket ${folio}`,
            });
        }
    } else if (!String(ticketId).startsWith("local-")) {
        encolarOperacionOffline({
            endpoint: `/tickets/${ticketId}`,
            method: "DELETE",
            descripcion: `Eliminar ticket ${folio}`,
        });
    }
}

let ticketComprobante = null;

async function abrirComprobanteTicket(ticketId) {
    const tk = (ticketsCache || []).find((t) => String(t.id) === String(ticketId));
    if (!tk) return;
    ticketComprobante = tk;
    abrirModal("modal-comprobante");
    await pintarVistaTicket(tk);
}

function inicializarTickets() {
    document.getElementById("btn-nuevo-ticket")?.addEventListener("click", () => abrirModalTicket(null));
    document.getElementById("btn-agregar-inventario-ticket")?.addEventListener("click", () => agregarFilaInventarioTicket());
    document.getElementById("btn-agregar-material-ticket")?.addEventListener("click", () => agregarFilaMaterialTicket());
    document.getElementById("btn-agregar-otro-ticket")?.addEventListener("click", abrirModalOtroTicket);
    document.getElementById("form-otro-ticket")?.addEventListener("submit", guardarOtroDesdeTicket);
    document.getElementById("otro-unidad")?.addEventListener("change", actualizarCamposOtroTicket);
    document.getElementById("otro-precio")?.addEventListener("input", () => {
        const chk = document.getElementById("otro-precio-estimado");
        if (chk && (parseFloat(document.getElementById("otro-precio").value) || 0) > 0 && chk.dataset.tocado !== "1") chk.checked = false;
    });
    document.getElementById("otro-precio-estimado")?.addEventListener("change", (e) => (e.target.dataset.tocado = "1"));
    document.getElementById("tk-filtro-proveedor")?.addEventListener("change", renderizarMaterialesTicket);
    document.getElementById("tk-filtro-material")?.addEventListener("input", renderizarMaterialesTicket);

    ["tk-costo-corte", "tk-costo-diseno", "tk-mano-obra", "tk-total", "tk-anticipo", "tk-monto-pagado"].forEach((id) => {
        document.getElementById(id)?.addEventListener("input", recalcularTotalesTicket);
    });

    ["tk-estado-produccion", "tk-estado-pago"].forEach((id) => {
        document.getElementById(id)?.addEventListener("change", actualizarAvisoBloqueoEnModal);
    });

    document.querySelectorAll(".filtros-estado .filtro-btn").forEach((btn) => {
        btn.addEventListener("click", () => {
            document.querySelectorAll(".filtros-estado .filtro-btn").forEach((b) => b.classList.remove("activo"));
            btn.classList.add("activo");
            filtroTickets = btn.dataset.filtro || "todos";
            const selEstado = document.getElementById("select-estado-ticket");
            if (selEstado) selEstado.value = filtroTickets;
            renderizarTickets();
        });
    });

    document.getElementById("select-estado-ticket")?.addEventListener("change", (e) => {
        filtroTickets = e.target.value || "todos";
        document.querySelectorAll(".filtros-estado .filtro-btn").forEach((b) => {
            b.classList.toggle("activo", b.dataset.filtro === filtroTickets);
        });
        renderizarTickets();
    });

    ["filtro-tk-cliente", "filtro-tk-descripcion", "filtro-tk-lugar"].forEach((id) => {
        document.getElementById(id)?.addEventListener("input", renderizarTickets);
    });

    document.getElementById("form-ticket")?.addEventListener("submit", (e) => {
        e.preventDefault();
        const payload = construirPayloadTicket();
        const motivoBloqueo = validarAvanceEstadoTicket(payload);
        if (motivoBloqueo) {
            actualizarAvisoBloqueoEnModal();
            alert(motivoBloqueo);
            return;
        }

        pendienteGuardarTicket = payload;
        const box = document.getElementById("confirmacion-guardado-box");
        const txt = document.getElementById("confirmacion-guardado-texto");
        if (box && txt) {
            txt.textContent = `¿Confirmas guardar el ticket para "${payload.cliente}" por ${formatearMoneda(payload.total)} (Falta por liquidar: ${formatearMoneda(payload.saldo)})?`;
            box.classList.remove("oculto");
        } else {
            ejecutarGuardadoTicket(payload);
        }
    });

    document.getElementById("btn-confirmar-guardar-ticket")?.addEventListener("click", async () => {
        if (pendienteGuardarTicket) {
            await ejecutarGuardadoTicket(pendienteGuardarTicket);
        }
    });

    document.getElementById("btn-cancelar-confirmacion-ticket")?.addEventListener("click", ocultarConfirmacionTicket);

    document.getElementById("form-correccion")?.addEventListener("submit", async (e) => {
        e.preventDefault();
        const id = document.getElementById("corr-ticket-id")?.value;
        const motivo = (document.getElementById("corr-motivo")?.value || "").trim();
        if (!id || !motivo) return;

        const tk = (ticketsCache || []).find((t) => String(t.id) === String(id));
        if (tk) {
            tk.estado_produccion = "correccion";
            tk.notas = `${tk.notas ? `${tk.notas}\n` : ""}[Corrección] ${motivo}`;
            procesarRequerimientosCompraTicket(tk);
            guardarCacheLocal("tickets", ticketsCache);
            renderizarTickets();
            if (typeof renderizarCompras === "function") renderizarCompras();
            if (typeof renderizarNotificaciones === "function") renderizarNotificaciones();
        }

        if (navigator.onLine && token && !String(id).startsWith("local-")) {
            try {
                await apiFetch(`/tickets/${id}/correcciones`, {
                    method: "POST",
                    body: JSON.stringify({ motivo }),
                });
                await cargarTickets();
            } catch (_) {
                encolarOperacionOffline({
                    endpoint: `/tickets/${id}/correcciones`,
                    method: "POST",
                    body: { motivo },
                    descripcion: `Corrección en ticket #${id}`,
                });
            }
        }

        cerrarModal("modal-correccion");
    });

    document.getElementById("btn-copiar-comprobante")?.addEventListener("click", async () => {
        const texto = document.getElementById("contenido-comprobante")?.innerText || "";
        try {
            await navigator.clipboard.writeText(texto);
        } catch (_) {}
    });

    document.getElementById("btn-imprimir-comprobante")?.addEventListener("click", () => {
        if (ticketComprobante) imprimirTicket(ticketComprobante);
    });

    inicializarImagenesReferencia();
}


// Diseños tentativos del ticket en el modal: guardar (descargar), reemplazar o eliminar cada uno.
function pintarDisenosTicket(tk) {
    const cont = document.getElementById("lista-archivos-actuales");
    if (!cont) return;
    const disenos = (tk?.archivos || []).filter((a) => String(a.etapa || a.tipo || "") === "tentativo" && a.id != null);
    if (!disenos.length) {
        cont.innerHTML = tk ? `<span class="texto-suave">Sin diseños tentativos. Súbelos aquí o desde TraceDraw (panel › Tentativo).</span>` : "";
        return;
    }
    const enLinea = estaEnLinea() && tk && !String(tk.id).startsWith("local-");
    cont.innerHTML = `<div class="lista-disenos">${disenos
        .sort((a, b) => (b.version || 0) - (a.version || 0) || String(a.extension).localeCompare(String(b.extension)))
        .map((a) => {
            const nombre = escaparHtml(a.nombre || "").replace(/'/g, "&#39;");
            return `<div class="fila-diseno">
              <span><span class="badge azul">v${a.version || "?"}</span> ${escaparHtml(a.nombre || "")}</span>
              <span style="display:flex; gap:6px;">
                <button type="button" class="btn-secundario btn-sm" title="Guardar en esta computadora" onclick="descargarArchivo(${a.id}, '${nombre}')" ${enLinea ? "" : "disabled"}>⬇ Guardar</button>
                <label class="btn-secundario btn-sm" style="cursor:pointer;" title="Sube otro archivo en lugar de este">↻ Reemplazar<input type="file" hidden onchange="reemplazarDisenoTicket(${a.id}, this.files)" ${enLinea ? "" : "disabled"} /></label>
                <button type="button" class="btn-rojo btn-sm" title="Eliminar" onclick="eliminarDisenoTicket(${a.id}, '${nombre}')" ${enLinea ? "" : "disabled"}>🗑 Eliminar</button>
              </span>
            </div>`;
        })
        .join("")}</div><small class="texto-suave">Producción y acomodos en 📁.</small>`;
}

async function refrescarDisenosTicket() {
    const id = window.ticketIdActual;
    if (id == null) return;
    try {
        const res = await apiFetch(`/tickets/${id}`);
        if (!res.ok) return;
        const tk = normalizarTicket(await res.json());
        const i = ticketsCache.findIndex((t) => String(t.id) === String(id));
        if (i >= 0) ticketsCache[i] = { ...ticketsCache[i], archivos: tk.archivos };
        pintarDisenosTicket(tk);
    } catch (_) {}
}

async function eliminarDisenoTicket(id, nombre) {
    if (!confirm(`¿Eliminar «${nombre}»?\nPasa a la carpeta archivos/_papelera por si lo necesitas.`)) return;
    try {
        const res = await apiFetch(`/archivos/${id}`, { method: "DELETE" });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
    } catch (err) {
        alert("No se pudo eliminar: " + err.message);
    }
    await refrescarDisenosTicket();
}

// Reemplazar: el archivo nuevo toma su lugar (como versión nueva) y el anterior va a la papelera.
async function reemplazarDisenoTicket(id, archivos) {
    const f = archivos?.[0];
    const ticketId = window.ticketIdActual;
    if (!f || ticketId == null) return;
    const fd = new FormData();
    fd.append("etapa", "tentativo");
    fd.append("archivos", f, f.name);
    try {
        const res = await apiFetch(`/tickets/${ticketId}/archivos`, { method: "POST", body: fd });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        await apiFetch(`/archivos/${id}`, { method: "DELETE" });
    } catch (err) {
        alert("No se pudo reemplazar: " + err.message);
    }
    await refrescarDisenosTicket();
}

// Archivos de diseño adjuntos desde el modal (se guardan como diseño tentativo del ticket).
async function subirArchivosDisenoTicket(ticketId) {
    const input = document.getElementById("tk-archivos");
    const archivos = Array.from(input?.files || []);
    if (archivos.length === 0 || ticketId == null) return;
    const fd = new FormData();
    fd.append("etapa", "tentativo");
    archivos.forEach((f) => fd.append("archivos", f, f.name));
    const endpoint = `/tickets/${ticketId}/archivos`;
    let subido = false;
    if (!String(ticketId).startsWith("local-") && estaEnLinea()) {
        try {
            const res = await apiFetch(endpoint, { method: "POST", body: fd });
            subido = res.ok;
        } catch (_) {}
    }
    if (!subido) encolarOperacionOffline({ endpoint, method: "POST", body: fd, descripcion: `Subir ${archivos.length} diseño(s) al ticket ${ticketId}` });
    if (input) input.value = "";
}
