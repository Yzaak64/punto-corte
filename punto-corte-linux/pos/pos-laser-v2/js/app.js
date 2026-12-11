async function cargarPartial(ruta, targetId) {
  const el = document.getElementById(targetId);
  if (!el) return;
  try {
    const res = await fetch(ruta, { cache: "no-store" });
    if (!res.ok) {
      throw new Error("No se pudo cargar " + ruta + " (HTTP " + res.status + ")");
    }
    el.insertAdjacentHTML("beforeend", await res.text());
  } catch (err) {
    console.error("Error cargando partial " + ruta + ":", err);
    const esc = typeof escaparHtml === "function" ? escaparHtml : (s) => String(s);
    el.insertAdjacentHTML("beforeend", "<div class=\"panel-flotante\"><p class=\"texto-error\">Error al cargar <strong>" + esc(ruta) + "</strong>: " + esc(err.message) + "</p></div>");
  }
}

async function cargarTodosLosPartials() {
  const slotLogin = document.getElementById("slot-login");
  const slotApp = document.getElementById("slot-app");
  const slotModales = document.getElementById("slot-modales");
  if (slotLogin) slotLogin.innerHTML = "";
  if (slotApp) slotApp.innerHTML = "";
  if (slotModales) slotModales.innerHTML = "";

  await cargarPartial("partials/login.html", "slot-login");
  await cargarPartial("partials/nav-y-alertas.html", "slot-app");
  await Promise.all([
    cargarPartial("partials/tab-tickets.html", "slot-app"),
    cargarPartial("partials/tab-catalogo.html", "slot-app"),
    cargarPartial("partials/tab-compras-balance.html", "slot-app"),
    cargarPartial("partials/tab-configuracion.html", "slot-app"),
    cargarPartial("partials/tab-sistema.html", "slot-app"),
    cargarPartial("partials/modales.html", "slot-modales"),
    cargarPartial("partials/produccion.html", "slot-modales"),
  ]);
}

function actualizarVisibilidadFiltroTicket(tabId) {
  const cont = document.getElementById("contenedor-filtro-estado-ticket") || document.getElementById("select-estado-ticket")?.closest("div");
  if (cont) {
    cont.classList.toggle("oculto", tabId !== "tab-tickets");
  }
}

function cambiarPestana(tabId) {
  if (!tabId) return;
  if (typeof puedeVerApartado === "function" && token && !puedeVerApartado(tabId)) return;
  actualizarVisibilidadFiltroTicket(tabId);
  const selectApartado = document.getElementById("select-apartado-rapido");
  if (selectApartado && selectApartado.value !== tabId) {
    const existe = Array.from(selectApartado.options).some((o) => o.value === tabId);
    if (existe) selectApartado.value = tabId;
  }

  const secciones = Array.from(document.querySelectorAll(".contenido-tab"));
  let encontrada = secciones.find((s) => s.id === tabId);
  if (!encontrada && (tabId === "tab-inventario" || tabId === "tab-materiales" || tabId === "tab-proveedores")) {
    encontrada = secciones.find((s) => s.id === "tab-catalogo");
  }

  secciones.forEach((sec) => {
    if (encontrada) {
      sec.classList.toggle("oculto", sec !== encontrada);
    } else {
      sec.classList.toggle("oculto", sec.id !== tabId);
    }
  });

  if (tabId === "tab-tickets" && typeof renderizarTickets === "function") {
    renderizarTickets();
  } else if (tabId === "tab-inventario" && typeof renderizarInventario === "function") {
    renderizarInventario();
  } else if (tabId === "tab-materiales" && typeof renderizarMateriales === "function") {
    renderizarMateriales();
  } else if (tabId === "tab-proveedores" && typeof renderizarProveedores === "function") {
    renderizarProveedores();
  } else if (tabId === "tab-compras" && typeof renderizarCompras === "function") {
    renderizarCompras();
  } else if (tabId === "tab-balance" && typeof cargarBalance === "function") {
    cargarBalance();
  } else if (tabId === "tab-usuarios" && typeof cargarUsuarios === "function") {
    cargarUsuarios();
  } else if (tabId === "tab-bitacora" && typeof cargarBitacora === "function") {
    cargarBitacora();
  } else if (tabId === "tab-respaldos" && typeof cargarRespaldos === "function") {
    cargarRespaldos();
  }
}

function actualizarInfoUsuario() {
  const spanUsuario = document.getElementById("info-usuario");
  if (!spanUsuario) return;
  const nombre = userName || "Operador";
  const roles = typeof rolesActuales === "function" ? rolesActuales() : [userRole].filter(Boolean);
  const rol = roles.length ? " (" + roles.map((r) => (typeof nombreRol === "function" ? nombreRol(r) : r)).join(" + ") + ")" : "";
  spanUsuario.textContent = nombre + rol;
}

