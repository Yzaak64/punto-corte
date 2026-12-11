// Usuarios y roles, bitácora de cambios, conflictos de sincronización y respaldos.

const ROLES_DISPONIBLES = ["admin", "vendedor", "disenador", "operador"];

const NOMBRES_APARTADO = {
  tickets: "Tickets",
  materiales: "Materiales",
  productos: "Inventario",
  proveedores_costos: "Proveedores",
  compras_faltantes: "Compras",
  gastos_consumos: "Gastos",
  gastos_taller: "Gastos del taller",
  movimientos_caja: "Caja",
  placas: "Placas / pedacería",
  usuarios: "Usuarios",
  configuracion: "Configuración",
  config_colores: "Colores",
  tarifas_operacion: "Tarifas",
  calidades_grabado: "Calidades",
  archivos_ticket: "Archivos de ticket",
  acomodos: "Acomodos",
  correcciones_ticket: "Correcciones",
};

const NOMBRES_CAMPO = {
  cliente_nombre: "cliente", cliente_telefono: "teléfono", estado_produccion: "estado", estado_pago: "pago",
  anticipo_acordado: "anticipo", monto_pagado: "pagado", responsable_diseno: "diseñador", responsable_corte: "operador",
  costo_placa: "costo", precio_es_estimado: "precio estimado", cantidad_a_comprar: "cantidad", stock_actual: "stock",
  inventario_items: "productos del ticket", materiales: "materiales del ticket",
};

// ---------------------------------------------------------------- avisos

function mostrarAvisoSistema(titulo, mensaje, tipo = "info") {
  let cont = document.getElementById("avisos-sistema");
  if (!cont) {
    cont = document.createElement("div");
    cont.id = "avisos-sistema";
    document.body.appendChild(cont);
  }
  const aviso = document.createElement("div");
  aviso.className = "aviso-sistema " + tipo;
  aviso.innerHTML = `<strong>${escaparHtml(titulo)}</strong><div>${escaparHtml(mensaje || "")}</div>`;
  aviso.addEventListener("click", () => aviso.remove());
  cont.appendChild(aviso);
  setTimeout(() => aviso.remove(), 7000);
}

async function leerError(res) {
  try {
    const d = await res.json();
    return d.error || "HTTP " + res.status;
  } catch (_) {
    return "HTTP " + res.status;
  }
}

// ---------------------------------------------------------------- usuarios

let usuariosCache = [];

function casillasRoles(prefijo, seleccionados = []) {
  return ROLES_DISPONIBLES.map(
    (r) => `<label class="casilla-rol"><input type="checkbox" data-rol="${r}" name="${prefijo}" ${seleccionados.includes(r) ? "checked" : ""}/> ${nombreRol(r)}</label>`
  ).join("");
}

async function cargarUsuarios() {
  const tbody = document.getElementById("lista-usuarios");
  if (!tbody) return;
  if (!estaEnLinea()) {
    tbody.innerHTML = `<tr><td colspan="5" class="texto-suave">Los usuarios solo se administran con conexión al servidor.</td></tr>`;
    return;
  }
  const res = await apiFetch("/admin/usuarios");
  if (!res.ok) {
    tbody.innerHTML = `<tr><td colspan="5" class="texto-error">${escaparHtml(await leerError(res))}</td></tr>`;
    return;
  }
  usuariosCache = await res.json();
  tbody.innerHTML = usuariosCache
    .map(
      (u) => `
      <tr data-id="${u.id}">
        <td data-label="Nombre"><input value="${escaparHtml(u.nombre)}" data-campo="nombre" /></td>
        <td data-label="Correo"><input value="${escaparHtml(u.email)}" data-campo="email" /></td>
        <td data-label="Roles"><div class="grupo-roles">${casillasRoles("roles-" + u.id, u.roles)}</div></td>
        <td data-label="Activo"><span class="badge ${u.activo ? "verde" : "rojo"}">${u.activo ? "Activo" : "Desactivado"}</span></td>
        <td data-label="Acciones">
          <div style="display:flex; gap:4px; flex-wrap:wrap;">
            <button type="button" class="btn-verde btn-sm" onclick="guardarUsuario(${u.id})">💾 Guardar</button>
            <button type="button" class="btn-secundario btn-sm" onclick="cambiarClaveUsuario(${u.id})">🔑 Contraseña</button>
            <button type="button" class="${u.activo ? "btn-rojo" : "btn-secundario"} btn-sm" onclick="activarUsuario(${u.id}, ${!u.activo})">${u.activo ? "Desactivar" : "Activar"}</button>
          </div>
        </td>
      </tr>`
    )
    .join("");
}

