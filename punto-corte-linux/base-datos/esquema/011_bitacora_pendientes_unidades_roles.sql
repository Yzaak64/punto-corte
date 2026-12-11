-- 011: bitácora de cambios, datos pendientes (precio estimado), unidades por material,
SET client_min_messages = warning;
--      roles múltiples, conflictos de sincronización y operaciones ya aplicadas.
-- Se puede aplicar varias veces: solo agrega lo que falte.

-- ------------------------------------------------------------------ roles múltiples
ALTER TABLE usuarios ADD COLUMN IF NOT EXISTS roles text[] NOT NULL DEFAULT '{}';
UPDATE usuarios SET roles = ARRAY[rol::text] WHERE roles = '{}';
ALTER TABLE usuarios ADD COLUMN IF NOT EXISTS actualizado_en timestamptz DEFAULT now();

-- ------------------------------------------------------------------ unidades y datos pendientes
CREATE OR REPLACE FUNCTION es_unidad_area(u text) RETURNS boolean
LANGUAGE sql IMMUTABLE AS $$
    SELECT lower(COALESCE(NULLIF(trim(u), ''), 'cm2')) IN ('cm2', 'cm²', 'placa')
$$;

ALTER TABLE materiales ADD COLUMN IF NOT EXISTS precio_es_estimado boolean NOT NULL DEFAULT false;
-- Tamaño de la presentación en su unidad (1 L, 5000 cm de cinta, 100 piezas...). En cm² se usa ancho × alto.
ALTER TABLE materiales ADD COLUMN IF NOT EXISTS contenido numeric(14,3);
-- Existencia para materiales que no son placas (litros, cm, piezas...).
ALTER TABLE materiales ADD COLUMN IF NOT EXISTS existencia numeric(14,3) NOT NULL DEFAULT 0;
UPDATE materiales SET unidad = 'cm2' WHERE unidad IS NULL OR trim(unidad) = '' OR lower(unidad) IN ('placa', 'cm²');

ALTER TABLE productos ADD COLUMN IF NOT EXISTS unidad text NOT NULL DEFAULT 'pieza';
ALTER TABLE productos ADD COLUMN IF NOT EXISTS precio_es_estimado boolean NOT NULL DEFAULT false;

ALTER TABLE compras_faltantes ADD COLUMN IF NOT EXISTS precio_es_estimado boolean NOT NULL DEFAULT false;
ALTER TABLE compras_faltantes ADD COLUMN IF NOT EXISTS contenido numeric(14,3);
ALTER TABLE proveedores_costos ADD COLUMN IF NOT EXISTS contenido numeric(14,3);
ALTER TABLE proveedores_costos ADD COLUMN IF NOT EXISTS producto_id integer;

-- Stock: placas para materiales en cm²; existencia para el resto (en su propia unidad).
CREATE OR REPLACE VIEW vista_stock_materiales AS
SELECT
    m.id AS material_id,
    COUNT(p.id) FILTER (WHERE p.tipo = 'placa' AND p.estado = 'disponible') AS placas_disponibles,
    COUNT(p.id) FILTER (WHERE p.tipo = 'retazo' AND p.estado = 'disponible') AS retazos_disponibles,
    CASE WHEN es_unidad_area(m.unidad)
         THEN COALESCE(SUM(p.area_util_mm2) FILTER (WHERE p.estado IN ('disponible', 'reservada')), 0)
         ELSE m.existencia END AS area_fisica_mm2,
    COALESCE((SELECT SUM(r.area_mm2) FROM reservas_material r WHERE r.material_id = m.id AND r.estado = 'reservada'), 0) AS area_reservada_mm2
FROM materiales m
LEFT JOIN placas p ON p.material_id = m.id
GROUP BY m.id;

-- ------------------------------------------------------------------ bitácora
CREATE TABLE IF NOT EXISTS bitacora (
    id          bigserial PRIMARY KEY,
    hora        timestamptz NOT NULL DEFAULT now(),   -- cuándo llegó al servidor
    hora_real   timestamptz NOT NULL DEFAULT now(),   -- cuándo se hizo (sin conexión: hora del dispositivo)
    usuario_id  integer,
    usuario     text,
    origen      text NOT NULL DEFAULT 'en_linea',     -- en_linea | sin_conexion | sistema
    tabla       text NOT NULL,
    registro_id text,
    accion      text NOT NULL,                        -- alta | cambio | baja
    cambios     jsonb NOT NULL DEFAULT '{}'::jsonb
);
CREATE INDEX IF NOT EXISTS bitacora_hora_idx ON bitacora (hora_real DESC);
CREATE INDEX IF NOT EXISTS bitacora_tabla_idx ON bitacora (tabla, registro_id);
CREATE INDEX IF NOT EXISTS bitacora_usuario_idx ON bitacora (usuario_id);

CREATE OR REPLACE FUNCTION fn_bitacora() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    viejo jsonb := CASE WHEN TG_OP <> 'INSERT' THEN to_jsonb(OLD) END;
    nuevo jsonb := CASE WHEN TG_OP <> 'DELETE' THEN to_jsonb(NEW) END;
    dif   jsonb := '{}'::jsonb;
    k     text;
    dv    jsonb;
    dn    jsonb;
    uid   integer := NULLIF(current_setting('app.usuario_id', true), '')::integer;
    org   text;
