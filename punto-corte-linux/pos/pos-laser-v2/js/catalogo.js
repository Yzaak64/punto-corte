// Gestión de Inventario (piezas hechas), Materiales (cm² / placas / pedacería) y Proveedores
const MULTIPLICADOR_COSTO_CM2 = 2;

function normalizarProducto(item = {}) {
    return {
        ...item,
        codigo: item.codigo || "",
        nombre: item.nombre || "",
        costo: Number(item.costo ?? item.costo_unitario ?? 0) || 0,
        precio: Number(item.precio ?? item.precio_venta ?? 0) || 0,
        stock: Number(item.stock ?? 0) || 0,
        stock_minimo: Number(item.stock_minimo ?? item.stock_min ?? 0) || 0,
        unidad: item.unidad || "pieza",
        precio_es_estimado: Boolean(item.precio_es_estimado),
    };
}

function calcularCostoCm2ConFactor(mat) {
    if (!mat) return 0;
    const area = calcularAreaCm2(mat.ancho_cm || mat.ancho, mat.alto_cm || mat.alto, mat.medidas || mat.dimensiones);
    const costoPlaca = Number(mat.costo_placa ?? mat.costo ?? 0) || 0;
    if (area > 0 && costoPlaca > 0) {
        return (costoPlaca / area) * MULTIPLICADOR_COSTO_CM2;
    }
    const baseCm2 = Number(mat.costo_cm2 ?? 0) || 0;
    if (baseCm2 > 0) {
        return mat.costo_cm2_multiplicado ? baseCm2 : baseCm2 * MULTIPLICADOR_COSTO_CM2;
    }
    return 0;
}

function normalizarMaterial(mat = {}) {
    const { lugar, link } = extraerLugarYLink(mat.lugar, mat.link);
    const proveedor = String(mat.proveedor ?? mat.nombre_proveedor ?? "").trim();
    const medidasParsed = parsearMedidasCm(mat.medidas || mat.dimensiones || "");
    const ancho_cm = Number(mat.ancho_cm ?? mat.ancho ?? medidasParsed.ancho ?? 0) || 0;
    const alto_cm = Number(mat.alto_cm ?? mat.alto ?? medidasParsed.alto ?? 0) || 0;
    const area_cm2 = calcularAreaCm2(ancho_cm, alto_cm, mat.medidas || mat.dimensiones || "");
    const costo_placa = Number(mat.costo_placa ?? mat.costo ?? 0) || 0;
    const es_pedaceria = esMaterialPedaceria(mat);
    const nombre = es_pedaceria ? formatearNombrePedaceria(mat.nombre || "") : (mat.nombre || "");
    const costo_cm2 = calcularCostoCm2ConFactor({
        ...mat,
        ancho_cm,
        alto_cm,
        costo_placa,
    });

    return {
        ...mat,
        codigo: mat.codigo || "",
        nombre,
        proveedor,
        telefono: String(mat.telefono || "").trim(),
        unidad: esUnidadArea(mat.unidad) ? "cm2" : mat.unidad,
        contenido: mat.contenido != null ? Number(mat.contenido) || null : null,
        precio_es_estimado: Boolean(mat.precio_es_estimado),
        ancho_cm,
        alto_cm,
        area_cm2,
        costo_placa,
        costo_cm2,
        costo_cm2_multiplicado: true,
        es_pedaceria,
        stock: Number(mat.stock ?? 0) || 0,
        stock_minimo: Number(mat.stock_minimo ?? mat.stock_min ?? 0) || 0,
        lugar,
        link,
    };
}

function normalizarProveedor(prov = {}) {
    const { lugar, link } = extraerLugarYLink(prov.lugar, prov.link);
    const medidasParsed = parsearMedidasCm(prov.medidas || prov.dimensiones || "");
    const ancho_cm = Number(prov.ancho_cm ?? prov.ancho ?? medidasParsed.ancho ?? 0) || 0;
    const alto_cm = Number(prov.alto_cm ?? prov.alto ?? medidasParsed.alto ?? 0) || 0;
    const cantidad = Number(prov.cantidad ?? 1) || 1;
    const esPaquete = Boolean(prov.es_paquete);
    const precio_unitario = Number(prov.precio_unitario ?? prov.precio ?? 0) || 0;
    const precio_total =
    prov.precio_total != null && Number(prov.precio_total) > 0
    ? Number(prov.precio_total)
    : cantidad * precio_unitario;

    return {
        ...prov,
        proveedor: String(prov.proveedor ?? prov.nombre_proveedor ?? "").trim(),
        articulo: String(prov.articulo ?? prov.nombre ?? prov.material ?? "").trim(),
        telefono: String(prov.telefono || "").trim(),
        ancho_cm,
        alto_cm,
        cantidad,
        unidad: esUnidadArea(prov.unidad) ? "cm2" : prov.unidad,
        contenido: prov.contenido != null ? Number(prov.contenido) || null : null,
        es_paquete: esPaquete,
        precio_unitario,
        precio_total,
        lugar,
        link,
    };
}

function registrarMaterialGlobalmente(datosMat, opciones = {}) {
    const normalizado = normalizarMaterial(datosMat);
    const idFinal = normalizado.id || `mat-${Date.now()}-${Math.floor(Math.random() * 1000)}`;
    const registro = { ...normalizado, id: idFinal };

    const idx = (materialesCache || []).findIndex((m) => String(m.id) === String(registro.id));
    if (idx >= 0) materialesCache[idx] = registro;
    else materialesCache.unshift(registro);

    guardarCacheLocal("materiales", materialesCache);

    if (!opciones.noEncolar && opciones.encolar !== false) {
        encolarOperacionOffline({
            endpoint: "/materiales",
            method: "POST",
            body: registro,
            descripcion: `Material global: ${registro.nombre}`,
        });
    }

    actualizarDatalistsGlobales();
    if (!opciones.silenciarRender) {
        renderizarMateriales();
        if (typeof renderizarNotificaciones === "function") {
            renderizarNotificaciones();
        }
    }
    return registro;
}

