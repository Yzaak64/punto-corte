// Modo sin conexión: caché local, cola de operaciones pendientes y sincronización con el servidor.
// Formato de cada operación en la cola (el que usan tickets.js, catalogo.js y compras-balance.js):
//   { endpoint: "/tickets", method: "POST", body: {...} | FormData, descripcion: "texto" }

const PREFIJO_CACHE = "pos_laser_v2_cache_";
const CLAVE_COLA_OFFLINE = "pos_laser_v2_cola_offline";
const CLAVE_COLA_RECHAZADAS = "pos_laser_v2_cola_rechazadas";
const CLAVE_MAPA_IDS = "pos_laser_v2_mapa_ids_locales";
const INTERVALO_REINTENTO_MS = 30000;

let servidorDisponible = true;
let sincronizandoCola = false;
let temporizadorSincronizacion = null;

// ---------------------------------------------------------------- caché local

function cargarCacheLocal(clave, valorPorDefecto = []) {
  try {
    const raw = localStorage.getItem(PREFIJO_CACHE + clave);
    if (raw == null) return valorPorDefecto;
    const datos = JSON.parse(raw);
    return datos ?? valorPorDefecto;
  } catch (_) {
    return valorPorDefecto;
  }
}

function guardarCacheLocal(clave, datos) {
  try {
    // Solo lo que el rol puede ver y de los últimos días (ver sesion-offline.js).
    const filtrados = typeof filtrarParaCache === "function" ? filtrarParaCache(clave, datos) : datos;
    localStorage.setItem(PREFIJO_CACHE + clave, JSON.stringify(filtrados ?? null));
  } catch (err) {
    console.warn("No se pudo guardar la caché local de " + clave + ":", err);
  }
}

// ---------------------------------------------------------------- cola

function leerListaLocal(clave) {
  try {
    const parsed = JSON.parse(localStorage.getItem(clave) || "[]");
    return Array.isArray(parsed) ? parsed : [];
  } catch (_) {
    return [];
  }
}

function obtenerColaOffline() {
  return leerListaLocal(CLAVE_COLA_OFFLINE);
}

function guardarColaOffline(cola) {
  try {
    localStorage.setItem(CLAVE_COLA_OFFLINE, JSON.stringify(cola || []));
  } catch (err) {
    console.warn("No se pudo guardar la cola offline:", err);
  }
  actualizarIndicadoresOffline();
}

function obtenerOperacionesRechazadas() {
  return leerListaLocal(CLAVE_COLA_RECHAZADAS);
}

function guardarOperacionesRechazadas(lista) {
  try {
    localStorage.setItem(CLAVE_COLA_RECHAZADAS, JSON.stringify((lista || []).slice(-50)));
  } catch (_) {}
}

function leerMapaIds() {
  try {
    return JSON.parse(localStorage.getItem(CLAVE_MAPA_IDS) || "{}") || {};
  } catch (_) {
    return {};
  }
}

function guardarMapaIds(mapa) {
  try {
    localStorage.setItem(CLAVE_MAPA_IDS, JSON.stringify(mapa || {}));
  } catch (_) {}
}

function archivoADataUrl(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = reject;
    reader.readAsDataURL(file);
  });
}

async function serializarFormData(fd) {
  const entradas = [];
  for (const [campo, valor] of fd.entries()) {
    if (typeof Blob !== "undefined" && valor instanceof Blob) {
      entradas.push({
        campo,
        tipo: "archivo",
        nombre: valor.name || "archivo.bin",
        mime: valor.type || "application/octet-stream",
        dataUrl: await archivoADataUrl(valor),
      });
    } else {
      entradas.push({ campo, tipo: "texto", valor: String(valor) });
    }
  }
  return entradas;
}

async function reconstruirFormData(entradas) {
  const fd = new FormData();
  for (const e of entradas || []) {
    if (e.tipo === "archivo") {
      const blob = await (await fetch(e.dataUrl)).blob();
      fd.append(e.campo, new File([blob], e.nombre, { type: e.mime || blob.type }));
    } else {
      fd.append(e.campo, e.valor);
    }
  }
  return fd;
}

