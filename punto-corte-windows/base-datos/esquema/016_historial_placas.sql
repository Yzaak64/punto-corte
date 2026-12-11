-- 016: historial de placas. Cada acomodo guarda la huella que dejó en cada placa (para revertir un
-- corte rellenando esa huella) y un acomodo puede quedar «revertido».
ALTER TABLE acomodos ADD COLUMN IF NOT EXISTS huellas jsonb;
ALTER TABLE acomodos ADD COLUMN IF NOT EXISTS revertido_en timestamptz;
DO $$
DECLARE c text;
BEGIN
    FOR c IN SELECT conname FROM pg_constraint
             WHERE conrelid = 'acomodos'::regclass AND contype = 'c' AND pg_get_constraintdef(oid) LIKE '%propuesto%'
    LOOP
        EXECUTE format('ALTER TABLE acomodos DROP CONSTRAINT %I', c);
    END LOOP;
END $$;
ALTER TABLE acomodos ADD CONSTRAINT acomodos_estado_check
    CHECK (estado IN ('propuesto', 'confirmado', 'cortado', 'cancelado', 'revertido'));