function registrarProveedorGlobalmente(datosProv, opciones = {}) {
    const normalizado = normalizarProveedor(datosProv);
    const idFinal = normalizado.id || `prov-${Date.now()}-${Math.floor(Math.random() * 1000)}`;
    const registro = { ...normalizado, id: idFinal };

    const idx = (proveedoresCache || []).findIndex((p) => String(p.id) === String(registro.id));
    if (idx >= 0) proveedoresCache[idx] = registro;
    else proveedoresCache.unshift(registro);

    window.proveedoresCostosCache = proveedoresCache;
    guardarCacheLocal("proveedores", proveedoresCache);

    if (!opciones.noEncolar && opciones.encolar !== false) {
        encolarOperacionOffline({
            endpoint: "/proveedores",
            method: "POST",
            body: registro,
            descripcion: `Proveedor/catálogo: ${registro.proveedor || "Sin proveedor"} — ${registro.articulo}`,
        });
    }

    actualizarDatalistsGlobales();
    if (!opciones.silenciarRender) {
        renderizarProveedores();
    }
    return registro;
}

function abrirCompraDesdeMaterial(matId) {
    const mat = (materialesCache || []).find((m) => String(m.id) === String(matId));
    if (!mat) return;

    if (typeof abrirModalCompra === "function") {
        abrirModalCompra();
    } else {
        abrirModal("modal-compra");
    }

    const faltante = Math.max(1, (Number(mat.stock_minimo) || 0) - (Number(mat.stock) || 0) || 1);
    const setVal = (id, val) => {
        const el = document.getElementById(id);
        if (el) el.value = val;
    };

        setVal("comp-articulo", mat.nombre || "");
        setVal("comp-cantidad", faltante);
        setVal("comp-unidad", esUnidadArea(mat.unidad) ? "cm2" : mat.unidad);
        setVal("comp-proveedor", mat.proveedor || "");
        setVal("comp-lugar", mat.lugar || "");
        setVal("comp-link", mat.link || "");
        setVal("comp-costo", (faltante * (Number(mat.costo_placa) || 0)).toFixed(2));
        setVal("comp-precio-unitario", Number(mat.costo_placa) || 0);
        const chkEst = document.getElementById("comp-precio-estimado");
        if (chkEst) chkEst.checked = Boolean(mat.precio_es_estimado);

        if (typeof actualizarSugerenciaCompra === "function") {
            actualizarSugerenciaCompra();
        }
}

/* ==================== INVENTARIO ==================== */
async function cargarInventario() {
    try {
        if (navigator.onLine && token) {
            const res = await apiFetch("/inventario");
            if (res.ok) {
                const data = await res.json();
                const lista = Array.isArray(data) ? data : data.inventario || data.productos || [];
                inventarioCache = lista.map(normalizarProducto);
                guardarCacheLocal("inventario", inventarioCache);
            }
        }
    } catch (_) {
        if (!inventarioCache.length) {
            inventarioCache = cargarCacheLocal("inventario", []).map(normalizarProducto);
        }
    }

    actualizarDatalistsGlobales();
    renderizarInventario();
    if (typeof renderizarNotificaciones === "function") {
        renderizarNotificaciones();
    }
}

function renderizarInventario() {
    const tbody = document.getElementById("lista-inventario");
    if (!tbody) return;

    const q = (document.getElementById("filtro-inv-busqueda")?.value || "").trim().toLowerCase();
    const filtrados = (inventarioCache || []).filter((item) => {
        if (q) {
            const texto = `${item.codigo || ""} ${item.nombre || ""}`.toLowerCase();
            if (!texto.includes(q)) return false;
        }
        return true;
    });

    document.querySelectorAll("#tab-inventario .col-acciones").forEach((th) => {
        th.classList.toggle("oculto", !modoEdicionInventario);
    });

    if (!filtrados.length) {
        const cols = modoEdicionInventario ? 9 : 8;
        tbody.innerHTML = `<tr><td colspan="${cols}" class="texto-suave">No hay piezas registradas en inventario.</td></tr>`;
        return;
    }

    tbody.innerHTML = filtrados
    .map((item) => {
        const stockBajo = item.stock_minimo > 0 && item.stock <= item.stock_minimo;
        const badgeStock = `<span class="badge ${item.stock <= 0 ? "rojo" : stockBajo ? "amarillo" : "verde"}">${item.stock}</span>`;
        const celdaAcciones = modoEdicionInventario
        ? `
        <td data-label="Acciones" class="col-acciones">
        <div style="display:flex; gap:4px;">
        <button type="button" class="btn-secundario btn-sm" onclick="abrirModalProducto('${escaparHtml(item.id)}')">✏️</button>
        <button type="button" class="btn-rojo btn-sm" onclick="eliminarProducto('${escaparHtml(item.id)}')">🗑️</button>
        </div>
        </td>
        `
        : "";

        return `
        <tr>
        <td data-label="Código">${escaparHtml(item.codigo || "-")}</td>
        <td data-label="Nombre / Pieza Hecha"><strong>${escaparHtml(item.nombre || "-")}</strong></td>
        <td data-label="Costo Unit.">${formatearMoneda(item.costo)}${item.precio_es_estimado ? ` <span class="badge badge-pendiente-precio">estimado</span>` : ""}</td>
        <td data-label="Precio Venta"><strong>${formatearMoneda(item.precio)}</strong></td>
        <td data-label="Se vende por">${escaparHtml(item.unidad || "pieza")}</td>
        <td data-label="Stock Actual">${badgeStock}</td>
        <td data-label="Stock Mínimo">${item.stock_minimo}</td>
        ${celdaAcciones}
        </tr>
        `;
    })
    .join("");
}