function mostrarVistaPrincipal() {
  document.getElementById("slot-login")?.classList.add("oculto");
  document.getElementById("vista-login")?.classList.add("oculto");
  document.getElementById("slot-app")?.classList.remove("oculto");
  document.getElementById("vista-principal")?.classList.remove("oculto");
  document.getElementById("slot-modales")?.classList.remove("oculto");
  actualizarInfoUsuario();
}

function mostrarVistaLogin() {
  document.getElementById("slot-login")?.classList.remove("oculto");
  document.getElementById("vista-login")?.classList.remove("oculto");
  document.getElementById("vista-principal")?.classList.add("oculto");
  const inputUrl = document.getElementById("login-server-url");
  if (inputUrl && !inputUrl.value) inputUrl.value = API_URL;
}

async function probarYGuardarServidor() {
  const inputUrl = document.getElementById("login-server-url") || document.getElementById("cfg-api-url");
  const estadoEl = document.getElementById("server-status") || document.getElementById("estado-servidor");
  if (!inputUrl) return;
  const urlLimpia = normalizarApiUrl(inputUrl.value);
  if (!establecerApiUrl(urlLimpia)) {
    if (estadoEl) estadoEl.textContent = "La URL debe empezar con http:// o https://";
    return;
  }
  if (estadoEl) estadoEl.textContent = "Probando conexión...";
  try {
    const res = await fetch(API_URL + "/health", { cache: "no-store" });
    if (estadoEl) {
      estadoEl.textContent = res.ok ? "Conectado a " + API_URL : "El servidor respondió HTTP " + res.status;
    }
  } catch (err) {
    if (estadoEl) estadoEl.textContent = "Sin conexión con " + API_URL + ": " + err.message;
  }
}

async function entrarSinConexion(email, clave) {
  // Sin servidor: solo entra quien ya inició sesión con conexión en este equipo, con la misma contraseña.
  const guardada = verificarCredencialOffline(email, clave);
  if (!guardada) return false;
  guardarSesion({ token: guardada.token, name: guardada.nombre, role: guardada.rol, id: guardada.usuario_id, roles: guardada.roles, email: guardada.email });
  claveEnMemoria = clave;
  purgarCachePorRol();
  aplicarPermisosInterfaz();
  mostrarVistaPrincipal();
  await refrescarTodo();
  if (typeof mostrarAvisoSistema === "function") {
    mostrarAvisoSistema("Trabajando sin conexión", "Los cambios se guardan en este equipo y se subirán solos cuando vuelva el servidor.");
  }
  return true;
}

async function manejarLogin(e) {
  e.preventDefault();
  const usuarioInput = document.getElementById("login-email")?.value?.trim() || "";
  const passwordInput = document.getElementById("login-password")?.value || "";
  const errorEl = document.getElementById("login-error");
  if (errorEl) errorEl.textContent = "";

  let res;
  try {
    res = await fetch(`${API_URL}/auth/login`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ email: usuarioInput, password: passwordInput }),
    });
  } catch (_) {
    if (typeof marcarServidor === "function") marcarServidor(false);
    if (!(await entrarSinConexion(usuarioInput, passwordInput)) && errorEl) {
      errorEl.textContent = "Sin conexión con el servidor. Solo puede entrar quien ya inició sesión en este equipo, con la misma contraseña.";
    }
    return;
  }

  if (!res.ok) {
    let detalle = "";
    try {
      detalle = (await res.json()).error || "";
    } catch (_) {}
    if (errorEl) {
      errorEl.textContent =
        res.status === 401
          ? "Correo o contraseña incorrectos."
          : `Error de acceso (HTTP ${res.status})${detalle ? ": " + detalle : ""}. Corre ./diagnostico.fish y mándame lo que salga.`;
    }
    return;
  }

  const data = await res.json();
  aplicarDatosLogin(data, usuarioInput, passwordInput);
  purgarCachePorRol();
  aplicarPermisosInterfaz();
  mostrarVistaPrincipal();
  await refrescarTodo();
}