// Guarda una operación para enviarla después. Acepta body como objeto, texto o FormData.
function encolarOperacionOffline(operacion = {}) {
  const item = {
    id: "op_" + Date.now() + "_" + Math.random().toString(36).slice(2, 8),
    creado_en: new Date().toISOString(),
    endpoint: operacion.endpoint || operacion.url || "/",
    method: (operacion.method || "POST").toUpperCase(),
    descripcion: operacion.descripcion || "",
    intentos: 0,
    ultimo_error: null,
    // Quién y cuándo lo hizo realmente: se manda al servidor para la bitácora.
    usuario: userName || "",
    sin_conexion: !estaEnLinea(),
  };

  const guardar = (extra) => {
    const cola = obtenerColaOffline();
    const nueva = { ...item, ...extra };
    // Editar algo que aún no se sube: se reemplaza la creación pendiente en vez de duplicarla.
    const idLocal = !nueva.esFormData && nueva.body && esIdLocal(nueva.body.id) ? String(nueva.body.id) : null;
    const previa = idLocal
      ? cola.findIndex((op) => op.method === "POST" && op.endpoint === nueva.endpoint && op.body && String(op.body.id) === idLocal)
      : -1;
    if (previa >= 0) cola[previa] = { ...nueva, id: cola[previa].id, creado_en: cola[previa].creado_en };
    else cola.push(nueva);
    guardarColaOffline(cola);
    programarSincronizacion(1500);
  };

  const body = operacion.body;
  if (typeof FormData !== "undefined" && body instanceof FormData) {
    // Los archivos se convierten a texto para poder guardarlos en el navegador.
    serializarFormData(body)
      .then((entradas) => guardar({ esFormData: true, body: entradas }))
      .catch((err) => console.error("No se pudo guardar el archivo en la cola offline:", err));
  } else if (typeof body === "string") {
    let parsed = body;
    try {
      parsed = JSON.parse(body);
    } catch (_) {}
    guardar({ esFormData: false, body: parsed });
  } else {
    let cuerpo = body ?? null;
    // Edición: se guardan los valores que había antes, para comparar campo por campo al sincronizar.
    if (cuerpo && (item.method === "PUT" || item.method === "PATCH") && !cuerpo._base && typeof baseParaEdicion === "function") {
      const base = baseParaEdicion(item.endpoint, cuerpo);
      if (base) cuerpo = { ...cuerpo, _base: base };
    }
    guardar({ esFormData: false, body: cuerpo });
  }
  return item;
}

function esIdLocal(valor) {
  return /^(local|mat|prov|prod|comp|gasto|tmp)-/i.test(String(valor || ""));
}

function aplicarMapaIds(texto, mapa) {
  let resultado = texto;
  for (const [local, real] of Object.entries(mapa)) {
    resultado = resultado.split(local).join(String(real));
  }
  return resultado;
}

function prepararCuerpoParaEnvio(body, mapa) {
  if (body == null) return null;
  const json = aplicarMapaIds(JSON.stringify(body), mapa);
  const obj = JSON.parse(json);
  // Un id local nunca se manda al servidor: el servidor asigna el definitivo.
  if (obj && typeof obj === "object" && !Array.isArray(obj) && esIdLocal(obj.id)) {
    delete obj.id;
  }
  return obj;
}

async function enviarOperacion(op, mapa) {
  const endpoint = aplicarMapaIds(op.endpoint, mapa);
  if (esIdLocal(endpoint.split("/").filter(Boolean).pop())) {
    // Edición o borrado de algo que nunca llegó al servidor: se marca como resuelto.
    return { ok: true, omitida: true };
  }

  const opciones = {
    method: op.method,
    headers: {
      "X-Op-Id": op.id,
      "X-Hora-Real": op.creado_en,
      "X-Origen": op.sin_conexion ? "sin_conexion" : "en_linea",
    },
  };
  if (op.method !== "GET" && op.method !== "DELETE" && op.body != null) {
    opciones.body = op.esFormData
      ? await reconstruirFormData(op.body)
      : JSON.stringify(prepararCuerpoParaEnvio(op.body, mapa));
  }

  const res = await apiFetch(endpoint, opciones);
  let datos = null;
  try {
    datos = await res.clone().json();
  } catch (_) {}
  return { ok: res.ok, status: res.status, datos, texto: res.ok ? "" : await res.text().catch(() => "") };
}

