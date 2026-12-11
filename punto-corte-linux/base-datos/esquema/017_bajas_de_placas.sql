-- 017: placas o retazos dados de baja (rotos, usados fuera del sistema, fantasma). El costo del
-- material que se pierde cuenta en el balance; si se restaura, deja de contar.
CREATE TABLE IF NOT EXISTS placas_bajas (
    id SERIAL PRIMARY KEY,
    placa_id INTEGER NOT NULL REFERENCES placas(id) ON DELETE CASCADE,
    material_id INTEGER REFERENCES materiales(id) ON DELETE SET NULL,
    motivo TEXT NOT NULL DEFAULT '',
    area_mm2 DOUBLE PRECISION NOT NULL DEFAULT 0,
    costo NUMERIC(12,2) NOT NULL DEFAULT 0,
    usuario TEXT,
    creado_en TIMESTAMPTZ NOT NULL DEFAULT now(),
    restaurado_en TIMESTAMPTZ
);
CREATE INDEX IF NOT EXISTS idx_placas_bajas_placa ON placas_bajas(placa_id);
