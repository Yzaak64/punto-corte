// Sesión sin conexión y permisos por rol.
//
// - Al entrar con conexión se guarda en este equipo una huella de la contraseña (nunca la contraseña).
//   Sin conexión se puede entrar con el mismo correo y contraseña.
// - Cada rol guarda en el equipo solo lo que puede ver, y solo los últimos DIAS_CACHE días
//   (los tickets activos y las compras pendientes o urgentes se guardan siempre).
// - Al volver la conexión se revisan los roles con el servidor: si cambiaron, se ajustan;
//   si la cuenta se desactivó, se borra lo guardado y se cierra la sesión.

const DIAS_CACHE = 30;
const PREFIJO_CREDENCIAL = "pos_laser_v2_credencial_";
const PREFIJO_BASE = "pos_laser_v2_base_";

// Qué roles ven cada apartado (el admin ve todo).
const PERMISOS_APARTADO = {
  "tab-tickets": ["vendedor", "disenador", "operador"],
  "tab-acomodos": ["vendedor", "disenador", "operador"],
  "tab-inventario": ["vendedor"],
  "tab-materiales": ["vendedor"],
  "tab-proveedores": ["vendedor"],
  "tab-compras": ["vendedor"],
  "tab-balance": [],
  "tab-configuracion": ["disenador", "operador"],
  "tab-usuarios": [],
  "tab-bitacora": ["vendedor"],
  "tab-respaldos": [],
};

// Qué datos se guardan en el equipo según el rol.
const PERMISOS_CACHE = {
  tickets: ["vendedor", "disenador", "operador"],
  inventario: ["vendedor", "disenador", "operador"],
  materiales: ["vendedor", "disenador", "operador"],
  proveedores: ["vendedor"],
  compras: ["vendedor"],
  gastos: [],
};

// La contraseña escrita en esta sesión vive solo en memoria: sirve para renovar la sesión
// en cuanto vuelve el servidor, sin pedirla otra vez.
let claveEnMemoria = null;

// ---------------------------------------------------------------- roles

function rolesActuales() {
  try {
    const r = JSON.parse(localStorage.getItem("pos_roles") || "null");
    if (Array.isArray(r) && r.length) return r;
  } catch (_) {}
  return userRole ? [userRole] : [];
}

function tieneAlgunRol(permitidos) {
  const roles = rolesActuales();
  return roles.includes("admin") || roles.some((r) => (permitidos || []).includes(r));
}

function puedeVerApartado(tabId) {
  const permitidos = PERMISOS_APARTADO[tabId];
  return permitidos === undefined ? true : tieneAlgunRol(permitidos);
}

function nombreRol(r) {
  return { admin: "Admin", vendedor: "Vendedor", disenador: "Diseñador", operador: "Operador" }[r] || r;
}

// Oculta los apartados que el usuario no puede ver.
function aplicarPermisosInterfaz() {
  const select = document.getElementById("select-apartado-rapido");
  if (select) {
    Array.from(select.options).forEach((o) => {
      const visible = puedeVerApartado(o.value);
      o.hidden = !visible;
      o.disabled = !visible;
    });
    if (select.selectedOptions[0]?.disabled) {
      const primera = Array.from(select.options).find((o) => !o.disabled);
      if (primera && typeof cambiarPestana === "function") cambiarPestana(primera.value);
    }
  }
  document.querySelectorAll("[data-solo-roles]").forEach((el) => {
    const roles = el.getAttribute("data-solo-roles").split(",").map((s) => s.trim()).filter(Boolean);
    el.classList.toggle("oculto", !tieneAlgunRol(roles));
  });
}

// ---------------------------------------------------------------- huella de la contraseña (SHA-256)

function sha256Hex(texto) {
  const bytes = new TextEncoder().encode(texto);
  const K = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01,
    0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc,
    0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147,
    0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08,
    0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
    0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
  ];
  const H = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
  const largo = bytes.length;
  const total = ((largo + 9 + 63) >> 6) << 6;
  const m = new Uint8Array(total);
  m.set(bytes);
  m[largo] = 0x80;
  const bits = largo * 8;
  const dv = new DataView(m.buffer);
  dv.setUint32(total - 4, bits >>> 0);
  dv.setUint32(total - 8, Math.floor(bits / 0x100000000));
  const w = new Uint32Array(64);
  const rotr = (x, n) => (x >>> n) | (x << (32 - n));
  for (let i = 0; i < total; i += 64) {
    for (let t = 0; t < 16; t++) w[t] = dv.getUint32(i + t * 4);
    for (let t = 16; t < 64; t++) {
      const s0 = rotr(w[t - 15], 7) ^ rotr(w[t - 15], 18) ^ (w[t - 15] >>> 3);
      const s1 = rotr(w[t - 2], 17) ^ rotr(w[t - 2], 19) ^ (w[t - 2] >>> 10);
      w[t] = (w[t - 16] + s0 + w[t - 7] + s1) >>> 0;
    }
    let [a, b, c, d, e, f, g, h] = H;
    for (let t = 0; t < 64; t++) {
      const S1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
      const ch = (e & f) ^ (~e & g);
      const t1 = (h + S1 + ch + K[t] + w[t]) >>> 0;
      const S0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const t2 = (S0 + maj) >>> 0;
      h = g; g = f; f = e; e = (d + t1) >>> 0; d = c; c = b; b = a; a = (t1 + t2) >>> 0;
    }
    H[0] = (H[0] + a) >>> 0; H[1] = (H[1] + b) >>> 0; H[2] = (H[2] + c) >>> 0; H[3] = (H[3] + d) >>> 0;
    H[4] = (H[4] + e) >>> 0; H[5] = (H[5] + f) >>> 0; H[6] = (H[6] + g) >>> 0; H[7] = (H[7] + h) >>> 0;
  }
  return H.map((x) => x.toString(16).padStart(8, "0")).join("");
}