async function sincronizarColaOffline() {
  if (sincronizandoCola) return;
  const cola = obtenerColaOffline();
  if (cola.length === 0) {
    actualizarIndicadoresOffline();
    return;
  }

  sincronizandoCola = true;
  actualizarIndicadoresOffline();
  const mapa = leerMapaIds();
  const rechazadas = obtenerOperacionesRechazadas();
  const pendientes = [...cola];
  let subidas = 0;

  try {
    while (pendientes.length > 0) {
      const op = pendientes[0];
      let resultado;
      try {
        resultado = await enviarOperacion(op, mapa);
      } catch (err) {
        // Sin red o servidor caído: se detiene y se reintenta después, sin perder el orden.
        marcarServidor(false);
        op.intentos = (op.intentos || 0) + 1;
        op.ultimo_error = err.message;
        break;
      }

      marcarServidor(true);

      if (resultado.ok) {
        const idLocal = op.body && !op.esFormData ? op.body.id : null;
        const idReal = resultado.datos && (resultado.datos.id ?? resultado.datos.ticket_id);
        if (op.method === "POST" && esIdLocal(idLocal) && idReal != null) {
          mapa[idLocal] = idReal;
          guardarMapaIds(mapa);
        }
        // Compra de un material nuevo: el material temporal recibe su id definitivo.
        const matLocal = op.body && !op.esFormData ? op.body._material_local : null;
        if (esIdLocal(matLocal) && resultado.datos && resultado.datos.material_id != null) {
          mapa[matLocal] = resultado.datos.material_id;
          guardarMapaIds(mapa);
        }
        pendientes.shift();
        subidas += 1;
        continue;
      }

      if (resultado.status >= 500 || resultado.status === 408 || resultado.status === 429) {
        op.intentos = (op.intentos || 0) + 1;
        op.ultimo_error = "HTTP " + resultado.status;
        break;
      }

      // 4xx: el servidor rechazó los datos. Se aparta para revisarla y no bloquear el resto.
      rechazadas.push({ ...op, rechazada_en: new Date().toISOString(), error: `HTTP ${resultado.status}: ${resultado.texto}`.slice(0, 500) });
      pendientes.shift();
    }
  } finally {
    guardarOperacionesRechazadas(rechazadas);
    guardarColaOffline(pendientes);
    sincronizandoCola = false;
    actualizarIndicadoresOffline();
  }

  if (subidas > 0 && pendientes.length === 0) {
    await recargarDatosTrasSincronizar();
    if (typeof mostrarAvisoSistema === "function") {
      mostrarAvisoSistema("Sincronización completada", `Se subieron ${subidas} cambio(s) pendientes.`);
    }
  }
}

async function recargarDatosTrasSincronizar() {
  const cargas = [
    typeof cargarTickets === "function" ? cargarTickets() : null,
    typeof cargarInventario === "function" ? cargarInventario() : null,
    typeof cargarMateriales === "function" ? cargarMateriales() : null,
    typeof cargarProveedores === "function" ? cargarProveedores() : null,
    typeof cargarCompras === "function" ? cargarCompras() : null,
    typeof cargarGastos === "function" ? cargarGastos() : null,
  ].filter(Boolean);
  await Promise.allSettled(cargas);
  refrescarVistasTrasOffline();
}

function programarSincronizacion(retrasoMs = INTERVALO_REINTENTO_MS) {
  clearTimeout(temporizadorSincronizacion);
  temporizadorSincronizacion = setTimeout(async () => {
    if (navigator.onLine && obtenerColaOffline().length > 0) {
      await sincronizarColaOffline();
    }
    if (obtenerColaOffline().length > 0) programarSincronizacion();
  }, retrasoMs);
}