async function actualizarUsuario(id, cambios) {
  const res = await apiFetch(`/admin/usuarios/${id}`, { method: "PATCH", body: JSON.stringify(cambios) });
  if (!res.ok) {
    alert(await leerError(res));
    return false;
  }
  mostrarAvisoSistema("Usuario actualizado", "Los cambios ya aplican.");
  await cargarUsuarios();
  return true;
}

function guardarUsuario(id) {
  const fila = document.querySelector(`#lista-usuarios tr[data-id="${id}"]`);
  if (!fila) return;
  const roles = Array.from(fila.querySelectorAll("input[data-rol]:checked")).map((c) => c.dataset.rol);
  if (!roles.length) return alert("Elige al menos un rol.");
  actualizarUsuario(id, {
    nombre: fila.querySelector('[data-campo="nombre"]').value.trim(),
    email: fila.querySelector('[data-campo="email"]').value.trim(),
    roles,
  });
}

function cambiarClaveUsuario(id) {
  const u = usuariosCache.find((x) => x.id === id);
  const clave = prompt(`Nueva contraseña para ${u?.nombre || "el usuario"} (mínimo 6 caracteres):`);
  if (clave == null) return;
  if (clave.length < 6) return alert("Debe tener al menos 6 caracteres.");
  actualizarUsuario(id, { password: clave });
}

function activarUsuario(id, activo) {
  const u = usuariosCache.find((x) => x.id === id);
  const texto = activo
    ? `¿Activar a ${u?.nombre}?`
    : `¿Desactivar a ${u?.nombre}? Pierde el acceso de inmediato y, al conectarse, se borran los datos guardados en su equipo.`;
  if (confirm(texto)) actualizarUsuario(id, { activo });
}

async function crearUsuario(e) {
  e.preventDefault();
  const roles = Array.from(document.querySelectorAll("#nu-roles input[data-rol]:checked")).map((c) => c.dataset.rol);
  if (!roles.length) return alert("Elige al menos un rol.");
  const res = await apiFetch("/admin/usuarios", {
    method: "POST",
    body: JSON.stringify({
      nombre: document.getElementById("nu-nombre").value.trim(),
      email: document.getElementById("nu-email").value.trim(),
      password: document.getElementById("nu-password").value,
      roles,
    }),
  });
  if (!res.ok) return alert(await leerError(res));
  document.getElementById("form-nuevo-usuario").reset();
  mostrarAvisoSistema("Usuario creado", "Ya puede iniciar sesión.");
  cargarUsuarios();
}

// ---------------------------------------------------------------- bitácora

function textoValor(v) {
  if (v == null || v === "") return "—";
  if (typeof v === "boolean") return v ? "sí" : "no";
  if (Array.isArray(v)) return `${v.length} elemento(s)`;
  if (typeof v === "object") return JSON.stringify(v).slice(0, 80);
  return String(v);
}

function describirCambios(reg) {
  const c = reg.cambios || {};
  if (reg.accion === "cambio") {
    return Object.entries(c)
      .map(([campo, x]) => `<div><strong>${escaparHtml(NOMBRES_CAMPO[campo] || campo)}</strong>: ${escaparHtml(textoValor(x?.antes))} → ${escaparHtml(textoValor(x?.despues))}</div>`)
      .join("");
  }
  const nombre = c.nombre || c.cliente_nombre || c.articulo || c.proveedor || c.folio || c.email || "";
  return escaparHtml(nombre ? String(nombre) : "");
}

function etiquetaRegistro(reg) {
  if (reg.tabla === "tickets") {
    const tk = (ticketsCache || []).find((t) => String(t.id) === String(reg.registro_id));
    if (tk?.folio) return tk.folio;
    if (reg.cambios?.folio && !String(reg.cambios.folio).startsWith("TMP")) return reg.cambios.folio;
  }
  return reg.registro_id ? "#" + reg.registro_id : "";
}

