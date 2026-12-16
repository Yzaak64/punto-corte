// Gestión de Compras / Faltantes, Balance General y Gastos (Negocio y Personal)

function inferirPrioridadCompra(item = {}) {
    if (item.prioridad === "urgente_pedido" || item.prioridad === "falta_stock") {
        return item.prioridad;
    }
    const origen = String(item.origen || item.motivo || "").toLowerCase();
    if (item.ticket_id || item.ticket_folio || origen.includes("ticket") || origen.includes("pedido") || origen.includes("urgente")) {
        return "urgente_pedido";
    }
    return "falta_stock";
}

function normalizarCompra(item = {}) {
    const { lugar, link } = extraerLugarYLink(item.lugar, item.link);
    const medidasParsed = parsearMedidasCm(item.medidas || item.dimensiones || "");
    const ancho_cm = Number(item.ancho_cm ?? item.ancho ?? medidasParsed.ancho ?? 0) || 0;
    const alto_cm = Number(item.alto_cm ?? item.alto ?? medidasParsed.alto ?? 0) || 0;
    const cantidad = Number(item.cantidad ?? 1) || 1;
    const es_paquete = Boolean(item.es_paquete);
    const precio_unitario = Number(item.precio_unitario ?? 0) || 0;
    const costo_estimado =
    item.costo_estimado != null && Number(item.costo_estimado) > 0
    ? Number(item.costo_estimado)
    : item.costo != null
    ? Number(item.costo) || 0
    : cantidad * precio_unitario;

    const estadoNormalizado =
    item.estado === "listo" || item.estado === "entregado" ? "comprado" : (item.estado || "pendiente");

    return {
        ...item,
        articulo: item.articulo || item.nombre || "",
        telefono: String(item.telefono || "").trim(),
        medidas: item.medidas || formatearMedidasCm(ancho_cm, alto_cm, ""),
        ancho_cm,
        alto_cm,
        cantidad,
        unidad: item.unidad || "pieza",
        es_paquete,
        precio_unitario,
        costo_estimado,
        proveedor: String(item.proveedor || "").trim(),
        prioridad: inferirPrioridadCompra(item),
        estado: estadoNormalizado,
        lugar,
        link,
        ticket_id: item.ticket_id || null,
        ticket_folio: item.ticket_folio || "",
        material_id: item.material_id || null,
        precio_es_estimado: Boolean(item.precio_es_estimado),
        contenido: item.contenido ?? null,
    };
}

// Lo que falta para poder marcarla como comprada (mismo criterio que el servidor).
function faltantesParaComprada(c) {
    const falta = [];
    if (!String(c.proveedor || "").trim()) falta.push("proveedor");
    if (!String(c.lugar || "").trim() && !String(c.link || "").trim()) falta.push("lugar o link");
    if (!(Number(c.precio_unitario) > 0) || c.precio_es_estimado) falta.push("precio real");
    return falta;
}

function normalizarGasto(g = {}) {
    const { lugar, link } = extraerLugarYLink(g.lugar, g.link);
    const tipoRaw = String(g.tipo || g.ambito || "negocio").toLowerCase();
    const tipo = tipoRaw.includes("personal") ? "personal" : "negocio";

    return {
        ...g,
        tipo,
        concepto: g.concepto || g.descripcion || "",
        categoria: g.categoria || "general",
        monto: Number(g.monto ?? g.total ?? 0) || 0,
        fecha: g.fecha || g.created_at || new Date().toISOString().slice(0, 10),
        estado: g.estado || "pagado",
        lugar,
        link,
    };
}

/* ==================== COMPRAS / FALTANTES ==================== */
async function cargarCompras() {
    try {
        if (navigator.onLine && token) {
            const res = await apiFetch("/compras");
            if (res.ok) {
                const data = await res.json();
                const lista = Array.isArray(data) ? data : data.compras || [];
                comprasCache = lista.map(normalizarCompra);
                guardarCacheLocal("compras", comprasCache);
            }
        }
    } catch (_) {
        if (!comprasCache.length) {
            comprasCache = cargarCacheLocal("compras", []).map(normalizarCompra);
        }
    }

    actualizarDatalistsGlobales();
    renderizarCompras();
}