BEGIN
    org := COALESCE(NULLIF(current_setting('app.origen', true), ''), CASE WHEN uid IS NULL THEN 'sistema' ELSE 'en_linea' END);
    -- Nunca se guarda la contraseña.
    viejo := viejo - 'password_hash';
    nuevo := nuevo - 'password_hash';
    IF TG_OP = 'UPDATE' THEN
        FOR k IN SELECT jsonb_object_keys(nuevo) LOOP
            CONTINUE WHEN k IN ('actualizado_en', 'creado_en');
            IF k = 'datos_v2' THEN
                dv := COALESCE(viejo -> 'datos_v2', '{}'::jsonb);
                dn := COALESCE(nuevo -> 'datos_v2', '{}'::jsonb);
                IF jsonb_typeof(dv) = 'object' AND jsonb_typeof(dn) = 'object' THEN
                    FOR k IN SELECT DISTINCT x FROM (SELECT jsonb_object_keys(dv) x UNION SELECT jsonb_object_keys(dn)) s LOOP
                        IF (dv -> k) IS DISTINCT FROM (dn -> k) THEN
                            dif := dif || jsonb_build_object(k, jsonb_build_object('antes', dv -> k, 'despues', dn -> k));
                        END IF;
                    END LOOP;
                END IF;
            ELSIF (viejo -> k) IS DISTINCT FROM (nuevo -> k) THEN
                dif := dif || jsonb_build_object(k, jsonb_build_object('antes', viejo -> k, 'despues', nuevo -> k));
            END IF;
        END LOOP;
        IF dif = '{}'::jsonb THEN
            RETURN NEW;
        END IF;
    ELSIF TG_OP = 'INSERT' THEN
        dif := nuevo;
    ELSE
        dif := viejo;
    END IF;

    INSERT INTO bitacora (hora_real, usuario_id, usuario, origen, tabla, registro_id, accion, cambios)
    VALUES (
        COALESCE(NULLIF(current_setting('app.hora_real', true), '')::timestamptz, now()),
        uid,
        NULLIF(current_setting('app.usuario', true), ''),
        org,
        TG_TABLE_NAME,
        COALESCE(COALESCE(nuevo, viejo) ->> 'id', COALESCE(nuevo, viejo) ->> 'clave'),
        CASE TG_OP WHEN 'INSERT' THEN 'alta' WHEN 'UPDATE' THEN 'cambio' ELSE 'baja' END,
        dif
    );
    RETURN COALESCE(NEW, OLD);
END;
$$;

DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'tickets', 'materiales', 'productos', 'proveedores_costos', 'compras_faltantes', 'gastos_consumos',
        'gastos_taller', 'movimientos_caja', 'placas', 'usuarios', 'configuracion', 'config_colores',
        'tarifas_operacion', 'calidades_grabado', 'archivos_ticket', 'acomodos', 'correcciones_ticket'
    ] LOOP
        IF to_regclass('public.' || t) IS NOT NULL THEN
            EXECUTE format('DROP TRIGGER IF EXISTS trg_bitacora ON %I', t);
            EXECUTE format('CREATE TRIGGER trg_bitacora AFTER INSERT OR UPDATE OR DELETE ON %I FOR EACH ROW EXECUTE FUNCTION fn_bitacora()', t);
        END IF;
    END LOOP;
END $$;

-- ------------------------------------------------------------------ sincronización
-- Cambios del mismo campo hechos en el servidor y en un dispositivo sin conexión.
CREATE TABLE IF NOT EXISTS conflictos (
    id                serial PRIMARY KEY,
    creado_en         timestamptz NOT NULL DEFAULT now(),
    tabla             text NOT NULL,
    registro_id       integer NOT NULL,
    campo             text NOT NULL,
    valor_servidor    jsonb,
    valor_dispositivo jsonb,
    usuario_id        integer,
    usuario           text,
    hora_real         timestamptz,
    estado            text NOT NULL DEFAULT 'pendiente',  -- pendiente | servidor | dispositivo
    resuelto_por      text,
    resuelto_en       timestamptz
);

-- Operaciones de la cola sin conexión ya aplicadas (para no duplicar si se reenvían).
CREATE TABLE IF NOT EXISTS operaciones_sync (
    op_id      text PRIMARY KEY,
    creado_en  timestamptz NOT NULL DEFAULT now(),
    estado     integer NOT NULL,
    respuesta  text
);

-- Una sola vez: materiales que no son placas y traían stock de antes pasan a "existencia".
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM configuracion WHERE clave = 'migracion_011_existencia') THEN
        UPDATE materiales SET existencia = COALESCE(stock_actual, 0)
        WHERE NOT es_unidad_area(unidad) AND existencia = 0 AND COALESCE(stock_actual, 0) > 0;
        INSERT INTO configuracion (clave, valor) VALUES ('migracion_011_existencia', 'si');
    END IF;
END $$;
