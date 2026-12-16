-- 019: cada material decide qué tamaño ya es merma (lado menor en mm, ya existía como columna,
-- y área en cm²; vacío = todo se guarda como pedacería). Y la revisión de pedacería sin usar:
-- cuando una pedacería lleva muchos días sin usarse, el POS avisa para decidir si se conserva,
-- pasa a merma o se desecha. «revisada_en» guarda cuándo se decidió conservarla.
SET client_min_messages = warning;

ALTER TABLE materiales ADD COLUMN IF NOT EXISTS merma_area_cm2 NUMERIC(10,2);
ALTER TABLE placas ADD COLUMN IF NOT EXISTS revisada_en TIMESTAMPTZ;

INSERT INTO configuracion (clave, valor, descripcion) VALUES
    ('pedaceria_dias_sin_uso', '90', 'Días sin usarse para que una pedacería entre en la revisión (0 = no avisar)')
ON CONFLICT (clave) DO NOTHING;

-- El valor general de merma ya no se usa: cada material tiene el suyo (vacío = sin mínimo).
UPDATE configuracion SET descripcion = 'Sin uso: la merma se configura en cada material'
WHERE clave = 'tamano_merma_mm';