// ---------------------------------------------------------------- estado de conexión

function estaEnLinea() {
  return navigator.onLine && servidorDisponible;
}

function marcarServidor(disponible) {
  if (servidorDisponible === disponible) return;
  servidorDisponible = disponible;
  actualizarIndicadoresOffline();
}

// Al volver el servidor: primero se revisan los permisos del usuario y luego se sube lo pendiente.
async function alVolverConexion() {
  if (typeof revalidarPermisos === "function") {
    const sigue = await revalidarPermisos();
    if (!sigue) return;
  }
  await sincronizarColaOffline();
  await recargarDatosTrasSincronizar();
}

async function comprobarServidor() {
  if (!navigator.onLine) {
    marcarServidor(false);
    return false;
  }
  try {
    const controlador = new AbortController();
    const espera = setTimeout(() => controlador.abort(), 5000);
    const res = await fetch(`${API_URL}/health`, { cache: "no-store", signal: controlador.signal });
    clearTimeout(espera);
    marcarServidor(res.ok);
    return res.ok;
  } catch (_) {
    marcarServidor(false);
    return false;
  }
}

function actualizarIndicadoresOffline() {
  const online = estaEnLinea();
  const cola = obtenerColaOffline();
  const rechazadas = obtenerOperacionesRechazadas();

  const textoConexion = online ? "En línea" : "Sin conexión";
  const badgeConexion = document.getElementById("badge-conexion");
  if (badgeConexion) {
    badgeConexion.textContent = textoConexion;
    badgeConexion.className = "badge " + (online ? "verde" : "rojo");
  }
  const badgeEstado = document.getElementById("badge-estado-conexion");
  if (badgeEstado) {
    badgeEstado.classList.toggle("online", online);
    badgeEstado.classList.toggle("offline", !online);
  }
  const textoEstado = document.getElementById("texto-estado-conexion");
  if (textoEstado) textoEstado.textContent = textoConexion;
  const contador = document.getElementById("contador-cola-offline");
  if (contador) contador.textContent = cola.length > 0 ? ` (${cola.length} pend.)` : "";

  const estadoCola = document.getElementById("estado-cola-offline");
  if (estadoCola) {
    if (sincronizandoCola) {
      estadoCola.textContent = "Sincronizando…";
      estadoCola.className = "badge amarillo";
    } else if (cola.length > 0) {
      estadoCola.textContent = `${cola.length} por subir`;
      estadoCola.className = "badge amarillo";
    } else if (rechazadas.length > 0) {
      estadoCola.textContent = `${rechazadas.length} rechazada(s)`;
      estadoCola.className = "badge rojo";
    } else {
      estadoCola.textContent = "Sync al día";
      estadoCola.className = "badge verde";
    }
  }

  const badgeOffline = document.getElementById("badge-offline");
  if (badgeOffline) badgeOffline.textContent = String(cola.length);

  document.getElementById("overlay-sin-conexion")?.classList.toggle("oculto", online);
  renderizarListaColaOffline();
}

function renderizarListaColaOffline() {
  const lista = document.getElementById("lista-cola-offline");
  if (!lista) return;
  const cola = obtenerColaOffline();
  const rechazadas = obtenerOperacionesRechazadas();

  if (cola.length === 0 && rechazadas.length === 0) {
    lista.innerHTML = "<li>Sin registros pendientes por subir.</li>";
    return;
  }

  const filaPendiente = (op) => `
    <li>
      <strong>${escaparHtml(op.method)}</strong> ${escaparHtml(op.descripcion || op.endpoint)}
      <br><small class="texto-suave">${escaparHtml(formatearFechaCorta(op.creado_en))}${op.intentos ? ` · ${op.intentos} intento(s)` : ""}${op.ultimo_error ? ` · ${escaparHtml(op.ultimo_error)}` : ""}</small>
    </li>`;
  const filaRechazada = (op) => `
    <li>
      <span class="badge rojo">Rechazada</span> ${escaparHtml(op.descripcion || op.endpoint)}
      <br><small class="texto-error">${escaparHtml(op.error || "")}</small>
      <button type="button" class="btn-secundario btn-sm" onclick="reintentarOperacionRechazada('${escaparHtml(op.id)}')">Reintentar</button>
      <button type="button" class="btn-secundario btn-sm" onclick="descartarOperacionRechazada('${escaparHtml(op.id)}')">Descartar</button>
    </li>`;

  lista.innerHTML = cola.map(filaPendiente).join("") + rechazadas.map(filaRechazada).join("");
}

