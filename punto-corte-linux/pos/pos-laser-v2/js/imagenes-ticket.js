// Imágenes de referencia del ticket: pegar (Ctrl+V), arrastrar o elegir archivos, con vista previa.
// Las nuevas se suben al guardar el ticket (POST /tickets/:id/archivos con etapa=referencia).
// Las que ya están en el servidor se muestran descargándolas con la sesión activa.

let imagenesReferencia = []; // { uid, origen: "nueva"|"servidor", file?, archivoId?, nombre, url, porBorrar }

function esArchivoImagen(archivo) {
  return Boolean(archivo && archivo.type && archivo.type.startsWith("image/"));
}

function liberarUrlsImagenes() {
  imagenesReferencia.forEach((img) => {
    if (img.url && img.url.startsWith("blob:")) URL.revokeObjectURL(img.url);
  });
}

function limpiarImagenesReferencia() {
  liberarUrlsImagenes();
  imagenesReferencia = [];
  const input = document.getElementById("tk-imagen-ref");
  if (input) input.value = "";
  renderizarGaleriaImagenes();
}

function agregarImagenesReferencia(archivos) {
  const validos = Array.from(archivos || []).filter(esArchivoImagen);
  validos.forEach((file, i) => {
    const extension = (file.type.split("/")[1] || "png").replace("jpeg", "jpg");
    const nombre = file.name && file.name !== "image.png" ? file.name : `captura-${Date.now()}-${i + 1}.${extension}`;
    imagenesReferencia.push({
      uid: generarUuid(),
      origen: "nueva",
      file: new File([file], nombre, { type: file.type }),
      nombre,
      url: URL.createObjectURL(file),
      porBorrar: false,
    });
  });
  renderizarGaleriaImagenes();
  return validos.length;
}

function quitarImagenReferencia(uid) {
  const img = imagenesReferencia.find((i) => i.uid === uid);
  if (!img) return;
  if (img.origen === "servidor") {
    // Se marca y se borra del servidor hasta que se guarde el ticket (se puede deshacer).
    img.porBorrar = !img.porBorrar;
  } else {
    if (img.url) URL.revokeObjectURL(img.url);
    imagenesReferencia = imagenesReferencia.filter((i) => i.uid !== uid);
  }
  renderizarGaleriaImagenes();
}

// Reemplazar: la nueva entra en su lugar y la anterior se quita al guardar el ticket.
function reemplazarImagenReferencia(uid, archivos) {
  const f = archivos?.[0];
  const img = imagenesReferencia.find((i) => i.uid === uid);
  if (!f || !img) return;
  if (!/^image\//.test(f.type)) {
    alert("Elige una imagen.");
    return;
  }
  const nueva = { uid: generarUuid(), origen: "nueva", file: new File([f], f.name, { type: f.type }), nombre: f.name, url: URL.createObjectURL(f), porBorrar: false };
  const i = imagenesReferencia.indexOf(img);
  if (img.origen === "servidor") {
    img.porBorrar = true;
    imagenesReferencia.splice(i + 1, 0, nueva);
  } else {
    if (img.url) URL.revokeObjectURL(img.url);
    imagenesReferencia.splice(i, 1, nueva);
  }
  renderizarGaleriaImagenes();
}