function registrarCompraUrgenteDesdeTicket({
    articulo,
    cantidad = 1,
    unidad = "cm2",
    medidas = "",
    ancho_cm = 0,
    alto_cm = 0,
    proveedor = "",
    telefono = "",
    lugar = "",
    link = "",
    costo_estimado = 0,
    es_paquete = false,
    precio_unitario = 0,
    ticket_id = null,
    ticket_folio = "",
    material_id = null,
    prioridad = "urgente_pedido",
}) {
    const nombreLimpio = String(articulo || "").trim();
    if (!nombreLimpio) return null;

    const existente = (comprasCache || []).find(
        (c) =>
        c.estado !== "comprado" &&
        String(c.articulo || "").trim().toLowerCase() === nombreLimpio.toLowerCase() &&
        String(c.ticket_folio || "") === String(ticket_folio || "") &&
        String(c.ticket_id || "") === String(ticket_id || "")
    );

    if (existente) {
        existente.cantidad = Math.max(Number(existente.cantidad) || 0, Number(cantidad) || 1);
        existente.prioridad = prioridad || "urgente_pedido";
        if (costo_estimado > 0) existente.costo_estimado = Number(costo_estimado);
        guardarCacheLocal("compras", comprasCache);
        actualizarDatalistsGlobales();
        renderizarCompras();
        return existente;
    }

    const nuevaCompra = normalizarCompra({
        id: `comp-${Date.now()}-${Math.floor(Math.random() * 1000)}`,
                                         articulo: nombreLimpio,
                                         cantidad: Number(cantidad) || 1,
                                         unidad: unidad || "cm2",
                                         medidas,
                                         ancho_cm,
                                         alto_cm,
                                         telefono,
                                         proveedor,
                                         lugar,
                                         link,
                                         costo_estimado: Number(costo_estimado) || 0,
                                         es_paquete,
                                         precio_unitario: Number(precio_unitario) || 0,
                                         prioridad: prioridad || "urgente_pedido",
                                         estado: "pendiente",
                                         ticket_id,
                                         ticket_folio,
                                         material_id,
                                         origen: "ticket",
    });

    comprasCache.unshift(nuevaCompra);
    guardarCacheLocal("compras", comprasCache);
    encolarOperacionOffline({
        endpoint: "/compras",
        method: "POST",
        body: nuevaCompra,
        descripcion: `Compra urgente (${nuevaCompra.ticket_folio || "Ticket"}): ${nuevaCompra.articulo}`,
    });

    actualizarDatalistsGlobales();
    renderizarCompras();
    if (typeof renderizarNotificaciones === "function") {
        renderizarNotificaciones();
    }
    return nuevaCompra;
}

function buscarSugerenciaProveedorCompra(nombreArticulo) {
    const q = String(nombreArticulo || "").trim().toLowerCase();
    if (!q || !Array.isArray(proveedoresCache) || !proveedoresCache.length) return null;

    const coincidencias = proveedoresCache.filter((p) =>
    `${p.articulo || ""} ${p.proveedor || ""}`.toLowerCase().includes(q)
    );
    if (!coincidencias.length) return null;

    coincidencias.sort((a, b) => (Number(a.precio_unitario) || 0) - (Number(b.precio_unitario) || 0));
    return coincidencias[0];
}

function actualizarSugerenciaCompra() {
    const box = document.getElementById("sugerencia-compra-box");
    if (!box) return;

    const articulo = document.getElementById("comp-articulo")?.value || "";
    const sugerencia = buscarSugerenciaProveedorCompra(articulo);

    if (!sugerencia) {
        box.classList.add("oculto");
        box.innerHTML = "";
        return;
    }

    const cant = parseFloat(document.getElementById("comp-cantidad")?.value) || 1;
    const precioUnit = Number(sugerencia.precio_unitario) || 0;
    const estimado = precioUnit * cant;

    box.classList.remove("oculto");
    box.innerHTML = `
    <strong>💡 Sugerencia de catálogo/proveedor:</strong> ${escaparHtml(sugerencia.proveedor || "Sin proveedor")}
    (${escaparHtml(sugerencia.articulo)}) a <strong>${formatearMoneda(precioUnit)}</strong> / ${escaparHtml(sugerencia.unidad || "unidad")}
    — Estimado: <strong>${formatearMoneda(estimado)}</strong>.
    <button type="button" class="btn-secundario btn-sm" style="margin-left:8px;" onclick="aplicarSugerenciaCompra()">Usar datos</button>
    `;
}

