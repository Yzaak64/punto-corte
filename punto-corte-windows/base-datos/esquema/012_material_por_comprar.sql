-- 012: material nuevo que todavía no se compra.
-- Se crea desde «✨ Otro» en el ticket o al agregar en Compras algo que no existe.
-- No aparece en Materiales hasta que su compra se marca como comprada (en_catalogo = TRUE).
SET client_min_messages = warning;
ALTER TABLE materiales ADD COLUMN IF NOT EXISTS en_catalogo boolean NOT NULL DEFAULT true;