function renderizarGaleriaImagenes() {
  const galeria = document.getElementById("galeria-imagenes-ref");
  if (!galeria) return;
  galeria.innerHTML = imagenesReferencia
    .map((img) => {
      const titulo = img.porBorrar ? "Deshacer" : "Quitar imagen";
      const icono = img.porBorrar ? "↺" : "✖";
      const imagen = img.url
        ? `<img src="${escaparHtml(img.url)}" alt="${escaparHtml(img.nombre)}" onclick="abrirVisorImagen('${img.uid}')" />`
        : `<div class="texto-suave" style="padding:8px;font-size:12px;">Cargando…</div>`;
      return `
        <div class="miniatura-imagen ${img.porBorrar ? "por-borrar" : ""}">
          ${imagen}
          <button type="button" class="quitar" title="${titulo}" aria-label="${titulo}" onclick="quitarImagenReferencia('${img.uid}')">${icono}</button>
          <div class="acciones-imagen">
            ${img.archivoId ? `<button type="button" title="Guardar en esta computadora" onclick="descargarArchivo(${img.archivoId}, '${escaparHtml(img.nombre).replace(/'/g, "&#39;")}')">⬇</button>` : ""}
            <label title="Reemplazar por otra imagen">↻<input type="file" accept="image/*" hidden onchange="reemplazarImagenReferencia('${img.uid}', this.files)" /></label>
          </div>
          <span class="etiqueta">${img.origen === "nueva" ? "Nueva · " : ""}${escaparHtml(img.nombre)}</span>
        </div>`;
    })
    .join("");
}

function abrirVisorImagen(uid) {
  const img = imagenesReferencia.find((i) => i.uid === uid);
  if (!img || !img.url) return;
  const visor = document.getElementById("visor-imagen");
  document.getElementById("visor-imagen-img").src = img.url;
  document.getElementById("visor-imagen-nombre").textContent = img.nombre;
  visor?.classList.remove("oculto");
}

function cerrarVisorImagen(evento) {
  if (evento && evento.target && evento.target.id === "visor-imagen-img") return;
  document.getElementById("visor-imagen")?.classList.add("oculto");
}

// Carga las imágenes que el ticket ya tiene en el servidor.
async function cargarImagenesReferenciaTicket(ticket) {
  limpiarImagenesReferencia();
  let archivos = Array.isArray(ticket?.archivos) ? ticket.archivos : [];
  // La lista de archivos se pide al servidor: la copia local puede no tenerla al día.
  if (ticket?.id != null && !String(ticket.id).startsWith("local-") && estaEnLinea()) {
    try {
      const res = await apiFetch(`/tickets/${ticket.id}`);
      if (res.ok) {
        const fresco = await res.json();
        archivos = Array.isArray(fresco.archivos) ? fresco.archivos : archivos;
        ticket.archivos = archivos;
      }
    } catch (_) {}
  }
  const referencias = archivos.filter((a) => {
    const etapa = String(a.etapa || a.tipo || "").toLowerCase();
    const nombre = String(a.nombre || a.nombre_original || "");
    return a.id != null && (etapa === "referencia" || /\.(png|jpe?g|webp|gif|bmp)$/i.test(nombre));
  });

  imagenesReferencia = referencias.map((a) => ({
    uid: generarUuid(),
    origen: "servidor",
    archivoId: a.id,
    nombre: a.nombre || a.nombre_original || `imagen-${a.id}`,
    url: null,
    porBorrar: false,
  }));
  renderizarGaleriaImagenes();

  await Promise.all(
    imagenesReferencia.map(async (img) => {
      try {
        const res = await apiFetch(`/archivos/${img.archivoId}/descargar?inline=1`);
        if (!res.ok) return;
        img.url = URL.createObjectURL(await res.blob());
      } catch (_) {
        // Sin conexión: la miniatura queda pendiente, el archivo sigue en el servidor.
      }
    })
  );
  renderizarGaleriaImagenes();
}

// Se llama después de guardar el ticket. Sube las nuevas y borra las marcadas.
async function sincronizarImagenesReferencia(ticketId) {
  if (ticketId == null) return;
  const nuevas = imagenesReferencia.filter((i) => i.origen === "nueva");
  const porBorrar = imagenesReferencia.filter((i) => i.origen === "servidor" && i.porBorrar);
  const esLocal = String(ticketId).startsWith("local-");

  if (nuevas.length > 0) {
    const fd = new FormData();
    fd.append("etapa", "referencia");
    nuevas.forEach((img) => fd.append("archivos", img.file, img.nombre));
    const endpoint = `/tickets/${ticketId}/archivos`;
    let subido = false;
    if (!esLocal && estaEnLinea()) {
      try {
        const res = await apiFetch(endpoint, { method: "POST", body: fd });
        subido = res.ok;
      } catch (_) {}
    }
    if (!subido) {
      encolarOperacionOffline({ endpoint, method: "POST", body: fd, descripcion: `Subir ${nuevas.length} imagen(es) al ticket ${ticketId}` });
    }
  }

  for (const img of porBorrar) {
    const endpoint = `/archivos/${img.archivoId}`;
    let borrado = false;
    if (estaEnLinea()) {
      try {
        const res = await apiFetch(endpoint, { method: "DELETE" });
        borrado = res.ok;
      } catch (_) {}
    }
    if (!borrado) encolarOperacionOffline({ endpoint, method: "DELETE", descripcion: `Borrar imagen ${img.nombre}` });
  }
}

function inicializarImagenesReferencia() {
  const zona = document.getElementById("zona-pegar-imagen");
  const input = document.getElementById("tk-imagen-ref");
  if (!zona || !input) return;

  zona.addEventListener("click", () => input.click());
  zona.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      input.click();
    }
  });
  input.addEventListener("change", () => {
    agregarImagenesReferencia(input.files);
    input.value = "";
  });

  ["dragenter", "dragover"].forEach((ev) =>
    zona.addEventListener(ev, (e) => {
      e.preventDefault();
      zona.classList.add("arrastrando");
    })
  );
  ["dragleave", "drop"].forEach((ev) =>
    zona.addEventListener(ev, (e) => {
      e.preventDefault();
      zona.classList.remove("arrastrando");
    })
  );
  zona.addEventListener("drop", (e) => agregarImagenesReferencia(e.dataTransfer?.files));

  // Ctrl+V en cualquier parte del modal del ticket.
  document.addEventListener("paste", (e) => {
    const modal = document.getElementById("modal-ticket");
    if (!modal || modal.classList.contains("oculto")) return;
    const archivos = Array.from(e.clipboardData?.items || [])
      .filter((it) => it.kind === "file" && it.type.startsWith("image/"))
      .map((it) => it.getAsFile())
      .filter(Boolean);
    if (archivos.length === 0) return;
    e.preventDefault();
    agregarImagenesReferencia(archivos);
  });

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") cerrarVisorImagen();
  });
}