function aplicarSugerenciaCompra() {
    const articulo = document.getElementById("comp-articulo")?.value || "";
    const sugerencia = buscarSugerenciaProveedorCompra(articulo);
    if (!sugerencia) return;

    const cant = parseFloat(document.getElementById("comp-cantidad")?.value) || 1;
    const precioUnit = Number(sugerencia.precio_unitario) || 0;

    if (sugerencia.proveedor) document.getElementById("comp-proveedor").value = sugerencia.proveedor;
    if (sugerencia.unidad) document.getElementById("comp-unidad").value = sugerencia.unidad;
    if (sugerencia.lugar) document.getElementById("comp-lugar").value = sugerencia.lugar;
    if (sugerencia.link) document.getElementById("comp-link").value = sugerencia.link;
    document.getElementById("comp-costo").value = (precioUnit * cant).toFixed(2);
}

function obtenerComprasFiltradasYOrdenadas() {
    const q = (document.getElementById("filtro-comp-busqueda")?.value || "").trim().toLowerCase();
    const qLugar = (document.getElementById("filtro-comp-lugar")?.value || "").trim();
    const qPrioridad = document.getElementById("filtro-comp-prioridad")?.value || "todos";
    const qEstado = document.getElementById("filtro-comp-estado")?.value || "todos";

    const pesoPrioridad = (item) => {
        const prio = inferirPrioridadCompra(item);
        if (prio === "urgente_pedido") return 0;
        if (prio === "falta_stock") return 1;
        return 2;
    };

    return (comprasCache || [])
    .filter((c) => {
        const prio = inferirPrioridadCompra(c);
        if (qPrioridad !== "todos" && prio !== qPrioridad) return false;
        if (qEstado !== "todos" && c.estado !== qEstado) return false;
        if (q) {
            const texto = `${c.articulo || ""} ${c.proveedor || ""} ${c.link || ""} ${c.ticket_folio || ""}`.toLowerCase();
            if (!texto.includes(q)) return false;
        }
        if (!coincideLugar(c.lugar, qLugar)) return false;
        return true;
    })
    // Primero lo pendiente (urgente antes), luego lo ya comprado.
    .sort((a, b) => (a.estado === "comprado") - (b.estado === "comprado") || pesoPrioridad(a) - pesoPrioridad(b));
}

function renderizarCompras() {
    const tbody = document.getElementById("lista-compras");
    if (!tbody) return;

    const filtrados = obtenerComprasFiltradasYOrdenadas();
    if (!filtrados.length) {
        tbody.innerHTML = `<tr><td colspan="11" class="texto-suave">No hay compras o faltantes registrados.</td></tr>`;
        return;
    }

    tbody.innerHTML = filtrados
    .map((c) => {
        const prio = inferirPrioridadCompra(c);
        const badgePrio = `<span class="badge ${getBadgeColor(prio)}">${escaparHtml(formatearEstado(prio))}</span>`;
        const badgeEstado = `<span class="badge ${getBadgeColor(c.estado)}">${escaparHtml(formatearEstado(c.estado))}</span>`;
        const faltan = faltantesParaComprada(c);
        const btnComprado =
        c.estado !== "comprado"
        ? `<button type="button" class="btn-verde btn-sm" title="${faltan.length ? "Falta: " + escaparHtml(faltan.join(" y ")) : "Pasar a comprado"}" onclick="cambiarEstadoCompra('${escaparHtml(c.id)}', 'comprado')">✓ Listo</button>`
        : `<button type="button" class="btn-secundario btn-sm" title="Regresar a pendiente" onclick="cambiarEstadoCompra('${escaparHtml(c.id)}', 'pendiente')">↩ Pendiente</button>`;
        const avisoDatos = c.estado !== "comprado" && faltan.length
        ? `<div><span class="badge badge-pendiente-precio">Falta ${escaparHtml(faltan.join(" y "))}</span></div>`
        : "";

        const refTicket = c.ticket_folio ? `<div><small class="texto-suave">Ticket: ${escaparHtml(c.ticket_folio)}</small></div>` : "";

        return `
        <tr>
        <td data-label="Prioridad">${badgePrio}</td>
        <td data-label="Artículo / Material"><strong>${escaparHtml(c.articulo || "-")}</strong>${refTicket}${avisoDatos}</td>
        <td data-label="Medidas">${escaparHtml(c.medidas || formatearMedidasCm(c.ancho_cm, c.alto_cm, ""))}</td>
        <td data-label="Cantidad">${c.cantidad}</td>
        <td data-label="Unidad">${escaparHtml(c.unidad === "placa" ? "placa" : textoUnidad(c.unidad))}${c.es_paquete ? ` <small class="texto-suave">(Paquete)</small>` : ""}</td>
        <td data-label="Costo Total"><strong>${formatearMoneda(c.costo_estimado)}</strong>${c.precio_es_estimado ? ` <span class="badge badge-pendiente-precio">estimado</span>` : ""}</td>
        <td data-label="Proveedor">${c.proveedor ? escaparHtml(c.proveedor) : `<span class="badge amarillo">Pendiente</span>`}</td>
        <td data-label="Lugar">${renderLugarHtml(c.lugar)}</td>
        <td data-label="Link">${renderLinkHtml(c.link, "🔗 Enlace")}</td>
        <td data-label="Estado">${badgeEstado}</td>
        <td data-label="Acciones">
        <div style="display:flex; gap:4px; flex-wrap:wrap;">
        ${btnComprado}
        <button type="button" class="btn-secundario btn-sm" title="Editar datos" onclick="abrirModalCompra('${escaparHtml(c.id)}')">✏️</button>
        <button type="button" class="btn-rojo btn-sm" onclick="eliminarCompra('${escaparHtml(c.id)}')">🗑️</button>
        </div>
        </td>
        </tr>
        `;
    })
    .join("");
}