function abrirModalProducto(id = null) {
    document.getElementById("form-producto")?.reset();
    const item = id ? (inventarioCache || []).find((p) => String(p.id) === String(id)) : null;

    document.getElementById("titulo-modal-producto").textContent = item
    ? `Editar Pieza: ${item.nombre}`
    : "Nuevo Producto / Pieza de Inventario";
    document.getElementById("prod-id").value = item ? item.id : "";
    document.getElementById("prod-codigo").value = item?.codigo || "";
    document.getElementById("prod-nombre").value = item?.nombre || "";
    document.getElementById("prod-costo").value = item?.costo ?? 0;
    document.getElementById("prod-precio").value = item?.precio ?? 0;
    document.getElementById("prod-stock").value = item?.stock ?? 0;
    document.getElementById("prod-stock-min").value = item?.stock_minimo ?? 0;
    document.getElementById("prod-unidad").innerHTML = opcionesUnidadHtml(item?.unidad || "pieza", false);
    document.getElementById("prod-precio-estimado").checked = Boolean(item?.precio_es_estimado);

    abrirModal("modal-producto");
}

async function guardarProducto(e) {
    e.preventDefault();
    const id = document.getElementById("prod-id")?.value || null;
    const payload = normalizarProducto({
        id,
        codigo: (document.getElementById("prod-codigo")?.value || "").trim(),
                                       nombre: (document.getElementById("prod-nombre")?.value || "").trim(),
                                       costo: parseFloat(document.getElementById("prod-costo")?.value) || 0,
                                       precio: parseFloat(document.getElementById("prod-precio")?.value) || 0,
                                       stock: parseInt(document.getElementById("prod-stock")?.value, 10) || 0,
                                       stock_minimo: parseInt(document.getElementById("prod-stock-min")?.value, 10) || 0,
                                       unidad: document.getElementById("prod-unidad")?.value || "pieza",
                                       precio_es_estimado: Boolean(document.getElementById("prod-precio-estimado")?.checked),
    });

    const esEdicion = Boolean(id);
    const endpoint = esEdicion ? `/inventario/${id}` : "/inventario";
    const method = esEdicion ? "PUT" : "POST";

    let okOnline = false;
    if (navigator.onLine && token) {
        try {
            const res = await apiFetch(endpoint, { method, body: JSON.stringify(payload) });
            if (res.ok) okOnline = true;
        } catch (_) {}
    }

    if (!okOnline) {
        const localObj = { ...payload, id: payload.id || `local-${Date.now()}` };
        const idx = inventarioCache.findIndex((x) => String(x.id) === String(localObj.id));
        if (idx >= 0) inventarioCache[idx] = localObj;
        else inventarioCache.unshift(localObj);
        guardarCacheLocal("inventario", inventarioCache);
        encolarOperacionOffline({
            endpoint,
            method,
            body: payload,
            descripcion: `${esEdicion ? "Actualizar" : "Crear"} producto ${payload.nombre}`,
        });
    }

    cerrarModal("modal-producto");
    if (okOnline) await cargarInventario();
    else {
        actualizarDatalistsGlobales();
        renderizarInventario();
    }
}

async function eliminarProducto(id) {
    if (!confirm("¿Eliminar esta pieza del inventario?")) return;
    inventarioCache = (inventarioCache || []).filter((x) => String(x.id) !== String(id));
    guardarCacheLocal("inventario", inventarioCache);
    renderizarInventario();

    if (!String(id).startsWith("local-")) {
        const endpoint = `/inventario/${id}`;
        if (navigator.onLine && token) {
            try {
                await apiFetch(endpoint, { method: "DELETE" });
            } catch (_) {
                encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Eliminar producto #${id}` });
            }
        } else {
            encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Eliminar producto #${id}` });
        }
    }
}

/* ==================== MATERIALES (cm² / PLACAS / PEDACERÍA) ==================== */
async function cargarMateriales() {
    try {
        if (navigator.onLine && token) {
            const res = await apiFetch("/materiales");
            if (res.ok) {
                const data = await res.json();
                const lista = Array.isArray(data) ? data : data.materiales || [];
                materialesCache = lista.map(normalizarMaterial);
                guardarCacheLocal("materiales", materialesCache);
            }
        }
    } catch (_) {
        if (!materialesCache.length) {
            materialesCache = cargarCacheLocal("materiales", []).map(normalizarMaterial);
        }
    }

    actualizarDatalistsGlobales();
    renderizarMateriales();
    if (typeof renderizarNotificaciones === "function") {
        renderizarNotificaciones();
    }
}

// El formulario cambia según la unidad: placas (ancho × alto) o presentación (1 L, 5000 cm…).
function actualizarCamposUnidadMaterial() {
    const unidad = document.getElementById("mat-unidad")?.value || "cm2";
    const esArea = esUnidadArea(unidad);
    document.getElementById("mat-bloque-contenido")?.classList.toggle("oculto", esArea);
    document.getElementById("mat-ancho")?.closest(".fila-form")?.classList.toggle("oculto", !esArea);
    const et = document.getElementById("mat-etiqueta-contenido");
    if (et) et.textContent = `Cuánto trae una presentación (${unidad})`;
    const etStock = document.querySelector('label[for="mat-stock"]');
    if (etStock) etStock.textContent = esArea ? "Stock actual (placas enteras)" : `Stock actual (${unidad})`;
    const etCosto = document.querySelector('label[for="mat-costo-placa"]');
    if (etCosto) etCosto.textContent = esArea ? "Costo de la placa ($)" : "Costo de una presentación ($)";
    recalcularCalculoMaterialModal();
}