async function cargarBitacora() {
  await cargarConflictos();
  const tbody = document.getElementById("lista-bitacora");
  if (!tbody || !tieneAlgunRol([])) return;
  if (!estaEnLinea()) {
    tbody.innerHTML = `<tr><td colspan="6" class="texto-suave">La bitácora se consulta con conexión al servidor.</td></tr>`;
    return;
  }
  const params = new URLSearchParams();
  const val = (id) => document.getElementById(id)?.value?.trim() || "";
  if (val("bit-usuario")) params.set("usuario_id", val("bit-usuario"));
  if (val("bit-tabla")) params.set("tabla", val("bit-tabla"));
  if (val("bit-desde")) params.set("desde", val("bit-desde"));
  if (val("bit-hasta")) params.set("hasta", val("bit-hasta"));
  if (val("bit-origen")) params.set("origen", val("bit-origen"));
  if (val("bit-registro")) params.set("registro_id", val("bit-registro").replace(/^T-0*/i, ""));
  const res = await apiFetch("/bitacora?" + params.toString());
  if (!res.ok) {
    tbody.innerHTML = `<tr><td colspan="6" class="texto-error">${escaparHtml(await leerError(res))}</td></tr>`;
    return;
  }
  const datos = await res.json();
  const selUsuario = document.getElementById("bit-usuario");
  if (selUsuario && selUsuario.options.length <= 1) {
    selUsuario.innerHTML = `<option value="">Todos</option>` + datos.usuarios.map((u) => `<option value="${u.id}">${escaparHtml(u.nombre)}</option>`).join("");
    if (params.get("usuario_id")) selUsuario.value = params.get("usuario_id");
  }
  const selTabla = document.getElementById("bit-tabla");
  if (selTabla && selTabla.options.length <= 1) {
    selTabla.innerHTML = `<option value="">Todos</option>` + Object.entries(NOMBRES_APARTADO).map(([k, v]) => `<option value="${k}">${escaparHtml(v)}</option>`).join("");
    if (params.get("tabla")) selTabla.value = params.get("tabla");
  }
  if (!datos.registros.length) {
    tbody.innerHTML = `<tr><td colspan="6" class="texto-suave">Sin cambios con esos filtros.</td></tr>`;
    return;
  }
  const acciones = { alta: "Creó", cambio: "Modificó", baja: "Eliminó" };
  tbody.innerHTML = datos.registros
    .map((r) => {
      const sin = r.origen === "sin_conexion";
      const llego = sin && r.hora !== r.hora_real ? `<br><small class="texto-suave">subido ${escaparHtml(r.hora)}</small>` : "";
      return `
      <tr>
        <td data-label="Cuándo">${escaparHtml(r.hora_real)}${llego}</td>
        <td data-label="Usuario">${escaparHtml(r.usuario)} ${sin ? '<span class="badge amarillo">sin conexión</span>' : ""}</td>
        <td data-label="Apartado">${escaparHtml(NOMBRES_APARTADO[r.tabla] || r.tabla)}</td>
        <td data-label="Registro">${escaparHtml(etiquetaRegistro(r))}</td>
        <td data-label="Acción">${acciones[r.accion] || r.accion}</td>
        <td data-label="Qué cambió" class="celda-cambios">${describirCambios(r)}</td>
      </tr>`;
    })
    .join("");
}

// ---------------------------------------------------------------- conflictos

async function cargarConflictos() {
  const cont = document.getElementById("lista-conflictos");
  if (!cont || !estaEnLinea()) return;
  const res = await apiFetch("/conflictos");
  if (!res.ok) {
    cont.innerHTML = `<p class="texto-suave">${escaparHtml(await leerError(res))}</p>`;
    return;
  }
  const lista = await res.json();
  if (!lista.length) {
    cont.innerHTML = `<p class="texto-suave">✅ No hay conflictos pendientes.</p>`;
    return;
  }
  cont.innerHTML = lista
    .map(
      (c) => `
      <div class="tarjeta-conflicto">
        <div><strong>${escaparHtml(NOMBRES_APARTADO[c.tabla] || c.tabla)} ${escaparHtml(c.folio || "#" + c.registro_id)}</strong> · campo <strong>${escaparHtml(NOMBRES_CAMPO[c.campo] || c.campo)}</strong></div>
        <div class="fila-form">
          <div><small class="texto-suave">En el servidor (se quedó este)</small><div>${escaparHtml(textoValor(c.valor_servidor))}</div></div>
          <div><small class="texto-suave">${escaparHtml(c.usuario || "Dispositivo")} sin conexión · ${escaparHtml(c.hora_real || "")}</small><div>${escaparHtml(textoValor(c.valor_dispositivo))}</div></div>
        </div>
        <div style="display:flex; gap:6px;">
          <button type="button" class="btn-secundario btn-sm" onclick="resolverConflicto(${c.id}, 'servidor')">Dejar el del servidor</button>
          <button type="button" class="btn-amarillo btn-sm" onclick="resolverConflicto(${c.id}, 'dispositivo')">Usar el del dispositivo</button>
        </div>
      </div>`
    )
    .join("");
}

async function resolverConflicto(id, usar) {
  const res = await apiFetch(`/conflictos/${id}/resolver`, { method: "POST", body: JSON.stringify({ usar }) });
  if (!res.ok) return alert(await leerError(res));
  await cargarConflictos();
  if (usar === "dispositivo" && typeof cargarTickets === "function") cargarTickets();
}