function abrirModalCompra(id = null) {
    document.getElementById("form-compra")?.reset();
    document.getElementById("sugerencia-compra-box")?.classList.add("oculto");
    const c = id ? (comprasCache || []).find((x) => String(x.id) === String(id)) : null;
    const set = (campo, v) => {
        const el = document.getElementById(campo);
        if (el) el.value = v ?? "";
    };
    document.getElementById("titulo-modal-compra").textContent = c ? `Editar compra: ${c.articulo}` : "Agregar compra";
    set("comp-id", c?.id || "");
    set("comp-articulo", c?.articulo);
    set("comp-cantidad", c?.cantidad ?? 1);
    const sel = document.getElementById("comp-unidad");
    if (sel) sel.innerHTML = opcionesUnidadHtml(c ? (c.unidad === "placa" ? "cm2" : c.unidad) : "cm2");
    set("comp-precio-unitario", c?.precio_unitario ?? 0);
    set("comp-costo", c?.costo_estimado ?? 0);
    set("comp-proveedor", c?.proveedor);
    set("comp-telefono", c?.telefono);
    set("comp-lugar", c?.lugar);
    set("comp-link", c?.link);
    const chk = document.getElementById("comp-precio-estimado");
    if (chk) chk.checked = c ? Boolean(c.precio_es_estimado) : false;
    abrirModal("modal-compra");
}

function recalcularTotalCompraModal() {
    const cant = parseFloat(document.getElementById("comp-cantidad")?.value) || 0;
    const unit = parseFloat(document.getElementById("comp-precio-unitario")?.value) || 0;
    const total = document.getElementById("comp-costo");
    if (total && unit > 0) total.value = (cant * unit).toFixed(2);
}

async function guardarCompra(e) {
    e.preventDefault();
    const id = document.getElementById("comp-id")?.value || null;
    const val = (campo) => (document.getElementById(campo)?.value || "").trim();
    const cantidad = parseFloat(val("comp-cantidad")) || 1;
    let precio_unitario = parseFloat(val("comp-precio-unitario")) || 0;
    const total = parseFloat(val("comp-costo")) || 0;
    if (!precio_unitario && total > 0) precio_unitario = total / cantidad;
    const unidadSel = val("comp-unidad") || "cm2";
    const existente = id ? (comprasCache || []).find((x) => String(x.id) === String(id)) : null;
    const payload = {
        articulo: val("comp-articulo"),
        cantidad,
        unidad: unidadSel === "cm2" ? "placa" : unidadSel,
        precio_unitario,
        costo_estimado: total || cantidad * precio_unitario,
        precio_es_estimado: Boolean(document.getElementById("comp-precio-estimado")?.checked),
        proveedor: val("comp-proveedor"),
        telefono: val("comp-telefono"),
        lugar: val("comp-lugar"),
        link: val("comp-link"),
    };
    if (!id) {
        payload.estado = "pendiente";
        payload.prioridad = "normal";
        // Si el artículo ya es un material del catálogo, la compra queda ligada a él.
        const mat = (materialesCache || []).find((m) => String(m.nombre || "").trim().toLowerCase() === payload.articulo.toLowerCase());
        if (mat && !String(mat.id).startsWith("local-")) payload.material_id = mat.id;
        if (mat) payload.contenido = mat.contenido ?? null;
    }
    const endpoint = id ? `/compras/${id}` : "/compras";
    const method = id ? "PATCH" : "POST";

    let okOnline = false;
    if (estaEnLinea() && token) {
        try {
            const res = await apiFetch(endpoint, { method, body: JSON.stringify(payload) });
            if (!res.ok) return alert(await leerError(res));
            okOnline = true;
        } catch (_) {}
    }

    if (!okOnline) {
        const localObj = normalizarCompra({ ...(existente || {}), ...payload, id: id || `local-${Date.now()}` });
        const idx = comprasCache.findIndex((x) => String(x.id) === String(localObj.id));
        if (idx >= 0) comprasCache[idx] = localObj;
        else comprasCache.unshift(localObj);
        guardarCacheLocal("compras", comprasCache);
        encolarOperacionOffline({ endpoint, method, body: payload, descripcion: `${id ? "Editar" : "Nueva"} compra: ${payload.articulo}` });
    }

    cerrarModal("modal-compra");
    if (okOnline) {
        // El precio real se copia al material, a Proveedores y a los tickets.
        await Promise.allSettled([cargarCompras(), cargarMateriales(), cargarProveedores(), cargarInventario(), cargarTickets()]);
    } else {
        actualizarDatalistsGlobales();
        renderizarCompras();
    }
}