function recalcularCalculoMaterialModal() {
    const ancho = parseFloat(document.getElementById("mat-ancho")?.value) || 0;
    const alto = parseFloat(document.getElementById("mat-alto")?.value) || 0;
    const costoPlaca = parseFloat(document.getElementById("mat-costo-placa")?.value) || 0;
    const area = calcularAreaCm2(ancho, alto);
    const costoCm2 = area > 0 ? (costoPlaca / area) * MULTIPLICADOR_COSTO_CM2 : 0;

    const elArea = document.getElementById("mat-area-total");
    const elCostoCm2 = document.getElementById("mat-costo-cm2");
    if (elArea) elArea.value = `${area.toFixed(1)} cm²`;
    if (elCostoCm2) elCostoCm2.value = `$${costoCm2.toFixed(4)} (×2)`;
}

function renderizarMateriales() {
    const tbody = document.getElementById("lista-materiales");
    if (!tbody) return;

    const q = (document.getElementById("filtro-mat-busqueda")?.value || "").trim().toLowerCase();
    const qLugar = (document.getElementById("filtro-mat-lugar")?.value || "").trim();

    // Lo que aún no se compra (material nuevo) está en Compras, no aquí.
    const filtrados = (materialesCache || []).filter((mat) => {
        if (mat.en_catalogo === false) return false;
        if (q) {
            const dims = formatearMedidasCm(mat.ancho_cm, mat.alto_cm, mat.medidas);
            const texto = `${mat.codigo || ""} ${mat.nombre || ""} ${mat.proveedor || ""} ${dims} ${mat.link || ""}`.toLowerCase();
            if (!texto.includes(q)) return false;
        }
        if (!coincideLugar(mat.lugar, qLugar)) return false;
        return true;
    });

    document.querySelectorAll("#tab-materiales .col-acciones").forEach((th) => {
        th.classList.toggle("oculto", !modoEdicionMateriales);
    });

    if (!filtrados.length) {
        tbody.innerHTML = `<tr><td colspan="12" class="texto-suave">No hay materiales registrados.</td></tr>`;
        return;
    }

    tbody.innerHTML = filtrados
    .map((mat) => {
        const stockBajo = mat.stock_minimo > 0 && mat.stock <= mat.stock_minimo;
        const textoStock = esUnidadArea(mat.unidad) ? `${mat.stock} placa(s)` : formatearCantidadUnidad(mat.stock, mat.unidad);
        // Lo apartado para tickets es solo lo que usan; el resto de la placa sigue libre.
        const libre = esUnidadArea(mat.unidad)
            ? (mat.area_fisica_cm2 != null ? `<div><small class="texto-suave">Libre ${Number(mat.area_disponible_cm2 || 0).toLocaleString("es-MX")} de ${Number(mat.area_fisica_cm2 || 0).toLocaleString("es-MX")} cm²${mat.area_reservada_cm2 ? ` · apartado ${Number(mat.area_reservada_cm2).toLocaleString("es-MX")}` : ""}</small></div>` : "")
            : (mat.reservado ? `<div><small class="texto-suave">Libre ${escaparHtml(formatearCantidadUnidad(mat.disponible, mat.unidad))} · apartado ${escaparHtml(formatearCantidadUnidad(mat.reservado, mat.unidad))}</small></div>` : "");
        const badgeStock = `<span class="badge ${mat.stock <= 0 ? "rojo" : stockBajo ? "amarillo" : "verde"}">${escaparHtml(textoStock)}</span>`;
        const badgePed = mat.es_pedaceria
        ? ` <span class="badge azul">Pedacería</span>`
        : "";
        const botonesEdicion = modoEdicionMateriales
        ? `
        <button type="button" class="btn-secundario btn-sm" onclick="abrirModalMaterial('${escaparHtml(mat.id)}')">✏️</button>
        <button type="button" class="btn-rojo btn-sm" onclick="eliminarMaterial('${escaparHtml(mat.id)}')">🗑️</button>
        `
        : "";

        return `
        <tr>
        <td data-label="Código">${escaparHtml(mat.codigo || "-")}</td>
        <td data-label="Material"><strong>${escaparHtml(mat.nombre || "-")}</strong>${badgePed}</td>
        <td data-label="Proveedor">${mat.proveedor ? escaparHtml(mat.proveedor) : `<span class="badge amarillo">Pendiente</span>`}</td>
        <td data-label="Se mide en">${escaparHtml(textoUnidad(mat.unidad))}</td>
        <td data-label="Presentación">${esUnidadArea(mat.unidad) ? escaparHtml(formatearMedidasCm(mat.ancho_cm, mat.alto_cm, mat.medidas)) + (mat.area_cm2 > 0 ? ` <small class="texto-suave">(${mat.area_cm2.toFixed(0)} cm²)</small>` : "") : escaparHtml(formatearCantidadUnidad(presentacionMaterial(mat), mat.unidad))}</td>
        <td data-label="Costo presentación">${formatearMoneda(mat.costo_placa)}${mat.precio_es_estimado ? ` <span class="badge badge-pendiente-precio">estimado</span>` : ""}</td>
        <td data-label="Costo por unidad"><strong>$${costoUnitarioMaterial(mat).toFixed(esUnidadArea(mat.unidad) ? 4 : 2)}</strong> <small class="texto-suave">/ ${escaparHtml(textoUnidad(mat.unidad))}</small></td>
        <td data-label="Stock Actual">${badgeStock}${libre}</td>
        <td data-label="Stock Mínimo">${mat.stock_minimo}</td>
        <td data-label="Lugar">${renderLugarHtml(mat.lugar)}</td>
        <td data-label="Link">${renderLinkHtml(mat.link, "🔗 Enlace")}</td>
        <td data-label="Acciones">
        <div style="display:flex; gap:4px; flex-wrap:wrap;">
        <button type="button" class="btn-verde btn-sm" onclick="abrirCompraDesdeMaterial('${escaparHtml(mat.id)}')">🛒 Comprar</button>
        <button type="button" class="btn-secundario btn-sm" title="Placas y pedacería" onclick="abrirModalPlacas('${escaparHtml(mat.id)}')">🪵 Placas</button>
        ${botonesEdicion}
        </div>
        </td>
        </tr>
        `;
    })
    .join("");
}

