-- Ticket de PRUEBA con varias pedacerías chicas, para probar «Varias pedacerías» en TraceDraw.
-- Cambia el nombre del material en la línea de abajo (tal como aparece en el POS).
\set material 'MDF 3mm'
\set ON_ERROR_STOP on

BEGIN;

-- Por si los contadores de id quedaron atrás (datos importados).
SELECT setval(pg_get_serial_sequence('tickets', 'id'), GREATEST((SELECT max(id) FROM tickets), 1)) \gset
SELECT setval(pg_get_serial_sequence('placas', 'id'), GREATEST((SELECT max(id) FROM placas), 1)) \gset

-- El material (si no existe con ese nombre, aquí se detiene sin cambiar nada).
SELECT id AS mat, nombre AS mat_nombre FROM materiales WHERE nombre ILIKE :'material' ORDER BY id LIMIT 1 \gset

-- El ticket de prueba con ese material.
INSERT INTO tickets (folio, cliente_nombre, descripcion, datos_v2)
VALUES ('PRUEBA-TMP', 'Prueba pedaceria', 'PRUEBA varias pedacerías (se puede borrar)',
        jsonb_build_object('prueba', true, 'materiales', jsonb_build_array(
            jsonb_build_object('material_id', :mat, 'material_uso', 'Nuevo', 'concepto', :'mat_nombre'))))
RETURNING id AS tid \gset
UPDATE tickets SET folio = 'T-' || lpad(:tid::text, 4, '0'),
                   carpeta = 'tickets/T-' || lpad(:tid::text, 4, '0') || '_Prueba_pedaceria'
WHERE id = :tid;

-- Pedacerías de prueba (ancho × alto en mm). Pensadas para piezas de 10×10 cm y 5×5 cm:
-- ninguna sola alcanza para varias piezas grandes, así que el POS tiene que repartirlas.
-- Si hay una placa entera del material, cuelgan de ella (salen como 12.1, 12.2…).
INSERT INTO placas (material_id, tipo, ancho_mm, alto_mm, area_util_mm2, estado, origen, notas, placa_padre_id)
SELECT :mat, 'retazo', m.ancho, m.alto, m.ancho * m.alto, 'disponible', 'manual', 'PRUEBA varias pedacerías',
       (SELECT id FROM placas WHERE material_id = :mat AND tipo = 'placa' ORDER BY id LIMIT 1)
FROM (VALUES (110, 110), (115, 110), (165, 110), (60, 60), (120, 60)) AS m(ancho, alto);

COMMIT;

SELECT folio AS "Ticket de prueba", :'mat_nombre' AS material FROM tickets WHERE id = :tid;
SELECT etiqueta_placa(id) AS pedaceria, ancho_mm::int || ' × ' || alto_mm::int || ' mm' AS medida
FROM placas WHERE notas = 'PRUEBA varias pedacerías' AND estado = 'disponible' ORDER BY id;
