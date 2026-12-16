// Notificaciones y alertas operativas (tickets, entregas, correcciones, compras urgentes y stock bajo)
const CLAVE_NOTIF_LEIDAS = "pos_laser_v2_notif_leidas";

function obtenerIdsNotifLeidas() {
    try {
        const raw = localStorage.getItem(CLAVE_NOTIF_LEIDAS);
        const arr = raw ? JSON.parse(raw) : [];
        return new Set(Array.isArray(arr) ? arr.map(String) : []);
    } catch (_) {
        return new Set();
    }
}

function guardarIdsNotifLeidas(setIds) {
    try {
        localStorage.setItem(CLAVE_NOTIF_LEIDAS, JSON.stringify(Array.from(setIds)));
    } catch (_) {}
}

function generarAlertasOperativasLocales() {
    const alertas = [];
    const hoy = new Date();
    hoy.setHours(0, 0, 0, 0);

    // 1. Compras pendientes (Para pedidos urgentes y falta en stock)
    (comprasCache || []).forEach((c) => {
        if (c.estado === "comprado") return;
        const prio = typeof inferirPrioridadCompra === "function" ? inferirPrioridadCompra(c) : (c.prioridad || "urgente_pedido");
        const esUrgente = prio === "urgente_pedido";
        const refTk = c.ticket_folio ? ` · Ticket ${c.ticket_folio}` : "";
        alertas.push({
            id: `comp-pend-${c.id}`,
            titulo: esUrgente
            ? `🚨 Pedido urgente: ${c.articulo || "Material"}`
            : `📦 Falta en stock: ${c.articulo || "Material"}`,
            detalle: `Cant: ${c.cantidad} ${c.unidad || ""}${refTk}${c.proveedor ? ` · Prov: ${c.proveedor}` : ""}`,
            nivel: esUrgente ? "rojo" : "amarillo",
        });
    });

    // 2. Tickets en Diseño, Corte, Corrección o próximos a entrega
    const estadosRequierenMaterial = new Set(["por_disenar", "por_cortar", "correccion"]);

    (ticketsCache || []).forEach((tk) => {
        const folio = tk.folio || `TK-${tk.id}`;
        const cliente = tk.cliente || "Sin cliente";

        if (tk.estado_produccion === "correccion") {
            alertas.push({
                id: `corr-${tk.id}`,
                titulo: `Ticket ${folio} en corrección`,
                detalle: `${cliente} — ${tk.descripcion || ""}`,
                nivel: "rojo",
            });
        }

        if (estadosRequierenMaterial.has(tk.estado_produccion)) {
            const comprasPend =
            typeof obtenerComprasPendientesTicket === "function"
            ? obtenerComprasPendientesTicket(tk.id, tk.folio)
            : [];
            if (comprasPend.length > 0) {
                const nombres = comprasPend.map((c) => c.articulo).filter(Boolean).join(", ");
                alertas.push({
                    id: `tk-mat-pend-${tk.id}-${tk.estado_produccion}`,
                    titulo: `🚨 Material pendiente en ${formatearEstado(tk.estado_produccion)}: ${folio}`,
                             detalle: `${cliente} — Falta comprar: ${nombres}`,
                             nivel: "rojo",
                });
            }
        }

        if (tk.fecha_evento && tk.estado_produccion !== "entregado") {
            const fEvento = new Date(`${String(tk.fecha_evento).slice(0, 10)}T00:00:00`);
            if (!Number.isNaN(fEvento.getTime())) {
                const diffDias = Math.round((fEvento - hoy) / (1000 * 60 * 60 * 24));
                if (diffDias <= 1) {
                    alertas.push({
                        id: `entrega-${tk.id}`,
                        titulo:
                        diffDias < 0
                        ? `Entrega vencida: ${folio}`
                        : diffDias === 0
                        ? `Entrega hoy: ${folio}`
                        : `Entrega mañana: ${folio}`,
                        detalle: `${cliente} (${formatearFechaCorta(tk.fecha_evento)})`,
                                 nivel: diffDias < 0 ? "rojo" : "amarillo",
                    });
                }
            }
        }
    });

    // 3. Stock bajo en Inventario
    (inventarioCache || []).forEach((item) => {
        const stock = Number(item.stock ?? 0);
        const min = Number(item.stock_minimo ?? item.stock_min ?? 0);
        if (min > 0 && stock <= min) {
            alertas.push({
                id: `inv-stock-${item.id}`,
                titulo: `Stock bajo en inventario: ${item.nombre || item.codigo || "Pieza"}`,
                detalle: `Actual: ${stock} / Mínimo: ${min}`,
                nivel: stock <= 0 ? "rojo" : "amarillo",
            });
        }
    });

    // 4. Stock bajo en Materiales
    (materialesCache || []).forEach((mat) => {
        const stock = Number(mat.stock ?? 0);
        const min = Number(mat.stock_minimo ?? mat.stock_min ?? 0);
        if (min > 0 && stock <= min) {
            alertas.push({
                id: `mat-stock-${mat.id}`,
                titulo: `Stock bajo en material: ${mat.nombre || mat.codigo || "Material"}`,
                detalle: `Actual: ${stock} / Mínimo: ${min}`,
                nivel: stock <= 0 ? "rojo" : "amarillo",
            });
        }
    });

    // 3. Pedacería sin usar: vuelve a avisar cada semana mientras haya pendientes por decidir.
    const sinUso = (typeof revisionPedaceria !== "undefined" && revisionPedaceria?.lista) || [];
    if (sinUso.length) {
        const semana = Math.floor(Date.now() / (7 * 86400000));
        alertas.push({
            id: `pedaceria-sin-uso-${semana}-${sinUso.length}`,
            titulo: `🧹 ${sinUso.length} pedacería(s) sin usar hace más de ${revisionPedaceria.dias} días`,
            detalle: "Decide qué se conserva, qué pasa a merma y qué se desecha.",
            nivel: "amarillo",
            accion: "abrirRevisionPedaceria()",
            accion_texto: "Revisar",
        });
    }

    return alertas;
}

