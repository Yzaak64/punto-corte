-- 018: el ticket separa Corte, Diseño y Mano de obra (antes era un solo importe, que queda en
-- mano_obra), y cada placa o pedacería tiene una etiqueta que dice de dónde salió: la placa 12
-- es «12», la primera pedacería que salió de ella «12.1», la que salió de esa «12.1.1».
SET client_min_messages = warning;

ALTER TABLE tickets ADD COLUMN IF NOT EXISTS costo_corte NUMERIC(12,2) NOT NULL DEFAULT 0;
ALTER TABLE tickets ADD COLUMN IF NOT EXISTS costo_diseno NUMERIC(12,2) NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_placas_padre ON placas(placa_padre_id);

CREATE OR REPLACE FUNCTION etiqueta_placa(p_id integer) RETURNS text
LANGUAGE sql STABLE AS $$
    WITH RECURSIVE cadena AS (
        SELECT id, placa_padre_id, 0 AS nivel FROM placas WHERE id = p_id
        UNION ALL
        SELECT p.id, p.placa_padre_id, c.nivel + 1
        FROM placas p JOIN cadena c ON p.id = c.placa_padre_id
        WHERE c.nivel < 30
    )
    SELECT string_agg(parte, '.' ORDER BY nivel DESC)
    FROM (
        SELECT c.nivel,
               CASE WHEN c.placa_padre_id IS NULL THEN c.id::text
                    ELSE (SELECT count(*) FROM placas h WHERE h.placa_padre_id = c.placa_padre_id AND h.id <= c.id)::text
               END AS parte
        FROM cadena c
    ) x
$$;
