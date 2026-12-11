// Escape en las ventanas emergentes (ticket, compra, material, proveedor…):
// - sin cambios: se cierra;
// - con cambios: pregunta Guardar / Salir sin guardar / Seguir editando;
// - si al guardar faltan datos mínimos: dice cuáles y deja seguir editando o salir sin guardar.

const pilaModales = [];

function estadoDeModal(modal) {
  const form = modal.querySelector("form");
  const campos = form
    ? Array.from(form.elements)
        .filter((el) => el.id && !["button", "submit", "reset"].includes(el.type))
        .map((el) => [el.id, el.type === "checkbox" || el.type === "radio" ? el.checked : el.type === "file" ? (el.files?.length || 0) : el.value])
    : [];
  const extra =
    modal.id === "modal-ticket"
      ? {
          materiales: (window.materialesTicketActual || []).map(({ uid, ...r }) => r),
          inventario: (window.inventarioTicketActual || []).map(({ uid, ...r }) => r),
          imagenes: typeof imagenesReferencia !== "undefined" ? imagenesReferencia.filter((i) => i.origen === "nueva" || i.porBorrar).length : 0,
        }
      : null;
  return JSON.stringify([campos, extra]);
}

function tomarInstantanea(id) {
  const modal = document.getElementById(id);
  if (modal) modal.dataset.instantanea = estadoDeModal(modal);
}

// Se envuelven abrir y cerrar para saber qué ventana está arriba y cómo estaba al abrirse.
const abrirModalOriginal = abrirModal;
abrirModal = function (id) {
  abrirModalOriginal(id);
  const i = pilaModales.indexOf(id);
  if (i >= 0) pilaModales.splice(i, 1);
  pilaModales.push(id);
  // Después de que se llenaron los campos.
  setTimeout(() => tomarInstantanea(id), 60);
};
const cerrarModalOriginal = cerrarModal;
cerrarModal = function (id) {
  cerrarModalOriginal(id);
  const i = pilaModales.indexOf(id);
  if (i >= 0) pilaModales.splice(i, 1);
};

function modalArriba() {
  for (let i = pilaModales.length - 1; i >= 0; i--) {
    const el = document.getElementById(pilaModales[i]);
    if (el && !el.classList.contains("oculto")) return el;
    pilaModales.splice(i, 1);
  }
  const abiertos = Array.from(document.querySelectorAll(".modal:not(.oculto)"));
  return abiertos[abiertos.length - 1] || null;
}

function nombreCampo(el) {
  const label = el.id ? document.querySelector(`label[for="${el.id}"]`) : null;
  const texto = (label?.textContent || el.placeholder || el.name || el.id || "campo").replace(/\*/g, "").trim();
  return texto;
}

// Diálogo propio con varios botones (el confirm del navegador solo tiene dos).
let dialogoAbierto = null;
function preguntar(titulo, mensaje, opciones) {
  return new Promise((resolver) => {
    const fondo = document.createElement("div");
    fondo.className = "dialogo-fondo";
    fondo.innerHTML = `
      <div class="dialogo-caja" role="alertdialog" aria-modal="true">
        <h3>${escaparHtml(titulo)}</h3>
        <div class="dialogo-mensaje">${mensaje}</div>
        <div class="dialogo-botones">${opciones
          .map((o, i) => `<button type="button" class="${o.clase || "btn-secundario"}" data-i="${i}">${escaparHtml(o.texto)}</button>`)
          .join("")}</div>
      </div>`;
    const cerrar = (valor) => {
      fondo.remove();
      dialogoAbierto = null;
      resolver(valor);
    };
    fondo.querySelectorAll("button").forEach((b) => b.addEventListener("click", () => cerrar(opciones[Number(b.dataset.i)].valor)));
    dialogoAbierto = { cancelar: () => cerrar("seguir") };
    document.body.appendChild(fondo);
    fondo.querySelector(".btn-primario, .btn-verde")?.focus() || fondo.querySelector("button")?.focus();
  });
}

async function escapeEnModal(modal) {
  const form = modal.querySelector("form");
  const cambio = form && modal.dataset.instantanea != null && modal.dataset.instantanea !== estadoDeModal(modal);
  if (!cambio) {
    cerrarModal(modal.id);
    return;
  }
  const r = await preguntar("¿Guardar los cambios?", "Hiciste cambios en esta ventana.", [
    { texto: "Seguir editando", valor: "seguir" },
    { texto: "Salir sin guardar", valor: "salir", clase: "btn-rojo" },
    { texto: "Guardar", valor: "guardar", clase: "btn-verde" },
  ]);
  if (r === "salir") return cerrarModal(modal.id);
  if (r !== "guardar") return;

  const invalidos = Array.from(form.querySelectorAll(":invalid")).filter((el) => el.offsetParent !== null || el.type === "hidden");
  if (invalidos.length) {
    const lista = [...new Set(invalidos.map(nombreCampo))].map((n) => `<li>${escaparHtml(n)}</li>`).join("");
    const r2 = await preguntar("Faltan datos para guardar", `Para guardar hace falta como mínimo:<ul>${lista}</ul>`, [
      { texto: "Salir sin guardar", valor: "salir", clase: "btn-rojo" },
      { texto: "Completar los datos", valor: "seguir", clase: "btn-primario" },
    ]);
    if (r2 === "salir") return cerrarModal(modal.id);
    invalidos[0].focus();
    invalidos[0].reportValidity?.();
    return;
  }
  form.requestSubmit();
}

document.addEventListener(
  "keydown",
  (e) => {
    if (e.key !== "Escape") return;
    if (dialogoAbierto) {
      e.preventDefault();
      e.stopPropagation();
      dialogoAbierto.cancelar();
      return;
    }
    const visor = document.getElementById("visor-imagen");
    if (visor && !visor.classList.contains("oculto")) return; // el visor de imágenes se cierra solo
    const modal = modalArriba();
    if (!modal) return;
    e.preventDefault();
    e.stopPropagation();
    escapeEnModal(modal);
  },
  true
);