function renderizarNotificaciones() {
    const lista = document.getElementById("lista-notificaciones");
    const badge = document.getElementById("badge-notif");
    const leidas = obtenerIdsNotifLeidas();

    const locales = generarAlertasOperativasLocales();
    const remotas = Array.isArray(notificacionesCache) ? notificacionesCache : [];

    const combinadas = [...remotas, ...locales].map((n, idx) => {
        const id = String(n.id ?? `notif-${idx}`);
        return {
            id,
            titulo: n.titulo || n.mensaje || "Aviso del sistema",
            detalle: n.detalle || "",
            nivel: n.nivel || "azul",
            accion: n.accion || "",
            accion_texto: n.accion_texto || "",
            leida: Boolean(n.leida) || leidas.has(id),
        };
    });

    const noLeidas = combinadas.filter((n) => !n.leida).length;

    if (badge) {
        badge.textContent = String(noLeidas);
        badge.classList.toggle("oculto", noLeidas === 0);
    }

    if (!lista) return;

    if (!combinadas.length) {
        lista.innerHTML = "<li>No hay notificaciones nuevas.</li>";
        return;
    }

    lista.innerHTML = combinadas
    .map(
        (n) => `
        <li style="opacity:${n.leida ? "0.6" : "1"};">
        <span class="badge ${escaparHtml(n.nivel)}">${escaparHtml(n.titulo)}</span>
        ${n.detalle ? `<span>${escaparHtml(n.detalle)}</span>` : ""}
        ${n.accion ? `<button type="button" class="btn-primario btn-sm" onclick="${n.accion}">${escaparHtml(n.accion_texto || "Abrir")}</button>` : ""}
        ${
            !n.leida
            ? `<button type="button" class="btn-secundario btn-sm" onclick="marcarNotificacionLeida('${escaparHtml(n.id)}')">✓ Leída</button>`
            : ""
        }
        </li>
        `
    )
    .join("");
}

function marcarNotificacionLeida(id) {
    const leidas = obtenerIdsNotifLeidas();
    leidas.add(String(id));
    guardarIdsNotifLeidas(leidas);
    renderizarNotificaciones();
}

function marcarTodasNotificacionesLeidas() {
    const leidas = obtenerIdsNotifLeidas();
    const locales = generarAlertasOperativasLocales();
    const remotas = Array.isArray(notificacionesCache) ? notificacionesCache : [];
    [...remotas, ...locales].forEach((n, idx) => {
        leidas.add(String(n.id ?? `notif-${idx}`));
    });
    guardarIdsNotifLeidas(leidas);
    renderizarNotificaciones();
}

async function cargarNotificaciones() {
    try {
        if (navigator.onLine && token) {
            const res = await apiFetch("/notificaciones");
            if (res.ok) {
                const data = await res.json();
                notificacionesCache = Array.isArray(data) ? data : data.notificaciones || [];
            }
            if (typeof cargarPedaceriaSinUso === "function") await cargarPedaceriaSinUso();
        }
    } catch (_) {}
    renderizarNotificaciones();
}

function inicializarNotificaciones() {
    document.getElementById("btn-notificaciones")?.addEventListener("click", () => {
        document.getElementById("panel-notificaciones")?.classList.toggle("oculto");
    });

    document
    .getElementById("btn-marcar-todas-leidas")
    ?.addEventListener("click", marcarTodasNotificacionesLeidas);
}
