-- Borra el ticket de prueba (con sus acomodos y archivos en la base) y las pedacerías de prueba,
-- también las que hayan salido de ellas al cortar.
\set ON_ERROR_STOP on
BEGIN;
WITH RECURSIVE prueba AS (
    SELECT id FROM placas WHERE notas = 'PRUEBA varias pedacerías'
    UNION
    SELECT p.id FROM placas p JOIN prueba ON p.placa_padre_id = prueba.id
)
DELETE FROM placas WHERE id IN (SELECT id FROM prueba);
DELETE FROM tickets WHERE (datos_v2 ->> 'prueba')::boolean IS TRUE AND cliente_nombre = 'Prueba pedaceria';
COMMIT;
SELECT 'Prueba borrada' AS listo;