function abrirModalMaterial(id = null) {
    document.getElementById("form-material")?.reset();
    const mat = id ? (materialesCache || []).find((m) => String(m.id) === String(id)) : null;

    document.getElementById("titulo-modal-material").textContent = mat
    ? `Editar Material: ${mat.nombre}`
    : "Nuevo Material / Placa (cm²)";
    document.getElementById("mat-id").value = mat ? mat.id : "";
    document.getElementById("mat-codigo").value = mat?.codigo || "";
    document.getElementById("mat-nombre").value = mat?.nombre || "";
    document.getElementById("mat-ancho").value = mat?.ancho_cm ?? 0;
    document.getElementById("mat-alto").value = mat?.alto_cm ?? 0;
    document.getElementById("mat-costo-placa").value = mat?.costo_placa ?? 0;
    document.getElementById("mat-stock").value = mat?.stock ?? 0;
    document.getElementById("mat-unidad").innerHTML = opcionesUnidadHtml(mat?.unidad || "cm2");
    document.getElementById("mat-contenido").value = mat?.contenido ?? 1;
    document.getElementById("mat-proveedor").value = mat?.proveedor || "";
    document.getElementById("mat-precio-estimado").checked = Boolean(mat?.precio_es_estimado);
    actualizarCamposUnidadMaterial();
    document.getElementById("mat-stock-min").value = mat?.stock_minimo ?? 0;
    escribirParametrosAcomodoMaterial(mat);
    document.getElementById("mat-lugar").value = mat?.lugar || "";
    document.getElementById("mat-link").value = mat?.link || "";

    recalcularCalculoMaterialModal();
    abrirModal("modal-material");
}

async function guardarMaterial(e) {
    e.preventDefault();
    const id = document.getElementById("mat-id")?.value || null;
    const ancho_cm = parseFloat(document.getElementById("mat-ancho")?.value) || 0;
    const alto_cm = parseFloat(document.getElementById("mat-alto")?.value) || 0;
    const costo_placa = parseFloat(document.getElementById("mat-costo-placa")?.value) || 0;

    const payload = normalizarMaterial({
        id,
        codigo: (document.getElementById("mat-codigo")?.value || "").trim(),
                                       nombre: (document.getElementById("mat-nombre")?.value || "").trim(),
                                       ancho_cm,
                                       alto_cm,
                                       costo_placa,
                                       unidad: document.getElementById("mat-unidad")?.value || "cm2",
                                       contenido: parseFloat(document.getElementById("mat-contenido")?.value) || null,
                                       proveedor: (document.getElementById("mat-proveedor")?.value || "").trim(),
                                       precio_es_estimado: Boolean(document.getElementById("mat-precio-estimado")?.checked),
                                       stock: parseFloat(document.getElementById("mat-stock")?.value) || 0,
                                       stock_minimo: parseFloat(document.getElementById("mat-stock-min")?.value) || 0,
                                       lugar: (document.getElementById("mat-lugar")?.value || "").trim(),
                                       link: (document.getElementById("mat-link")?.value || "").trim(),
                                       ...leerParametrosAcomodoMaterial(),
    });

    const esEdicion = Boolean(id);
    const endpoint = esEdicion ? `/materiales/${id}` : "/materiales";
    const method = esEdicion ? "PUT" : "POST";

    let okOnline = false;
    if (navigator.onLine && token) {
        try {
            const res = await apiFetch(endpoint, { method, body: JSON.stringify(payload) });
            if (res.ok) okOnline = true;
        } catch (_) {}
    }

    if (!okOnline) {
        const localObj = { ...payload, id: payload.id || `local-${Date.now()}` };
        const idx = materialesCache.findIndex((x) => String(x.id) === String(localObj.id));
        if (idx >= 0) materialesCache[idx] = localObj;
        else materialesCache.unshift(localObj);
        guardarCacheLocal("materiales", materialesCache);
        encolarOperacionOffline({
            endpoint,
            method,
            body: payload,
            descripcion: `${esEdicion ? "Actualizar" : "Crear"} material ${payload.nombre}`,
        });
    }

    cerrarModal("modal-material");
    if (okOnline) await cargarMateriales();
    else {
        actualizarDatalistsGlobales();
        renderizarMateriales();
    }
}

