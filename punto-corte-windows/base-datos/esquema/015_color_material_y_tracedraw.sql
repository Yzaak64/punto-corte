-- 015: color de relleno por material (se usa en TraceDraw para dibujar la placa).
ALTER TABLE materiales ADD COLUMN IF NOT EXISTS color_relleno text DEFAULT '#d9b38c';

-- Materiales con proveedor que no se compraron desde el programa (regalo, compra por fuera…):
-- aparecen también en Proveedores.
INSERT INTO proveedores_costos (proveedor, articulo, telefono, ancho_cm, alto_cm, cantidad, unidad, precio_unitario, precio_total, lugar, link, material_id, contenido)
SELECT trim(m.proveedor), m.nombre, m.telefono, m.ancho_cm, m.alto_cm, 1, m.unidad, COALESCE(m.costo_placa, 0), COALESCE(m.costo_placa, 0), m.lugar, m.link, m.id, m.contenido
FROM materiales m
WHERE COALESCE(m.activo, TRUE) AND NOT COALESCE(m.es_pedaceria, FALSE) AND COALESCE(m.en_catalogo, TRUE) AND trim(COALESCE(m.proveedor, '')) <> ''
  AND NOT EXISTS (
      SELECT 1 FROM proveedores_costos p
      WHERE COALESCE(p.activo, TRUE) AND p.material_id = m.id AND lower(trim(p.proveedor)) = lower(trim(m.proveedor))
  );