function reintentarOperacionRechazada(id) {
  const rechazadas = obtenerOperacionesRechazadas();
  const op = rechazadas.find((o) => o.id === id);
  if (!op) return;
  guardarOperacionesRechazadas(rechazadas.filter((o) => o.id !== id));
  const { error, rechazada_en, ...limpia } = op;
  guardarColaOffline([...obtenerColaOffline(), limpia]);
  sincronizarColaOffline();
}

function descartarOperacionRechazada(id) {
  guardarOperacionesRechazadas(obtenerOperacionesRechazadas().filter((o) => o.id !== id));
  actualizarIndicadoresOffline();
}

async function inicializarOffline() {
  window.addEventListener("online", async () => {
    await comprobarServidor();
    if (estaEnLinea()) await alVolverConexion();
  });
  window.addEventListener("offline", () => marcarServidor(false));

  document.getElementById("btn-cola-offline")?.addEventListener("click", () => {
    renderizarListaColaOffline();
    document.getElementById("panel-cola-offline")?.classList.toggle("oculto");
  });
  document.getElementById("btn-sincronizar-offline")?.addEventListener("click", async () => {
    await comprobarServidor();
    await sincronizarColaOffline();
  });

  await comprobarServidor();
  actualizarIndicadoresOffline();
  setInterval(async () => {
    const estabaDisponible = servidorDisponible;
    await comprobarServidor();
    if (!estabaDisponible && servidorDisponible) await alVolverConexion();
  }, INTERVALO_REINTENTO_MS);
}

// ---------------------------------------------------------------- hidratación desde caché

function hidratarCachesNormalizadas() {
  const hidratar = (clave, normalizador) => {
    const datos = cargarCacheLocal(clave, []);
    const lista = Array.isArray(datos) ? datos : [];
    return typeof normalizador === "function" ? lista.map(normalizador) : lista;
  };

  ticketsCache = hidratar("tickets", typeof normalizarTicket === "function" ? normalizarTicket : null);
  inventarioCache = hidratar("inventario", typeof normalizarProducto === "function" ? normalizarProducto : null);
  materialesCache = hidratar("materiales", typeof normalizarMaterial === "function" ? normalizarMaterial : null);
  proveedoresCache = hidratar("proveedores", typeof normalizarProveedor === "function" ? normalizarProveedor : null);
  window.proveedoresCostosCache = proveedoresCache;
  comprasCache = hidratar("compras", typeof normalizarCompra === "function" ? normalizarCompra : null);
  gastosCache = hidratar("gastos", typeof normalizarGasto === "function" ? normalizarGasto : null);

  if (typeof actualizarDatalistsGlobales === "function") actualizarDatalistsGlobales();
}

function refrescarVistasTrasOffline() {
  if (typeof actualizarDatalistsGlobales === "function") actualizarDatalistsGlobales();
  if (typeof renderizarTickets === "function") renderizarTickets();
  if (typeof renderizarInventario === "function") renderizarInventario();
  if (typeof renderizarMateriales === "function") renderizarMateriales();
  if (typeof renderizarProveedores === "function") renderizarProveedores();
  if (typeof renderizarCompras === "function") renderizarCompras();
  if (typeof renderizarBalance === "function") renderizarBalance();
  if (typeof renderizarNotificaciones === "function") renderizarNotificaciones();
}