async function refrescarTodo() {
  if (typeof hidratarCachesNormalizadas === "function") {
    hidratarCachesNormalizadas();
  }
  if (typeof refrescarVistasTrasOffline === "function") {
    refrescarVistasTrasOffline();
  }
  if (typeof sincronizarColaOffline === "function" && estaEnLinea() && obtenerColaOffline().length > 0) {
    await sincronizarColaOffline();
  }
  await Promise.all([
    typeof cargarTickets === "function" ? cargarTickets() : Promise.resolve(),
    typeof cargarInventario === "function" ? cargarInventario() : Promise.resolve(),
    typeof cargarMateriales === "function" ? cargarMateriales() : Promise.resolve(),
    typeof cargarProveedores === "function" ? cargarProveedores() : Promise.resolve(),
    typeof cargarCompras === "function" ? cargarCompras() : Promise.resolve(),
    typeof cargarGastos === "function" ? cargarGastos() : Promise.resolve(),
  ]);
  if (typeof cargarNotificaciones === "function") {
    await cargarNotificaciones();
  }
  if (typeof actualizarDatalistsGlobales === "function") {
    actualizarDatalistsGlobales();
  }
}

function aplicarFiltroEstadoTicket(valor) {
  const filtro = valor || "todos";
  if (typeof filtroEstado !== "undefined") filtroEstado = filtro;
  if (typeof filtroTickets !== "undefined") filtroTickets = filtro;
  if (typeof renderizarTickets === "function") renderizarTickets();
}

document.addEventListener("change", (e) => {
  const target = e.target;
  if (!target) return;
  if (target.id === "select-apartado-rapido" && target.value) {
    cambiarPestana(target.value);
  } else if (target.id === "select-estado-ticket") {
    aplicarFiltroEstadoTicket(target.value);
  }
});

function inicializarNavegacion() {
  document.getElementById("btn-refrescar")?.addEventListener("click", async () => {
    await refrescarTodo();
  });
  document.getElementById("btn-guardar-server")?.addEventListener("click", probarYGuardarServidor);
  document.getElementById("btn-probar-servidor")?.addEventListener("click", probarYGuardarServidor);
  document.getElementById("form-login")?.addEventListener("submit", manejarLogin);
  document.getElementById("btn-cerrar-sesion")?.addEventListener("click", () => {
    limpiarSesion();
    mostrarVistaLogin();
  });
}

document.addEventListener("DOMContentLoaded", async () => {
  if (typeof cargarTodosLosPartials === "function") {
    await cargarTodosLosPartials();
  }
  cambiarPestana("tab-tickets");
  if (typeof inicializarOffline === "function") await inicializarOffline();
  if (typeof inicializarNavegacion === "function") inicializarNavegacion();
  if (typeof inicializarNotificaciones === "function") inicializarNotificaciones();
  if (typeof inicializarTickets === "function") inicializarTickets();
  if (typeof inicializarTicketImpreso === "function") inicializarTicketImpreso();
  if (typeof inicializarCatalogo === "function") inicializarCatalogo();
  if (typeof inicializarComprasBalance === "function") inicializarComprasBalance();
  if (typeof inicializarProduccion === "function") inicializarProduccion();
  if (typeof inicializarSistema === "function") inicializarSistema();
  if (token) {
    if (typeof aplicarPermisosInterfaz === "function") aplicarPermisosInterfaz();
    mostrarVistaPrincipal();
    if (typeof revalidarPermisos === "function" && !(await revalidarPermisos())) return;
    await refrescarTodo();
  } else {
    mostrarVistaLogin();
  }
});


document.addEventListener("click", (e) => {
  const btnNuevoTicket = e.target.closest?.("#btn-nuevo-ticket");
  if (btnNuevoTicket) {
    if (typeof abrirModalNuevoTicket === "function") {
      abrirModalNuevoTicket();
    } else if (typeof prepararNuevoTicket === "function") {
      prepararNuevoTicket();
      if (typeof abrirModal === "function") abrirModal("modal-ticket");
    } else {
      const modal = document.getElementById("modal-ticket");
      if (modal) {
        modal.classList.remove("oculto");
        if (typeof abrirModal === "function") abrirModal("modal-ticket");
      }
    }
  }
});

// F5: vuelve a traer todo del servidor (tickets, materiales, proveedores…) sin cerrar el programa
// ni la sesión. Ctrl+F5 sigue recargando la página completa.
document.addEventListener("keydown", async (e) => {
  if (e.key !== "F5" || e.ctrlKey || e.metaKey) return;
  e.preventDefault();
  if (typeof token === "undefined" || !token) return;
  const aviso = document.createElement("div");
  aviso.className = "aviso-refresco";
  aviso.textContent = "Actualizando…";
  document.body.appendChild(aviso);
  try {
    await refrescarTodo();
    aviso.textContent = "✓ Actualizado";
  } catch (err) {
    aviso.textContent = "No se pudo actualizar: " + err.message;
  }
  setTimeout(() => aviso.remove(), 1500);
});