// ---------------------------------------------------------------- respaldos

const NOMBRES_CAPA = {
  diario: "Diario", semanal: "Semanal", mensual: "Mensual", anual: "Anual", manual: "Manual",
  "antes-de-actualizar": "Antes de actualizar", "antes-de-restaurar": "Antes de restaurar",
};

async function cargarRespaldos() {
  const tbody = document.getElementById("lista-respaldos");
  const estadoEl = document.getElementById("estado-respaldos");
  if (!tbody) return;
  if (!estaEnLinea()) {
    tbody.innerHTML = `<tr><td colspan="4" class="texto-suave">Los respaldos se manejan desde la PC del servidor, con conexión.</td></tr>`;
    return;
  }
  const res = await apiFetch("/respaldos");
  if (!res.ok) {
    tbody.innerHTML = `<tr><td colspan="4" class="texto-error">${escaparHtml(await leerError(res))}</td></tr>`;
    return;
  }
  const d = await res.json();
  if (estadoEl) {
    const e = d.estado || {};
    estadoEl.innerHTML = e.fecha
      ? `<span class="badge ${e.ok ? "verde" : "rojo"}">${e.ok ? "✓ Último respaldo correcto" : "⚠ Falló el último respaldo"}</span> ${escaparHtml(e.fecha)} — ${escaparHtml(e.mensaje || "")}<br><small class="texto-suave">Carpeta: ${escaparHtml(d.carpeta)}</small>`
      : `<span class="badge amarillo">Aún no hay respaldos</span> El primero se hace esta noche, o con «Respaldar ahora».`;
  }
  if (!d.respaldos.length) {
    tbody.innerHTML = `<tr><td colspan="4" class="texto-suave">Sin respaldos todavía.</td></tr>`;
    return;
  }
  tbody.innerHTML = d.respaldos
    .map(
      (r) => `
      <tr>
        <td data-label="Fecha">${escaparHtml(r.fecha)}</td>
        <td data-label="Tipo">${escaparHtml(NOMBRES_CAPA[r.capa] || r.capa)}</td>
        <td data-label="Tamaño">${r.tamano_kb} KB</td>
        <td data-label="Acción"><button type="button" class="btn-amarillo btn-sm" onclick="restaurarRespaldo('${escaparHtml(r.archivo)}', '${escaparHtml(r.fecha)}')">↩ Restaurar</button></td>
      </tr>`
    )
    .join("");
}

async function respaldarAhora() {
  const btn = document.getElementById("btn-respaldar-ahora");
  if (btn) {
    btn.disabled = true;
    btn.textContent = "Respaldando…";
  }
  try {
    const res = await apiFetch("/respaldos/ahora", { method: "POST" });
    if (!res.ok) alert(await leerError(res));
    else mostrarAvisoSistema("Respaldo listo", "Se guardó y se comprobó.");
  } finally {
    if (btn) {
      btn.disabled = false;
      btn.textContent = "💾 Respaldar ahora";
    }
    cargarRespaldos();
  }
}

async function restaurarRespaldo(archivo, fecha) {
  const r = prompt(
    `Vas a regresar TODA la base al respaldo del ${fecha}.\n\nLo que se hizo después se pierde de la base (antes se guarda un respaldo de cómo está ahora, por si te equivocas).\n\nEscribe RESTAURAR para continuar:`
  );
  if (r !== "RESTAURAR") return;
  mostrarAvisoSistema("Restaurando…", "No cierres la aplicación.");
  const res = await apiFetch("/respaldos/restaurar", { method: "POST", body: JSON.stringify({ archivo }) });
  if (!res.ok) return alert(await leerError(res));
  mostrarAvisoSistema("Base restaurada", "Se recargan los datos.");
  setTimeout(() => location.reload(), 1500);
}

// ---------------------------------------------------------------- inicio

function inicializarSistema() {
  const roles = document.getElementById("nu-roles");
  if (roles) roles.innerHTML = casillasRoles("nu-roles", ["vendedor"]);
  document.getElementById("form-nuevo-usuario")?.addEventListener("submit", crearUsuario);
  document.getElementById("btn-respaldar-ahora")?.addEventListener("click", respaldarAhora);
  ["bit-usuario", "bit-tabla", "bit-desde", "bit-hasta", "bit-origen"].forEach((id) =>
    document.getElementById(id)?.addEventListener("change", cargarBitacora)
  );
  document.getElementById("bit-registro")?.addEventListener("change", cargarBitacora);
}