function huellaClave(sal, clave) {
  let h = sha256Hex(sal + ":" + clave);
  for (let i = 0; i < 3000; i++) h = sha256Hex(sal + h);
  return h;
}

function claveCredencial(email) {
  return PREFIJO_CREDENCIAL + String(email || "").trim().toLowerCase();
}

function guardarCredencialOffline(email, clave, datos) {
  const sal = Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, "0")).join("");
  const registro = {
    sal,
    huella: huellaClave(sal, clave),
    nombre: datos.nombre,
    email: datos.email || email,
    usuario_id: datos.usuario_id,
    rol: datos.rol,
    roles: datos.roles || [datos.rol],
    token: datos.token,
    guardado_en: new Date().toISOString(),
  };
  try {
    localStorage.setItem(claveCredencial(email), JSON.stringify(registro));
  } catch (_) {}
}

function verificarCredencialOffline(email, clave) {
  try {
    const r = JSON.parse(localStorage.getItem(claveCredencial(email)) || "null");
    if (r && r.sal && r.huella === huellaClave(r.sal, clave)) return r;
  } catch (_) {}
  return null;
}

function borrarCredencialOffline(email) {
  localStorage.removeItem(claveCredencial(email));
}

// ---------------------------------------------------------------- qué se guarda en el equipo

function fechaDe(obj) {
  const t = Date.parse(obj?.actualizado_en || obj?.creado_en || obj?.fecha || "");
  return Number.isNaN(t) ? Date.now() : t;
}

function participaEnTicket(tk) {
  const nombre = String(userName || "").trim().toLowerCase();
  if (!nombre) return false;
  const roles = rolesActuales();
  const en = (campo) => String(tk?.[campo] || "").toLowerCase().includes(nombre);
  return (roles.includes("disenador") && en("disenador")) || (roles.includes("operador") && en("operador"));
}

// Filtra lo que se va a guardar en el equipo: permisos del rol y días hacia atrás.
function filtrarParaCache(clave, datos) {
  if (!Array.isArray(datos)) return datos;
  const permitidos = PERMISOS_CACHE[clave];
  if (permitidos !== undefined && !tieneAlgunRol(permitidos)) return [];
  const limite = Date.now() - DIAS_CACHE * 24 * 3600 * 1000;
  if (clave === "tickets") {
    const soloPropios = !tieneAlgunRol(["vendedor"]);
    return datos.filter((t) => {
      if (soloPropios && !participaEnTicket(t)) return false;
      return t.estado_produccion !== "entregado" || fechaDe(t) >= limite;
    });
  }
  if (clave === "compras") {
    // Las pendientes y urgentes se guardan siempre, para no perder pedidos.
    return datos.filter((c) => c.estado !== "comprado" || c.prioridad === "urgente" && c.estado === "pendiente" || fechaDe(c) >= limite);
  }
  if (clave === "gastos") {
    return datos.filter((g) => fechaDe(g) >= limite);
  }
  return datos;
}

// Borra del equipo lo que el rol actual ya no puede ver.
function purgarCachePorRol() {
  ["tickets", "inventario", "materiales", "proveedores", "compras", "gastos"].forEach((clave) => {
    const datos = cargarCacheLocal(clave, null);
    if (Array.isArray(datos)) guardarCacheLocal(clave, datos);
    // La copia del servidor se conserva (sirve para comparar al sincronizar), filtrada igual.
    try {
      const mapa = JSON.parse(localStorage.getItem(PREFIJO_BASE + clave) || "null");
      if (mapa) guardarBaseServidor(clave, Object.values(mapa));
    } catch (_) {
      localStorage.removeItem(PREFIJO_BASE + clave);
    }
  });
}

