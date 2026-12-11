-- 013: máquinas (CNC, CO2, MOPA, láser de metal…) y cierre de corte con máquina y tiempo de láser.
-- El acomodo se hace en TraceDraw sobre la plantilla de la placa; el POS lo valida y lo guarda.
SET client_min_messages = warning;

CREATE TABLE IF NOT EXISTS maquinas (
    id         serial PRIMARY KEY,
    nombre     text NOT NULL,
    tipo       text NOT NULL DEFAULT 'CO2',
    notas      text,
    activo     boolean NOT NULL DEFAULT true,
    creado_en  timestamptz NOT NULL DEFAULT now()
);
-- Sin nombres repetidos aunque cambien mayúsculas o espacios ("Láser 1" = "láser  1 ").
CREATE UNIQUE INDEX IF NOT EXISTS maquinas_nombre_unico ON maquinas (lower(regexp_replace(trim(nombre), '\s+', ' ', 'g')));

ALTER TABLE acomodos ADD COLUMN IF NOT EXISTS maquina_id integer REFERENCES maquinas(id);
ALTER TABLE acomodos ADD COLUMN IF NOT EXISTS placa_elegida_id integer;
ALTER TABLE acomodos ADD COLUMN IF NOT EXISTS origen text NOT NULL DEFAULT 'nestbolt';  -- nestbolt | tracedraw

DO $$
BEGIN
    IF to_regclass('public.maquinas') IS NOT NULL THEN
        EXECUTE 'DROP TRIGGER IF EXISTS trg_bitacora ON maquinas';
        EXECUTE 'CREATE TRIGGER trg_bitacora AFTER INSERT OR UPDATE OR DELETE ON maquinas FOR EACH ROW EXECUTE FUNCTION fn_bitacora()';
    END IF;
END $$;
