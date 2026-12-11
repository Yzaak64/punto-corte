-- 014: un acomodo confirmado aparta SOLO la huella de sus piezas en la placa (como si ya se hubiera
-- cortado); el resto de la placa sigue disponible para otros trabajos. Al cerrar el corte, esa huella
-- pasa a zonas cortadas.
SET client_min_messages = warning;
ALTER TABLE placas ADD COLUMN IF NOT EXISTS zonas_apartadas jsonb NOT NULL DEFAULT '[]'::jsonb;
-- Placas que quedaron completas como 'reservada' por la versión anterior siguen funcionando igual.