function borrarTodoLoGuardado() {
  Object.keys(localStorage)
    .filter((k) => k.startsWith(PREFIJO_CACHE) || k.startsWith(PREFIJO_BASE))
    .forEach((k) => localStorage.removeItem(k));
}

// ---------------------------------------------------------------- copia de lo que dijo el servidor
// Sirve para saber qué valores tenía un registro antes de editarlo sin conexión (_base),
// y así el servidor compara campo por campo al sincronizar.

const COLECCIONES_BASE = ["tickets", "inventario", "materiales", "proveedores", "compras", "gastos"];

function guardarBaseServidor(coleccion, lista) {
  if (!COLECCIONES_BASE.includes(coleccion) || !Array.isArray(lista)) return;
  const filtrada = filtrarParaCache(coleccion, lista);
  const mapa = {};
  filtrada.forEach((x) => {
    if (x && x.id != null) {
      const { archivos, reservas, acomodos, ...resto } = x;
      mapa[x.id] = resto;
    }
  });
  try {
    localStorage.setItem(PREFIJO_BASE + coleccion, JSON.stringify(mapa));
  } catch (_) {}
}

function baseParaEdicion(endpoint, body) {
  const partes = String(endpoint || "").split("?")[0].split("/").filter(Boolean);
  if (partes.length !== 2 || !body || typeof body !== "object" || Array.isArray(body)) return null;
  const [coleccion, id] = partes;
  let mapa = {};
  try {
    mapa = JSON.parse(localStorage.getItem(PREFIJO_BASE + coleccion) || "{}");
  } catch (_) {}
  const original = mapa[id];
  if (!original) return null;
  const base = {};
  const calculados = ["saldo", "costo_extra", "precios_pendientes", "folio", "carpeta", "stock", "hubo_pedaceria", "detalle_pedaceria"];
  Object.keys(body).forEach((k) => {
    if (!k.startsWith("_") && k !== "id" && !calculados.includes(k)) base[k] = original[k] ?? null;
  });
  return base;
}

// ---------------------------------------------------------------- al volver la conexión

async function renovarSesionSilenciosa() {
  const email = localStorage.getItem("pos_email");
  if (!claveEnMemoria || !email) return false;
  try {
    const res = await fetch(`${API_URL}/auth/login`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ email, password: claveEnMemoria }),
    });
    if (!res.ok) {
      if (res.status === 401 || res.status === 403) {
        // Cambiaron la contraseña o desactivaron la cuenta: ya no vale lo guardado.
        borrarCredencialOffline(email);
        claveEnMemoria = null;
      }
      return false;
    }
    const data = await res.json();
    aplicarDatosLogin(data, email, claveEnMemoria);
    return true;
  } catch (_) {
    return false;
  }
}

function aplicarDatosLogin(data, email, clave) {
  guardarSesion({ token: data.token, name: data.nombre, role: data.rol, id: data.usuario_id, roles: data.roles, email: data.email || email });
  if (clave) {
    claveEnMemoria = clave;
    guardarCredencialOffline(email, clave, data);
  }
}

// Compara los roles guardados con los del servidor. Devuelve false si hubo que cerrar la sesión.
async function revalidarPermisos() {
  if (!token) return true;
  let res;
  try {
    res = await fetch(`${API_URL}/auth/yo`, { headers: { Authorization: `Bearer ${token}` }, cache: "no-store" });
  } catch (_) {
    return true; // sigue sin servidor
  }
  if (res.status === 401) {
    if (await renovarSesionSilenciosa()) return revalidarPermisos();
    const email = localStorage.getItem("pos_email");
    if (email && !claveEnMemoria) {
      // La sesión venció; se pide entrar otra vez, sin borrar lo pendiente por subir.
      handleLogout();
      return false;
    }
    if (email) borrarCredencialOffline(email);
    borrarTodoLoGuardado();
    handleLogout();
    if (typeof mostrarAvisoSistema === "function") {
      mostrarAvisoSistema("Acceso retirado", "Tu usuario ya no tiene acceso. Se borraron los datos guardados en este equipo.");
    }
    return false;
  }
  if (!res.ok) return true;
  const yo = await res.json();
  const antes = JSON.stringify([...rolesActuales()].sort());
  const ahora = JSON.stringify([...(yo.roles || [])].sort());
  if (antes !== ahora) {
    localStorage.setItem("pos_roles", JSON.stringify(yo.roles || []));
    userRole = yo.rol || userRole;
    localStorage.setItem("pos_role", userRole);
    purgarCachePorRol();
    aplicarPermisosInterfaz();
    if (typeof actualizarInfoUsuario === "function") actualizarInfoUsuario();
    if (typeof mostrarAvisoSistema === "function") {
      mostrarAvisoSistema("Permisos actualizados", "Tus roles ahora son: " + (yo.roles || []).map(nombreRol).join(", "));
    }
  }
  return true;
}