// Botón rápido Listo / Pendiente (sin abrir la edición).
async function cambiarEstadoCompra(id, estado) {
    const item = (comprasCache || []).find((c) => String(c.id) === String(id));
    if (!item) return;
    if (estado === "comprado") {
        const falta = faltantesParaComprada(item);
        if (falta.length) {
            if (confirm(`Para marcarla como comprada falta: ${falta.join(", ")}.\n\n¿Abrir la edición para completarlo?`)) abrirModalCompra(id);
            return;
        }
    } else if (!confirm(`¿Regresar "${item.articulo}" a pendiente? Lo que había sumado al stock se descuenta.`)) {
        return;
    }
    const endpoint = `/compras/${id}`;
    const body = { estado };
    if (estaEnLinea() && !String(id).startsWith("local-")) {
        try {
            const res = await apiFetch(endpoint, { method: "PATCH", body: JSON.stringify(body) });
            if (!res.ok) return alert(await leerError(res));
            await Promise.allSettled([cargarCompras(), cargarMateriales(), cargarInventario(), cargarTickets()]);
            return;
        } catch (_) {}
    }
    item.estado = estado;
    guardarCacheLocal("compras", comprasCache);
    encolarOperacionOffline({ endpoint, method: "PATCH", body, descripcion: `Compra "${item.articulo}" → ${estado === "comprado" ? "comprada" : "pendiente"}` });
    renderizarCompras();
}

async function marcarCompraComprada(id) {
    return cambiarEstadoCompra(id, "comprado");
}

function validarLugarYLinkObligatorios(lugar, link, contexto = "marcar como comprado/listo/entregado") {
    const lugarLimpio = String(lugar || "").trim();
    const linkLimpio = String(link || "").trim();
    if (!lugarLimpio || !linkLimpio) {
        const faltantes = [];
        if (!lugarLimpio) faltantes.push("Lugar");
        if (!linkLimpio) faltantes.push("Link");
        alert(`No se puede ${contexto} sin registrar: ${faltantes.join(" y ")}.`);
        return false;
    }
    return true;
}

async function eliminarCompra(id) {
    if (!confirm("¿Eliminar este registro de compras?")) return;
    comprasCache = (comprasCache || []).filter((c) => String(c.id) !== String(id));
    guardarCacheLocal("compras", comprasCache);
    renderizarCompras();

    if (!String(id).startsWith("local-")) {
        const endpoint = `/compras/${id}`;
        if (navigator.onLine && token) {
            try {
                await apiFetch(endpoint, { method: "DELETE" });
            } catch (_) {
                encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Eliminar compra #${id}` });
            }
        } else {
            encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Eliminar compra #${id}` });
        }
    }
}

/* ==================== BALANCE Y GASTOS ==================== */
async function cargarGastos() {
    try {
        if (navigator.onLine && token) {
            const res = await apiFetch("/gastos");
            if (res.ok) {
                const data = await res.json();
                const lista = Array.isArray(data) ? data : data.gastos || [];
                gastosCache = lista.map(normalizarGasto);
                guardarCacheLocal("gastos", gastosCache);
            }
        }
    } catch (_) {
        if (!gastosCache.length) {
            gastosCache = cargarCacheLocal("gastos", []).map(normalizarGasto);
        }
    }

    actualizarDatalistsGlobales();
    renderizarBalance();
}