async function eliminarMaterial(id) {
    if (!confirm("¿Eliminar este material del catálogo?")) return;
    materialesCache = (materialesCache || []).filter((x) => String(x.id) !== String(id));
    guardarCacheLocal("materiales", materialesCache);
    renderizarMateriales();

    if (!String(id).startsWith("local-")) {
        const endpoint = `/materiales/${id}`;
        if (navigator.onLine && token) {
            try {
                await apiFetch(endpoint, { method: "DELETE" });
            } catch (_) {
                encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Eliminar material #${id}` });
            }
        } else {
            encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Eliminar material #${id}` });
        }
    }
}

/* ==================== PROVEEDORES ==================== */
async function cargarProveedores() {
    try {
        if (navigator.onLine && token) {
            const res = await apiFetch("/proveedores");
            if (res.ok) {
                const data = await res.json();
                const lista = Array.isArray(data) ? data : data.proveedores || [];
                proveedoresCache = lista.map(normalizarProveedor);
                window.proveedoresCostosCache = proveedoresCache;
                guardarCacheLocal("proveedores", proveedoresCache);
            }
        }
    } catch (_) {
        if (!proveedoresCache.length) {
            proveedoresCache = cargarCacheLocal("proveedores", []).map(normalizarProveedor);
            window.proveedoresCostosCache = proveedoresCache;
        }
    }

    actualizarDatalistsGlobales();
    renderizarProveedores();
}

function renderizarProveedores() {
    const tbody = document.getElementById("lista-proveedores");
    if (!tbody) return;

    const q = (document.getElementById("filtro-prov-busqueda")?.value || "").trim().toLowerCase();
    const qLugar = (document.getElementById("filtro-prov-lugar")?.value || "").trim();

    const filtrados = (proveedoresCache || []).filter((p) => {
        if (q) {
            const dims = formatearMedidasCm(p.ancho_cm, p.alto_cm, p.medidas);
            const texto = `${p.proveedor || ""} ${p.articulo || ""} ${p.telefono || ""} ${dims} ${p.link || ""}`.toLowerCase();
            if (!texto.includes(q)) return false;
        }
        if (!coincideLugar(p.lugar, qLugar)) return false;
        return true;
    });

    if (!filtrados.length) {
        tbody.innerHTML = `<tr><td colspan="11" class="texto-suave">No hay registros de proveedores.</td></tr>`;
        return;
    }

    tbody.innerHTML = filtrados
    .map(
        (p) => `
        <tr>
        <td data-label="Proveedor"><strong>${p.proveedor ? escaparHtml(p.proveedor) : `<span class="badge amarillo">Pendiente</span>`}</strong></td>
        <td data-label="Artículo / Material">${escaparHtml(p.articulo || "-")}</td>
        <td data-label="Teléfono">${escaparHtml(p.telefono || "-")}</td>
        <td data-label="Se mide en">${escaparHtml(textoUnidad(p.unidad))}</td>
        <td data-label="Presentación">${esUnidadArea(p.unidad) ? escaparHtml(formatearMedidasCm(p.ancho_cm, p.alto_cm, p.medidas)) : escaparHtml(formatearCantidadUnidad(Number(p.contenido) > 0 ? p.contenido : 1, p.unidad))}</td>
        <td data-label="Por paquete">${p.cantidad}${p.es_paquete ? ` <small class="texto-suave">(Paquete)</small>` : ""}</td>
        <td data-label="Precio Unit.">${formatearMoneda(p.precio_unitario)}</td>
        <td data-label="Precio Total"><strong>${formatearMoneda(p.precio_total)}</strong></td>
        <td data-label="Lugar">${renderLugarHtml(p.lugar)}</td>
        <td data-label="Link">${renderLinkHtml(p.link, "🔗 Enlace")}</td>
        <td data-label="Acciones">
        <div style="display:flex; gap:4px; flex-wrap:wrap;">
        <button type="button" class="btn-verde btn-sm" title="Deja una compra pendiente con estos datos" onclick="compraDesdeProveedor('${escaparHtml(p.id)}', false)">🛒 Agregar compra</button>
        <button type="button" class="btn-primario btn-sm" title="Ya lo compraste: suma al stock del material y registra la compra" onclick="compraDesdeProveedor('${escaparHtml(p.id)}', true)">📦 Agregar a material</button>
        ${modoEdicionProveedores ? `
        <button type="button" class="btn-secundario btn-sm" onclick="abrirModalProveedor('${escaparHtml(p.id)}')">✏️</button>
        <button type="button" class="btn-rojo btn-sm" onclick="eliminarProveedor('${escaparHtml(p.id)}')">🗑️</button>` : ""}
        </div>
        </td>
        </tr>
        `
    )
    .join("");
}

function abrirModalProveedor(id = null) {
    document.getElementById("form-proveedor")?.reset();
    const p = id ? (proveedoresCache || []).find((x) => String(x.id) === String(id)) : null;
    const set = (campo, v) => {
        const el = document.getElementById(campo);
        if (el) el.value = v ?? "";
    };
    document.getElementById("titulo-modal-proveedor").textContent = p ? `Editar: ${p.proveedor || "Proveedor"} — ${p.articulo || ""}` : "Registrar Costo de Proveedor";
    set("prov-id", p?.id || "");
    set("prov-nombre", p?.proveedor);
    set("prov-articulo", p?.articulo);
    set("prov-telefono", p?.telefono);
    set("prov-ancho", p?.ancho_cm ?? 0);
    set("prov-alto", p?.alto_cm ?? 0);
    set("prov-cantidad", p?.cantidad ?? 1);
    const selU = document.getElementById("prov-unidad");
    if (selU) selU.innerHTML = opcionesUnidadHtml(esUnidadArea(p?.unidad) ? "cm2" : p?.unidad || "cm2");
    set("prov-contenido", p?.contenido ?? 1);
    set("prov-precio-unitario", p?.precio_unitario ?? 0);
    actualizarCamposUnidadProveedor();
    set("prov-lugar", p?.lugar);
    set("prov-link", p?.link);
    abrirModal("modal-proveedor");
}

