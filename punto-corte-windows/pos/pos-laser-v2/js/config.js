// Configuración de API, sesión y peticiones HTTP centralizadas (fuente única)
const TAILSCALE_DEFAULT_API_URL = "http://127.0.0.1:3000/api";

function normalizarApiUrl(url) {
return String(url || "").trim().replace(/\/+$/, "");
}

function esUrlValida(url) {
return /^https?:\/\/.+/i.test(String(url || "").trim());
}

function esPlataformaCapacitor() {
return Boolean(
window.Capacitor &&
typeof window.Capacitor.isNativePlatform === "function" &&
window.Capacitor.isNativePlatform()
);
}

// App de Android (WebView con el puente PuntoCorteAndroid).
function esAndroidApp() {
return Boolean(window.PuntoCorteAndroid);
}

function blobABase64(blob) {
return new Promise((ok, mal) => {
const r = new FileReader();
r.onload = () => ok(String(r.result).split(",")[1] || "");
r.onerror = () => mal(r.error);
r.readAsDataURL(blob);
});
}

// Guarda un archivo descargado: en Android va a Descargas/PuntoCorte; en el navegador, descarga normal.
async function guardarBlob(blob, nombre) {
if (esAndroidApp()) {
const ruta = window.PuntoCorteAndroid.guardarArchivo(nombre, await blobABase64(blob), blob.type || "application/octet-stream");
return ruta;
}
const url = URL.createObjectURL(blob);
const a = document.createElement("a");
a.href = url;
a.download = nombre;
document.body.appendChild(a);
a.click();
a.remove();
setTimeout(() => URL.revokeObjectURL(url), 5000);
return "";
}

function esPlataformaTauri() {
return Boolean(window.__TAURI__ || window.__TAURI_INTERNALS__);
}

function detectarApiUrl() {
// Si la página la sirve el propio servidor del POS (/app/), la API es ese mismo servidor.
// Va primero: en la app de escritorio la página también la sirve el servidor local.
if (
(window.location.protocol === "http:" || window.location.protocol === "https:") &&
window.location.pathname.startsWith("/app")
) {
return `${window.location.origin}/api`;
}

const guardada = normalizarApiUrl(localStorage.getItem("pos_api_url"));
if (guardada && esUrlValida(guardada)) {
return guardada;
}

if (esPlataformaCapacitor() || esPlataformaTauri()) {
const defUrl = normalizarApiUrl(TAILSCALE_DEFAULT_API_URL);
if (defUrl && !defUrl.includes("100.x.y.z")) {
return defUrl;
}
return "http://localhost:3000/api";
}

if (
(window.location.protocol === "http:" || window.location.protocol === "https:") &&
window.location.pathname.startsWith("/app")
) {
return `${window.location.origin}/api`;
}

return "http://localhost:3000/api";
}

function establecerApiUrl(nuevaUrl) {
const limpia = normalizarApiUrl(nuevaUrl);
if (!esUrlValida(limpia)) {
return false;
}
API_URL = limpia;
localStorage.setItem("pos_api_url", limpia);
return true;
}

let API_URL = detectarApiUrl();
let token = localStorage.getItem("pos_token") || null;
let userRole = localStorage.getItem("pos_role") || null;
let userName = localStorage.getItem("pos_name") || null;
let userId = localStorage.getItem("pos_user_id")
? parseInt(localStorage.getItem("pos_user_id"), 10)
: null;

function guardarSesion(datos = {}) {
if (Array.isArray(datos.roles)) localStorage.setItem("pos_roles", JSON.stringify(datos.roles));
else if (!datos.token) localStorage.removeItem("pos_roles");
if (datos.email) localStorage.setItem("pos_email", String(datos.email).trim().toLowerCase());
else if (!datos.token) localStorage.removeItem("pos_email");
token = datos.token || null;
userRole = datos.role || datos.rol || null;
userName = datos.name || datos.nombre || datos.email || null;
userId = datos.id != null ? parseInt(datos.id, 10) : null;

if (token) localStorage.setItem("pos_token", token);
else localStorage.removeItem("pos_token");

if (userRole) localStorage.setItem("pos_role", userRole);
else localStorage.removeItem("pos_role");

if (userName) localStorage.setItem("pos_name", userName);
else localStorage.removeItem("pos_name");

if (userId != null && !Number.isNaN(userId)) {
localStorage.setItem("pos_user_id", String(userId));
} else {
localStorage.removeItem("pos_user_id");
}
}

function limpiarSesion() {
guardarSesion({});
if (typeof claveEnMemoria !== "undefined") claveEnMemoria = null;
}

function handleLogout() {
limpiarSesion();
document.getElementById("vista-principal")?.classList.add("oculto");
if (typeof mostrarVistaLogin === "function") mostrarVistaLogin();
else document.getElementById("vista-login")?.classList.remove("oculto");
}

async function apiFetch(endpoint, options = {}) {
if (!API_URL || !esUrlValida(API_URL)) {
API_URL = detectarApiUrl();
}

const headers = { ...(options.headers || {}) };
if (token) {
headers["Authorization"] = `Bearer ${token}`;
}

if (!(options.body instanceof FormData) && options.body && !headers["Content-Type"]) {
headers["Content-Type"] = "application/json";
}

const ruta = String(endpoint || "").startsWith("/") ? endpoint : `/${endpoint}`;
const { _reintento, ...opcionesFetch } = options;
const res = await fetch(`${API_URL}${ruta}`, {
...opcionesFetch,
headers,
});

if (res.status === 401) {
// La sesión venció mientras no había conexión: se renueva con la contraseña de esta sesión.
if (!_reintento && typeof renovarSesionSilenciosa === "function" && (await renovarSesionSilenciosa())) {
return apiFetch(endpoint, { ...options, _reintento: true });
}
handleLogout();
throw new Error("Sesión expirada o no autorizada");
}

// Copia de lo que dijo el servidor (para comparar al sincronizar cambios hechos sin conexión).
const metodo = (options.method || "GET").toUpperCase();
const coleccion = ruta.split("?")[0].replace(/^\//, "");
if (res.ok && metodo === "GET" && typeof guardarBaseServidor === "function" && /^[a-z]+$/.test(coleccion)) {
res.clone().json().then((d) => guardarBaseServidor(coleccion, Array.isArray(d) ? d : [])).catch(() => {});
}

return res;
}