function cambiarSubpestanaBalance(subtabId) {
    document.querySelectorAll("#tab-balance .tab-interna").forEach((btn) => {
        btn.classList.toggle("activo", btn.dataset.subtab === subtabId);
    });

    ["subtab-balance-general", "subtab-gastos-negocio", "subtab-gastos-personales"].forEach((id) => {
        document.getElementById(id)?.classList.toggle("oculto", id !== subtabId);
    });

    renderizarBalance();
}

// Balance: lo calcula el servidor (costo real de material por ticket, compras y gastos del periodo).
let balanceDatos = null;

function rangoBalance() {
    const sel = document.getElementById("bal-periodo")?.value || "mes";
    const hoy = new Date();
    const f = (d) => d.toISOString().slice(0, 10);
    document.querySelectorAll(".bal-rango").forEach((el) => el.classList.toggle("oculto", sel !== "rango"));
    if (sel === "mes") return { desde: f(new Date(hoy.getFullYear(), hoy.getMonth(), 1)), hasta: f(hoy) };
    if (sel === "mes_pasado") return { desde: f(new Date(hoy.getFullYear(), hoy.getMonth() - 1, 1)), hasta: f(new Date(hoy.getFullYear(), hoy.getMonth(), 0)) };
    if (sel === "anio") return { desde: `${hoy.getFullYear()}-01-01`, hasta: f(hoy) };
    if (sel === "rango") return { desde: document.getElementById("bal-desde")?.value || "", hasta: document.getElementById("bal-hasta")?.value || "" };
    return { desde: "", hasta: "" };
}

async function cargarBalance() {
    if (!estaEnLinea()) return renderizarBalance();
    const { desde, hasta } = rangoBalance();
    try {
        const res = await apiFetch(`/balance?desde=${desde}&hasta=${hasta}`);
        if (res.ok) balanceDatos = await res.json();
    } catch (_) {}
    renderizarBalance();
}