// Igual que en Materiales: placas (ancho × alto) o presentación (1 L, 5000 cm, 100 piezas…).
function actualizarCamposUnidadProveedor() {
    const unidad = document.getElementById("prov-unidad")?.value || "cm2";
    const esArea = esUnidadArea(unidad);
    document.querySelectorAll(".prov-bloque-area").forEach((el) => el.classList.toggle("oculto", !esArea));
    document.getElementById("prov-bloque-contenido")?.classList.toggle("oculto", esArea);
    const et = document.getElementById("prov-etiqueta-contenido");
    if (et) et.textContent = `Cuánto trae una presentación (${unidad})`;
    const etCant = document.getElementById("prov-etiqueta-cantidad");
    if (etCant) etCant.textContent = esArea ? "Placas por paquete *" : "Presentaciones por paquete *";
    const etPrecio = document.getElementById("prov-etiqueta-precio");
    if (etPrecio) etPrecio.textContent = esArea ? "Precio por placa ($) *" : "Precio por presentación ($) *";
}

async function guardarProveedor(e) {
    e.preventDefault();
    const id = document.getElementById("prov-id")?.value || null;
    const payload = normalizarProveedor({
        proveedor: (document.getElementById("prov-nombre")?.value || "").trim(),
        articulo: (document.getElementById("prov-articulo")?.value || "").trim(),
        telefono: (document.getElementById("prov-telefono")?.value || "").trim(),
        ancho_cm: esUnidadArea(document.getElementById("prov-unidad")?.value) ? parseFloat(document.getElementById("prov-ancho")?.value) || 0 : 0,
        alto_cm: esUnidadArea(document.getElementById("prov-unidad")?.value) ? parseFloat(document.getElementById("prov-alto")?.value) || 0 : 0,
        cantidad: parseFloat(document.getElementById("prov-cantidad")?.value) || 1,
        unidad: document.getElementById("prov-unidad")?.value || "cm2",
        contenido: esUnidadArea(document.getElementById("prov-unidad")?.value) ? null : parseFloat(document.getElementById("prov-contenido")?.value) || 1,
        precio_unitario: parseFloat(document.getElementById("prov-precio-unitario")?.value) || 0,
        lugar: (document.getElementById("prov-lugar")?.value || "").trim(),
        link: (document.getElementById("prov-link")?.value || "").trim(),
    });
    if (id) payload.precio_total = 0; // el servidor lo recalcula con cantidad × precio
    const endpoint = id ? `/proveedores/${id}` : "/proveedores";
    const method = id ? "PUT" : "POST";

    let okOnline = false;
    if (navigator.onLine && token) {
        try {
            const res = await apiFetch(endpoint, { method, body: JSON.stringify(payload) });
            if (res.ok) okOnline = true;
        } catch (_) {}
    }

    if (!okOnline) {
        const localObj = { ...payload, id: id || `local-${Date.now()}` };
        const idx = proveedoresCache.findIndex((x) => String(x.id) === String(localObj.id));
        if (idx >= 0) proveedoresCache[idx] = localObj;
        else proveedoresCache.unshift(localObj);
        window.proveedoresCostosCache = proveedoresCache;
        guardarCacheLocal("proveedores", proveedoresCache);
        encolarOperacionOffline({
            endpoint,
            method,
            body: payload,
            descripcion: `${id ? "Editar" : "Registrar"} proveedor ${payload.proveedor || "Sin proveedor"} — ${payload.articulo}`,
        });
    }

    cerrarModal("modal-proveedor");
    if (okOnline) await cargarProveedores();
    else {
        actualizarDatalistsGlobales();
        renderizarProveedores();
    }
}

// "Agregar compra" (queda pendiente) o "Agregar a material" (ya se compró: suma al stock).
// Siempre pide confirmar, para no registrar compras ni stock por error.
async function compraDesdeProveedor(id, enStock) {
    const p = (proveedoresCache || []).find((x) => String(x.id) === String(id));
    if (!p) return;
    const unidad = textoUnidad(p.unidad);
    const cantTxt = prompt(
        enStock
            ? `📦 Agregar a material: ${p.articulo}\nProveedor: ${p.proveedor || "-"}\n\n¿Cuántas presentaciones compraste? (placas, botellas, rollos…)`
            : `🛒 Agregar compra: ${p.articulo}\nProveedor: ${p.proveedor || "-"}\n\n¿Cuántas presentaciones hay que comprar?`,
        "1"
    );
    if (cantTxt == null) return;
    const cantidad = parseFloat(String(cantTxt).replace(",", "."));
    if (!(cantidad > 0)) return alert("Escribe una cantidad mayor a 0.");
    const total = cantidad * (Number(p.precio_unitario) || 0);
    const confirmado = confirm(
        enStock
            ? `¿Confirmas que YA compraste ${cantidad} de "${p.articulo}" a ${p.proveedor || "este proveedor"} por ${formatearMoneda(total)}?\n\nSe sumará al stock del material y quedará registrada la compra.`
            : `¿Agregar a Compras ${cantidad} de "${p.articulo}" (${unidad}) con ${p.proveedor || "este proveedor"}, aprox. ${formatearMoneda(total)}?\n\nQuedará como pendiente.`
    );
    if (!confirmado) return;
    const endpoint = `/proveedores/${id}/compra`;
    const body = { cantidad, en_stock: enStock };
    let ok = false;
    if (estaEnLinea()) {
        try {
            const res = await apiFetch(endpoint, { method: "POST", body: JSON.stringify(body) });
            if (!res.ok) return alert(await leerError(res));
            ok = true;
        } catch (_) {}
    }
    if (!ok) {
        encolarOperacionOffline({ endpoint, method: "POST", body, descripcion: `${enStock ? "Agregar a material" : "Agregar compra"}: ${cantidad} × ${p.articulo}` });
    }
    mostrarAvisoSistema(enStock ? "Agregado al stock" : "Compra agregada", `${cantidad} × ${p.articulo}${ok ? "" : " (se subirá al volver la conexión)"}`);
    if (ok) {
        await Promise.allSettled([cargarMateriales(), cargarProveedores(), typeof cargarCompras === "function" ? cargarCompras() : null]);
    }
}

