-- ============================================================
-- MIGRACIÓN 010: Flujo v2 (Proveedor → Compra → Material → Ticket),
-- archivos por carpetas, colores configurables, tarifas, placas con huecos,
-- reservas de material, acomodo con Nestbolt y cierre de corte.
--
-- Solo AGREGA tablas, columnas y valores. No borra ni renombra datos.
-- Se puede correr varias veces. Córrela con psql (no dentro de BEGIN/COMMIT):
--   psql "$DATABASE_URL" -f 010_flujo_v2_diseno_pedaceria.sql
-- ============================================================

-- ---------- Estados que usa la v2 ----------
ALTER TYPE estado_produccion ADD VALUE IF NOT EXISTS 'cotizacion';
ALTER TYPE estado_produccion ADD VALUE IF NOT EXISTS 'por_disenar';
ALTER TYPE estado_produccion ADD VALUE IF NOT EXISTS 'por_cortar';
ALTER TYPE estado_produccion ADD VALUE IF NOT EXISTS 'correccion';
ALTER TYPE estado_produccion ADD VALUE IF NOT EXISTS 'en_corte';

-- ---------- Tickets ----------
ALTER TABLE tickets
    ADD COLUMN IF NOT EXISTS lugar TEXT,
    ADD COLUMN IF NOT EXISTS link TEXT,
    ADD COLUMN IF NOT EXISTS anticipo_acordado NUMERIC(12,2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS fecha_tentativa DATE,
    ADD COLUMN IF NOT EXISTS fecha_evento DATE,
    ADD COLUMN IF NOT EXISTS responsable_diseno VARCHAR(100),
    ADD COLUMN IF NOT EXISTS responsable_corte VARCHAR(100),
    ADD COLUMN IF NOT EXISTS mano_obra NUMERIC(12,2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS notas TEXT,
    ADD COLUMN IF NOT EXISTS carpeta TEXT,
    ADD COLUMN IF NOT EXISTS datos_v2 JSONB NOT NULL DEFAULT '{}'::jsonb;

CREATE TABLE IF NOT EXISTS correcciones_ticket (
    id SERIAL PRIMARY KEY,
    ticket_id INTEGER NOT NULL REFERENCES tickets(id) ON DELETE CASCADE,
    nota TEXT NOT NULL,
    costo_extra NUMERIC(10,2) NOT NULL DEFAULT 0,
    creado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS notificaciones (
    id SERIAL PRIMARY KEY,
    tipo VARCHAR(50) NOT NULL DEFAULT 'info',
    titulo VARCHAR(200) NOT NULL,
    mensaje TEXT NOT NULL,
    leida BOOLEAN NOT NULL DEFAULT FALSE,
    usuario_id INTEGER,
    ticket_id INTEGER REFERENCES tickets(id) ON DELETE SET NULL,
    creado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

-- ---------- Inventario (piezas hechas) ----------
ALTER TABLE productos
    ADD COLUMN IF NOT EXISTS precio NUMERIC(12,2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS costo NUMERIC(12,2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS lugar TEXT,
    ADD COLUMN IF NOT EXISTS link TEXT,
    ADD COLUMN IF NOT EXISTS activo BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS datos_v2 JSONB NOT NULL DEFAULT '{}'::jsonb;

-- ---------- Materiales (catálogo: MDF 3mm, Acrílico 3mm...) ----------
CREATE TABLE IF NOT EXISTS materiales (
    id SERIAL PRIMARY KEY,
    codigo VARCHAR(80),
    nombre VARCHAR(150) NOT NULL,
    creado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE materiales
    ADD COLUMN IF NOT EXISTS codigo VARCHAR(80),
    ADD COLUMN IF NOT EXISTS proveedor TEXT,
    ADD COLUMN IF NOT EXISTS telefono TEXT,
    ADD COLUMN IF NOT EXISTS unidad TEXT,
    ADD COLUMN IF NOT EXISTS ancho_cm NUMERIC(12,3),
    ADD COLUMN IF NOT EXISTS alto_cm NUMERIC(12,3),
    ADD COLUMN IF NOT EXISTS costo_placa NUMERIC(12,4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS factor_multiplicador NUMERIC(12,4) NOT NULL DEFAULT 2,
    ADD COLUMN IF NOT EXISTS stock_actual INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS stock_minimo INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS lugar TEXT,
    ADD COLUMN IF NOT EXISTS link TEXT,
    ADD COLUMN IF NOT EXISTS es_pedaceria BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS activo BOOLEAN NOT NULL DEFAULT TRUE,
    -- Parámetros de acomodo por material (vacío = valor general de configuración)
    ADD COLUMN IF NOT EXISTS margen_borde_mm NUMERIC(8,3),
    ADD COLUMN IF NOT EXISTS separacion_mm NUMERIC(8,3),
    ADD COLUMN IF NOT EXISTS rotaciones TEXT,
    ADD COLUMN IF NOT EXISTS segundos_acomodo INTEGER,
    ADD COLUMN IF NOT EXISTS tamano_merma_mm NUMERIC(8,3),
    ADD COLUMN IF NOT EXISTS datos_v2 JSONB NOT NULL DEFAULT '{}'::jsonb;

-- ---------- Proveedores (precios) ----------
CREATE TABLE IF NOT EXISTS proveedores_costos (
    id SERIAL PRIMARY KEY,
    proveedor VARCHAR(150) NOT NULL DEFAULT '',
    articulo VARCHAR(150) NOT NULL DEFAULT '',
    creado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE proveedores_costos
    ADD COLUMN IF NOT EXISTS telefono TEXT,
    ADD COLUMN IF NOT EXISTS ancho_cm NUMERIC(12,3),
    ADD COLUMN IF NOT EXISTS alto_cm NUMERIC(12,3),
    ADD COLUMN IF NOT EXISTS cantidad NUMERIC(12,3) NOT NULL DEFAULT 1,
    ADD COLUMN IF NOT EXISTS unidad TEXT,
    ADD COLUMN IF NOT EXISTS es_paquete BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS precio_unitario NUMERIC(12,4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS precio_total NUMERIC(12,4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS lugar TEXT,
    ADD COLUMN IF NOT EXISTS link TEXT,
    ADD COLUMN IF NOT EXISTS material_id INTEGER REFERENCES materiales(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS activo BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS datos_v2 JSONB NOT NULL DEFAULT '{}'::jsonb;

-- ---------- Compras / faltantes ----------
CREATE TABLE IF NOT EXISTS compras_faltantes (
    id SERIAL PRIMARY KEY,
    nombre VARCHAR(150) NOT NULL DEFAULT '',
    cantidad_a_comprar NUMERIC(12,3) NOT NULL DEFAULT 1,
    estado VARCHAR(20) NOT NULL DEFAULT 'pendiente',
    creado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE compras_faltantes
    ADD COLUMN IF NOT EXISTS ticket_id INTEGER REFERENCES tickets(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS material_id INTEGER REFERENCES materiales(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS producto_id INTEGER,
    ADD COLUMN IF NOT EXISTS proveedor TEXT,
    ADD COLUMN IF NOT EXISTS telefono TEXT,
    ADD COLUMN IF NOT EXISTS ancho_cm NUMERIC(12,3),
    ADD COLUMN IF NOT EXISTS alto_cm NUMERIC(12,3),
    ADD COLUMN IF NOT EXISTS unidad TEXT,
    ADD COLUMN IF NOT EXISTS es_paquete BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS precio_unitario NUMERIC(12,4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS costo_estimado NUMERIC(12,2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS prioridad TEXT,
    ADD COLUMN IF NOT EXISTS motivo_compra TEXT NOT NULL DEFAULT 'falta_stock',
    ADD COLUMN IF NOT EXISTS lugar TEXT,
    ADD COLUMN IF NOT EXISTS link TEXT,
    ADD COLUMN IF NOT EXISTS aplicada_a_stock BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS actualizado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    ADD COLUMN IF NOT EXISTS datos_v2 JSONB NOT NULL DEFAULT '{}'::jsonb;

-- ---------- Gastos ----------
CREATE TABLE IF NOT EXISTS gastos_consumos (
    id SERIAL PRIMARY KEY,
    concepto VARCHAR(200) NOT NULL DEFAULT '',
    creado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE gastos_consumos
    ADD COLUMN IF NOT EXISTS ticket_id INTEGER REFERENCES tickets(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS tipo_gasto TEXT NOT NULL DEFAULT 'negocio',
    ADD COLUMN IF NOT EXISTS categoria TEXT,
    ADD COLUMN IF NOT EXISTS monto NUMERIC(12,2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS fecha DATE,
    ADD COLUMN IF NOT EXISTS estado TEXT,
    ADD COLUMN IF NOT EXISTS lugar TEXT,
    ADD COLUMN IF NOT EXISTS link TEXT,
    ADD COLUMN IF NOT EXISTS datos_v2 JSONB NOT NULL DEFAULT '{}'::jsonb;

-- Columnas antiguas obligatorias que la v2 no llena: se permiten vacías.
DO $$
DECLARE
    c RECORD;
BEGIN
    FOR c IN
        SELECT table_name, column_name
        FROM information_schema.columns
        WHERE table_schema = current_schema()
          AND is_nullable = 'NO'
          AND column_default IS NULL
          AND column_name <> 'id'
          AND (table_name, column_name) IN (
              ('compras_faltantes', 'codigo_barras'),
              ('compras_faltantes', 'cantidad_a_comprar'),
              ('proveedores_costos', 'costo_unitario'),
              ('materiales_ticket', 'concepto')
          )
    LOOP
        EXECUTE format('ALTER TABLE %I ALTER COLUMN %I DROP NOT NULL', c.table_name, c.column_name);
    END LOOP;
END $$;

-- ---------- Archivos del ticket ----------
ALTER TABLE archivos_ticket
    ADD COLUMN IF NOT EXISTS etapa TEXT,              -- referencia | tentativo | produccion
    ADD COLUMN IF NOT EXISTS version INTEGER,
    ADD COLUMN IF NOT EXISTS material_id INTEGER REFERENCES materiales(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS operacion TEXT,          -- corte | grabado_relleno | ... | acomodo
    ADD COLUMN IF NOT EXISTS ruta_relativa TEXT,
    ADD COLUMN IF NOT EXISTS mime TEXT,
    ADD COLUMN IF NOT EXISTS tamano_bytes BIGINT,
    ADD COLUMN IF NOT EXISTS analisis JSONB,
    ADD COLUMN IF NOT EXISTS acomodo_id INTEGER,
    ADD COLUMN IF NOT EXISTS subido_por TEXT;
CREATE INDEX IF NOT EXISTS idx_archivos_ticket_etapa ON archivos_ticket(ticket_id, etapa);

-- ---------- Configuración general ----------
CREATE TABLE IF NOT EXISTS configuracion (
    clave TEXT PRIMARY KEY,
    valor TEXT NOT NULL,
    descripcion TEXT
);
INSERT INTO configuracion (clave, valor, descripcion) VALUES
    ('margen_borde_mm', '0.5', 'Margen de borde general cuando el material no tiene uno propio'),
    ('separacion_mm', '2', 'Separación general entre piezas'),
    ('rotaciones', '90', 'Rotaciones permitidas: libre, 90, 180 o lista como 0,180'),
    ('segundos_acomodo', '30', 'Tiempo de búsqueda del acomodo'),
    ('tamano_merma_mm', '20', 'Piezas sueltas sin marca menores a esto salen como merma'),
    ('cargo_minimo', '0', 'Cobro mínimo por trabajo'),
    ('costo_minuto_laser', '0', 'Costo por minuto de máquina'),
    ('cobrar_tiempo_laser', 'false', 'Sumar minutos estimados × costo por minuto al estimado')
ON CONFLICT (clave) DO NOTHING;

-- ---------- Colores de operación (configurables) ----------
CREATE TABLE IF NOT EXISTS config_colores (
    id SERIAL PRIMARY KEY,
    hex VARCHAR(7) NOT NULL,
    operacion TEXT NOT NULL UNIQUE,
    etiqueta TEXT NOT NULL,
    medida TEXT NOT NULL CHECK (medida IN ('longitud','area','marca_taller','marca_cliente','zona_cortada','ignorar')),
    separa_material BOOLEAN NOT NULL DEFAULT FALSE,
    quitar_al_exportar BOOLEAN NOT NULL DEFAULT FALSE,
    orden INTEGER NOT NULL DEFAULT 0,
    activo BOOLEAN NOT NULL DEFAULT TRUE
);
INSERT INTO config_colores (hex, operacion, etiqueta, medida, separa_material, quitar_al_exportar, orden) VALUES
    ('#ff0000', 'corte',           'Corte',                         'longitud',      TRUE,  FALSE, 1),
    ('#0000ff', 'grabado_relleno', 'Grabado de relleno',            'area',          FALSE, FALSE, 2),
    ('#00ff00', 'marcado',         'Marcado de línea',              'longitud',      FALSE, FALSE, 3),
    ('#000000', 'grabado_foto',    'Grabado de foto',               'area',          FALSE, FALSE, 4),
    ('#ff00ff', 'medio_corte',     'Medio corte',                   'longitud',      FALSE, FALSE, 5),
    ('#808080', 'guia',            'Guía (no se corta)',            'ignorar',       FALSE, TRUE,  6),
    ('#00ffff', 'taller',          'Se queda en el taller',         'marca_taller',  FALSE, TRUE,  7),
    ('#ffffff', 'cliente',         'Anula la marca del taller',     'marca_cliente', FALSE, TRUE,  8),
    ('#ffff00', 'zona_cortada',    'Zona ya cortada de una placa',  'zona_cortada',  FALSE, TRUE,  9)
ON CONFLICT (operacion) DO NOTHING;

-- ---------- Tarifas por material y operación (opción C) ----------
-- precio_unidad: $ por cm (longitud) o por cm² (área). minutos_unidad: tiempo estimado por la misma unidad.
-- material_id NULL = tarifa general para materiales sin tarifa propia.
CREATE TABLE IF NOT EXISTS tarifas_operacion (
    id SERIAL PRIMARY KEY,
    material_id INTEGER REFERENCES materiales(id) ON DELETE CASCADE,
    operacion TEXT NOT NULL,
    precio_unidad NUMERIC(12,6) NOT NULL DEFAULT 0,
    minutos_unidad NUMERIC(12,6) NOT NULL DEFAULT 0,
    actualizado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX IF NOT EXISTS uq_tarifas_material_operacion
    ON tarifas_operacion (COALESCE(material_id, 0), operacion);

CREATE TABLE IF NOT EXISTS calidades_grabado (
    clave TEXT PRIMARY KEY,
    etiqueta TEXT NOT NULL,
    multiplicador NUMERIC(8,3) NOT NULL DEFAULT 1,
    orden INTEGER NOT NULL DEFAULT 0
);
INSERT INTO calidades_grabado (clave, etiqueta, multiplicador, orden) VALUES
    ('rapido', 'Rápido', 1, 1),
    ('normal', 'Normal', 1.5, 2),
    ('fino', 'Fino', 2.5, 3)
ON CONFLICT (clave) DO NOTHING;

-- ---------- Placas y retazos físicos ----------
-- Coordenadas en mm, origen en la esquina superior izquierda marcada como "origen".
-- contorno: polígonos del material útil; zonas_cortadas: huecos ya cortados (amarillo);
-- zonas_grabadas: partes con grabado que no se deben volver a usar.
CREATE TABLE IF NOT EXISTS placas (
    id SERIAL PRIMARY KEY,
    material_id INTEGER NOT NULL REFERENCES materiales(id) ON DELETE CASCADE,
    tipo TEXT NOT NULL DEFAULT 'placa' CHECK (tipo IN ('placa', 'retazo')),
    ancho_mm NUMERIC(12,3) NOT NULL,
    alto_mm NUMERIC(12,3) NOT NULL,
    contorno JSONB NOT NULL DEFAULT '[]'::jsonb,
    zonas_cortadas JSONB NOT NULL DEFAULT '[]'::jsonb,
    zonas_grabadas JSONB NOT NULL DEFAULT '[]'::jsonb,
    area_util_mm2 NUMERIC(14,3) NOT NULL DEFAULT 0,
    estado TEXT NOT NULL DEFAULT 'disponible' CHECK (estado IN ('disponible', 'reservada', 'agotada', 'merma', 'baja')),
    reservada_ticket_id INTEGER REFERENCES tickets(id) ON DELETE SET NULL,
    reservada_acomodo_id INTEGER,
    origen TEXT,                 -- compra | ajuste | corte
    compra_id INTEGER,
    placa_padre_id INTEGER REFERENCES placas(id) ON DELETE SET NULL,
    ticket_origen_id INTEGER REFERENCES tickets(id) ON DELETE SET NULL,
    notas TEXT,
    creado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    actualizado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_placas_material_estado ON placas(material_id, estado);

-- ---------- Reservas de material por ticket ----------
CREATE TABLE IF NOT EXISTS reservas_material (
    id SERIAL PRIMARY KEY,
    ticket_id INTEGER NOT NULL REFERENCES tickets(id) ON DELETE CASCADE,
    material_id INTEGER NOT NULL REFERENCES materiales(id) ON DELETE CASCADE,
    area_mm2 NUMERIC(14,3) NOT NULL DEFAULT 0,
    estado TEXT NOT NULL DEFAULT 'reservada' CHECK (estado IN ('reservada', 'consumida', 'liberada')),
    creado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    actualizado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX IF NOT EXISTS uq_reserva_activa
    ON reservas_material (ticket_id, material_id) WHERE estado = 'reservada';

-- ---------- Acomodos (Nestbolt) y cierre de corte ----------
CREATE TABLE IF NOT EXISTS acomodos (
    id SERIAL PRIMARY KEY,
    ticket_id INTEGER NOT NULL REFERENCES tickets(id) ON DELETE CASCADE,
    material_id INTEGER NOT NULL REFERENCES materiales(id) ON DELETE CASCADE,
    archivo_id INTEGER REFERENCES archivos_ticket(id) ON DELETE SET NULL,
    copias INTEGER NOT NULL DEFAULT 1,
    estado TEXT NOT NULL DEFAULT 'propuesto' CHECK (estado IN ('propuesto', 'confirmado', 'cortado', 'cancelado')),
    carpeta_trabajo TEXT NOT NULL,
    placas_ids INTEGER[] NOT NULL DEFAULT '{}',
    layout JSONB,
    validacion JSONB,
    minutos_estimados NUMERIC(10,2),
    minutos_reales NUMERIC(10,2),
    medidas JSONB,
    creado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    actualizado_en TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_acomodos_ticket ON acomodos(ticket_id);

-- Stock de placas enteras: se mantiene sincronizado con materiales.stock_actual.
CREATE OR REPLACE VIEW vista_stock_materiales AS
SELECT
    m.id AS material_id,
    COUNT(p.id) FILTER (WHERE p.tipo = 'placa' AND p.estado = 'disponible') AS placas_disponibles,
    COUNT(p.id) FILTER (WHERE p.tipo = 'retazo' AND p.estado = 'disponible') AS retazos_disponibles,
    COALESCE(SUM(p.area_util_mm2) FILTER (WHERE p.estado IN ('disponible', 'reservada')), 0) AS area_fisica_mm2,
    COALESCE((SELECT SUM(r.area_mm2) FROM reservas_material r WHERE r.material_id = m.id AND r.estado = 'reservada'), 0) AS area_reservada_mm2
FROM materiales m
LEFT JOIN placas p ON p.material_id = m.id
GROUP BY m.id;