function renderizarBalance() {
    const listaNegocio = (gastosCache || []).filter((g) => g.tipo !== "personal");
    const listaPersonal = (gastosCache || []).filter((g) => g.tipo === "personal");
    renderizarTablaGastos("lista-gastos-negocio", listaNegocio);
    renderizarTablaGastos("lista-gastos-personales", listaPersonal);

    const tbody = document.getElementById("lista-balance");
    if (!balanceDatos) {
        if (tbody) tbody.innerHTML = `<tr><td colspan="10" class="texto-suave">${estaEnLinea() ? "Cargando…" : "El balance se consulta con conexión al servidor."}</td></tr>`;
        return;
    }
    const r = balanceDatos.resumen || {};
    const poner = (id, v, colorear = false) => {
        const el = document.getElementById(id);
        if (!el) return;
        el.textContent = formatearMoneda(v || 0);
        if (colorear) el.className = (v || 0) < 0 ? "monto-extra-rojo" : "";
    };
    poner("bal-ventas", r.ventas);
    poner("bal-ingresos", r.cobrado);
    poner("bal-por-cobrar", r.por_cobrar);
    poner("bal-material", r.costo_material);
    poner("bal-corte", r.costo_corte);
    poner("bal-diseno", r.costo_diseno);
    poner("bal-mano-obra", r.mano_obra);
    poner("bal-ganancia", r.ganancia_tickets, true);
    const extraEl = document.getElementById("bal-extra");
    if (extraEl) extraEl.innerHTML = htmlCostoExtra(r.costo_extra);
    poner("bal-compras-pagadas", r.compras_pagadas);
    poner("bal-compras-pendientes", r.compras_pendientes);
    poner("bal-gastos-negocio", r.gastos_negocio);
    poner("bal-gastos-personales", r.gastos_personales);
    const elim = document.getElementById("bal-material-eliminado");
    if (elim) elim.textContent = r.material_eliminado ? `−${formatearMoneda(r.material_eliminado)}` : formatearMoneda(0);
    poner("bal-utilidad-neta", r.utilidad_negocio, true);
    poner("bal-flujo", r.flujo_caja, true);

    const q = (document.getElementById("filtro-bal-busqueda")?.value || "").trim().toLowerCase();
    const tipo = document.getElementById("filtro-bal-tipo")?.value || "todos";
    const tickets = (balanceDatos.tickets || []).filter((t) => {
        if (q && !`${t.folio} ${t.cliente}`.toLowerCase().includes(q)) return false;
        if (tipo === "por_cobrar" && !(t.resta > 0)) return false;
        if (tipo === "pagados" && t.resta > 0) return false;
        if (tipo === "perdida" && !(t.ganancia < 0 || t.costo_extra > 0)) return false;
        return true;
    });
    if (tbody) {
        tbody.innerHTML = tickets.length
            ? tickets
                  .map(
                      (t) => `
            <tr>
              <td data-label="Fecha">${escaparHtml(formatearFechaCorta(t.fecha))}</td>
              <td data-label="Folio"><strong>${escaparHtml(t.folio || "")}</strong></td>
              <td data-label="Cliente">${escaparHtml(t.cliente || "")}</td>
              <td data-label="Total cobrado">${formatearMoneda(t.total)}</td>
              <td data-label="Pagado">${formatearMoneda(t.pagado)}</td>
              <td data-label="Resta">${t.resta > 0 ? `<strong class="texto-error">${formatearMoneda(t.resta)}</strong>` : formatearMoneda(0)}</td>
              <td data-label="Material">${formatearMoneda(t.costo_material)}${t.precios_pendientes?.length ? ` <span class="badge badge-pendiente-precio" title="${escaparHtml(t.precios_pendientes.join(", "))}">estimado</span>` : ""}</td>
              <td data-label="Corte">${formatearMoneda(t.costo_corte)}</td>
              <td data-label="Diseño">${formatearMoneda(t.costo_diseno)}</td>
              <td data-label="Mano de obra">${formatearMoneda(t.mano_obra)}</td>
              <td data-label="Ganancia"><strong class="${t.ganancia < 0 ? "monto-extra-rojo" : "monto-extra-verde"}">${formatearMoneda(t.ganancia)}</strong></td>
              <td data-label="Costo extra">${htmlCostoExtra(t.costo_extra)}</td>
            </tr>`
                  )
                  .join("")
            : `<tr><td colspan="12" class="texto-suave">No hay tickets en este periodo.</td></tr>`;
    }
    const tbodyC = document.getElementById("lista-balance-compras");
    if (tbodyC) {
        const compras = balanceDatos.compras || [];
        tbodyC.innerHTML = compras.length
            ? compras
                  .map(
                      (c) => `
            <tr>
              <td data-label="Fecha">${escaparHtml(formatearFechaCorta(c.fecha))}</td>
              <td data-label="Artículo">${escaparHtml(c.articulo)}</td>
              <td data-label="Proveedor">${c.proveedor ? escaparHtml(c.proveedor) : `<span class="badge amarillo">Pendiente</span>`}</td>
              <td data-label="Estado"><span class="badge ${c.estado === "comprado" ? "verde" : "amarillo"}">${c.estado === "comprado" ? "Pagada" : "Por pagar"}</span></td>
              <td data-label="Costo">${formatearMoneda(c.costo)}${c.estimado ? ` <span class="badge badge-pendiente-precio">estimado</span>` : ""}</td>
            </tr>`
                  )
                  .join("")
            : `<tr><td colspan="5" class="texto-suave">Sin compras en este periodo.</td></tr>`;
    }
}

function renderizarTablaGastos(tbodyId, lista) {
    const tbody = document.getElementById(tbodyId);
    if (!tbody) return;

    if (!lista.length) {
        tbody.innerHTML = `<tr><td colspan="8" class="texto-suave">No hay gastos registrados en esta categoría.</td></tr>`;
        return;
    }

    tbody.innerHTML = lista
    .map(
        (g) => `
        <tr>
        <td data-label="Fecha">${escaparHtml(formatearFechaCorta(g.fecha))}</td>
        <td data-label="Concepto"><strong>${escaparHtml(g.concepto)}</strong></td>
        <td data-label="Categoría">${escaparHtml(g.categoria || "general")}</td>
        <td data-label="Monto"><strong>${formatearMoneda(g.monto)}</strong></td>
        <td data-label="Lugar">${renderLugarHtml(g.lugar)}</td>
        <td data-label="Link">${renderLinkHtml(g.link, "🔗 Enlace")}</td>
        <td data-label="Estado"><span class="badge ${getBadgeColor(g.estado)}">${escaparHtml(formatearEstado(g.estado))}</span></td>
        <td data-label="Acciones">
        <button type="button" class="btn-rojo btn-sm" onclick="eliminarGasto('${escaparHtml(g.id)}')">🗑️</button>
        </td>
        </tr>
        `
    )
    .join("");
}

function abrirModalGasto(tipo = "negocio") {
    window.tipoGastoActual = tipo === "personal" ? "personal" : "negocio";
    document.getElementById("form-gasto")?.reset();
    document.getElementById("gasto-tipo").value = window.tipoGastoActual;
    document.getElementById("gasto-fecha").value = new Date().toISOString().slice(0, 10);
    document.getElementById("titulo-modal-gasto").textContent =
    window.tipoGastoActual === "personal" ? "Registrar Gasto Personal" : "Registrar Gasto de Negocio";
    abrirModal("modal-gasto");
}