async function eliminarProveedor(id) {
    if (!confirm("¿Eliminar este registro de proveedor?")) return;
    proveedoresCache = (proveedoresCache || []).filter((x) => String(x.id) !== String(id));
    window.proveedoresCostosCache = proveedoresCache;
    guardarCacheLocal("proveedores", proveedoresCache);
    renderizarProveedores();

    if (!String(id).startsWith("local-")) {
        const endpoint = `/proveedores/${id}`;
        if (navigator.onLine && token) {
            try {
                await apiFetch(endpoint, { method: "DELETE" });
            } catch (_) {
                encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Eliminar proveedor #${id}` });
            }
        } else {
            encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Eliminar proveedor #${id}` });
        }
    }
}

function inicializarCatalogo() {
    document.getElementById("btn-toggle-edit-inventario")?.addEventListener("click", (e) => {
        modoEdicionInventario = !modoEdicionInventario;
        e.currentTarget.textContent = modoEdicionInventario
        ? "🔒 Desactivar Modo Edición"
        : "✏️ Activar Modo Edición";
        document.getElementById("btn-nuevo-producto")?.classList.toggle("oculto", !modoEdicionInventario);
        renderizarInventario();
    });

    document.getElementById("btn-nuevo-producto")?.addEventListener("click", () => abrirModalProducto(null));
    document.getElementById("form-producto")?.addEventListener("submit", guardarProducto);
    ["filtro-inv-busqueda", "filtro-inv-lugar"].forEach((id) => {
        document.getElementById(id)?.addEventListener("input", renderizarInventario);
    });

    document.getElementById("btn-toggle-edit-materiales")?.addEventListener("click", (e) => {
        modoEdicionMateriales = !modoEdicionMateriales;
        e.currentTarget.textContent = modoEdicionMateriales
        ? "🔒 Desactivar Modo Edición"
        : "✏️ Activar Modo Edición";
        document.getElementById("btn-nuevo-material")?.classList.toggle("oculto", !modoEdicionMateriales);
        renderizarMateriales();
    });

    document.getElementById("btn-nuevo-material")?.addEventListener("click", () => abrirModalMaterial(null));
    document.getElementById("form-material")?.addEventListener("submit", guardarMaterial);
    ["mat-ancho", "mat-alto", "mat-costo-placa"].forEach((id) => {
        document.getElementById(id)?.addEventListener("input", recalcularCalculoMaterialModal);
    });
    ["filtro-mat-busqueda", "filtro-mat-lugar"].forEach((id) => {
        document.getElementById(id)?.addEventListener("input", renderizarMateriales);
    });

    document.getElementById("mat-unidad")?.addEventListener("change", actualizarCamposUnidadMaterial);
    document.getElementById("prov-unidad")?.addEventListener("change", actualizarCamposUnidadProveedor);
    document.getElementById("btn-toggle-edit-proveedores")?.addEventListener("click", (e) => {
        modoEdicionProveedores = !modoEdicionProveedores;
        e.currentTarget.textContent = modoEdicionProveedores ? "🔒 Desactivar Modo Edición" : "✏️ Activar Modo Edición";
        renderizarProveedores();
    });
    document.getElementById("btn-nuevo-proveedor-item")?.addEventListener("click", () => abrirModalProveedor());
    document.getElementById("form-proveedor")?.addEventListener("submit", guardarProveedor);
    ["filtro-prov-busqueda", "filtro-prov-lugar"].forEach((id) => {
        document.getElementById(id)?.addEventListener("input", renderizarProveedores);
    });
}


// Parámetros de acomodo por material: vacío significa "usar el valor general de configuración".
function leerParametrosAcomodoMaterial() {
    const num = (id) => {
        const v = (document.getElementById(id)?.value || "").trim();
        return v === "" ? null : Number(v);
    };
    return {
        margen_borde_mm: num("mat-margen"),
        separacion_mm: num("mat-separacion"),
        rotaciones: document.getElementById("mat-rotaciones")?.value || null,
        segundos_acomodo: num("mat-segundos"),
        tamano_merma_mm: num("mat-merma-lado"),
        merma_area_cm2: num("mat-merma-area"),
        color_relleno: document.getElementById("mat-color")?.value || "#d9b38c",
    };
}

function escribirParametrosAcomodoMaterial(mat) {
    const poner = (id, v) => {
        const el = document.getElementById(id);
        if (el) el.value = v == null ? "" : v;
    };
    poner("mat-margen", mat?.margen_borde_mm);
    poner("mat-separacion", mat?.separacion_mm);
    poner("mat-rotaciones", mat?.rotaciones || "");
    poner("mat-segundos", mat?.segundos_acomodo);
    poner("mat-merma-lado", mat?.tamano_merma_mm);
    poner("mat-merma-area", mat?.merma_area_cm2);
    poner("mat-color", mat?.color_relleno || "#d9b38c");
}