async function guardarGasto(e) {
    e.preventDefault();
    const tipo = document.getElementById("gasto-tipo")?.value || window.tipoGastoActual || "negocio";
    const payload = normalizarGasto({
        tipo,
        concepto: (document.getElementById("gasto-concepto")?.value || "").trim(),
                                    categoria: (document.getElementById("gasto-categoria")?.value || "general").trim(),
                                    monto: parseFloat(document.getElementById("gasto-monto")?.value) || 0,
                                    fecha: document.getElementById("gasto-fecha")?.value || new Date().toISOString().slice(0, 10),
                                    lugar: (document.getElementById("gasto-lugar")?.value || "").trim(),
                                    link: (document.getElementById("gasto-link")?.value || "").trim(),
                                    estado: "pagado",
    });

    let okOnline = false;
    if (navigator.onLine && token) {
        try {
            const res = await apiFetch("/gastos", { method: "POST", body: JSON.stringify(payload) });
            if (res.ok) okOnline = true;
        } catch (_) {}
    }

    if (!okOnline) {
        const localObj = { ...payload, id: `local-${Date.now()}` };
        gastosCache.unshift(localObj);
        guardarCacheLocal("gastos", gastosCache);
        encolarOperacionOffline({
            endpoint: "/gastos",
            method: "POST",
            body: payload,
            descripcion: `Gasto ${payload.tipo}: ${payload.concepto} (${formatearMoneda(payload.monto)})`,
        });
    }

    cerrarModal("modal-gasto");
    if (okOnline) await cargarGastos();
    else {
        actualizarDatalistsGlobales();
        renderizarBalance();
    }
}

async function eliminarGasto(id) {
    if (!confirm("¿Eliminar este registro de gasto?")) return;
    gastosCache = (gastosCache || []).filter((g) => String(g.id) !== String(id));
    guardarCacheLocal("gastos", gastosCache);
    renderizarBalance();

    if (!String(id).startsWith("local-")) {
        const endpoint = `/gastos/${id}`;
        if (navigator.onLine && token) {
            try {
                await apiFetch(endpoint, { method: "DELETE" });
            } catch (_) {
                encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Eliminar gasto #${id}` });
            }
        } else {
            encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Eliminar gasto #${id}` });
        }
    }
}

function inicializarComprasBalance() {
    ["bal-periodo", "bal-desde", "bal-hasta"].forEach((id) => document.getElementById(id)?.addEventListener("change", cargarBalance));
    ["filtro-bal-busqueda", "filtro-bal-tipo"].forEach((id) => {
        document.getElementById(id)?.addEventListener("input", renderizarBalance);
        document.getElementById(id)?.addEventListener("change", renderizarBalance);
    });
    ["comp-cantidad", "comp-precio-unitario"].forEach((campo) => document.getElementById(campo)?.addEventListener("input", recalcularTotalCompraModal));
    document.getElementById("btn-nueva-compra")?.addEventListener("click", () => abrirModalCompra());
    document.getElementById("form-compra")?.addEventListener("submit", guardarCompra);
    document.getElementById("comp-articulo")?.addEventListener("input", actualizarSugerenciaCompra);
    document.getElementById("comp-cantidad")?.addEventListener("input", actualizarSugerenciaCompra);
    ["filtro-comp-busqueda", "filtro-comp-lugar", "filtro-comp-prioridad", "filtro-comp-estado"].forEach((id) => {
        document.getElementById(id)?.addEventListener("input", renderizarCompras);
        document.getElementById(id)?.addEventListener("change", renderizarCompras);
    });

    document.getElementById("btn-nuevo-gasto-negocio")?.addEventListener("click", () => abrirModalGasto("negocio"));
    document.getElementById("btn-nuevo-gasto-personal")?.addEventListener("click", () => abrirModalGasto("personal"));
    document.getElementById("form-gasto")?.addEventListener("submit", guardarGasto);

    document.querySelectorAll("#tab-balance .tab-interna").forEach((btn) => {
        btn.addEventListener("click", () => cambiarSubpestanaBalance(btn.dataset.subtab));
    });

    ["filtro-bal-busqueda", "filtro-bal-tipo"].forEach((id) => {
        document.getElementById(id)?.addEventListener("input", renderizarBalance);
        document.getElementById(id)?.addEventListener("change", renderizarBalance);
    });
}
