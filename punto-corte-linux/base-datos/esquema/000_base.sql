--
-- PostgreSQL database dump
--



SET statement_timeout = 0;
SET lock_timeout = 0;
SET idle_in_transaction_session_timeout = 0;
SET client_encoding = 'UTF8';
SET standard_conforming_strings = on;
SELECT pg_catalog.set_config('search_path', '', false);
SET check_function_bodies = false;
SET xmloption = content;
SET client_min_messages = warning;
SET row_security = off;

--
-- Name: estado_pago; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.estado_pago AS ENUM (
    'pendiente_pago',
    'anticipo',
    'pagado'
);


--
-- Name: estado_produccion; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.estado_produccion AS ENUM (
    'pendiente',
    'en_corte',
    'listo',
    'entregado',
    'correccion',
    'por_disenar',
    'por_cortar',
    'cotizacion'
);


--
-- Name: rol_usuario; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.rol_usuario AS ENUM (
    'admin',
    'vendedor',
    'operador',
    'disenador'
);


--
-- Name: tipo_archivo; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.tipo_archivo AS ENUM (
    'diseno',
    'referencia'
);


--
-- Name: fn_registrar_historial_estado_ticket(); Type: FUNCTION; Schema: public; Owner: -
--

CREATE FUNCTION public.fn_registrar_historial_estado_ticket() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        INSERT INTO historial_estados_ticket (ticket_id, estado_anterior, estado_nuevo, cambiado_en)
        VALUES (NEW.id, NULL, NEW.estado_produccion::text, COALESCE(NEW.creado_en, CURRENT_TIMESTAMP));
        RETURN NEW;
    ELSIF TG_OP = 'UPDATE' AND NEW.estado_produccion IS DISTINCT FROM OLD.estado_produccion THEN
        INSERT INTO historial_estados_ticket (ticket_id, estado_anterior, estado_nuevo, cambiado_en)
        VALUES (NEW.id, OLD.estado_produccion::text, NEW.estado_produccion::text, CURRENT_TIMESTAMP);
        RETURN NEW;
    END IF;
    RETURN NEW;
END;
$$;


--
-- Name: fn_validar_entrega_ticket_materiales(); Type: FUNCTION; Schema: public; Owner: -
--

CREATE FUNCTION public.fn_validar_entrega_ticket_materiales() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    v_pendientes INTEGER;
BEGIN
    IF NEW.estado_produccion::text = 'entregado'
       AND OLD.estado_produccion::text IS DISTINCT FROM 'entregado' THEN
        SELECT COUNT(*)
        INTO v_pendientes
        FROM materiales_ticket mt
        WHERE mt.ticket_id = NEW.id
          AND (
              COALESCE(mt.es_estimado, FALSE) = TRUE
              OR mt.lugar IS NULL
              OR btrim(mt.lugar) = ''
          );

        IF v_pendientes > 0 THEN
            RAISE EXCEPTION 'No se puede marcar como entregado: hay % material(es) con costo estimado o sin lugar de compra definido', v_pendientes;
        END IF;
    END IF;
    RETURN NEW;
END;
$$;


SET default_tablespace = '';


--
-- Name: acomodos; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.acomodos (
    id integer NOT NULL,
    ticket_id integer NOT NULL,
    material_id integer NOT NULL,
    archivo_id integer,
    copias integer DEFAULT 1 NOT NULL,
    estado text DEFAULT 'propuesto'::text NOT NULL,
    carpeta_trabajo text NOT NULL,
    placas_ids integer[] DEFAULT '{}'::integer[] NOT NULL,
    layout jsonb,
    validacion jsonb,
    minutos_estimados numeric(10,2),
    minutos_reales numeric(10,2),
    medidas jsonb,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    actualizado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT acomodos_estado_check CHECK ((estado = ANY (ARRAY['propuesto'::text, 'confirmado'::text, 'cortado'::text, 'cancelado'::text])))
);


--
-- Name: acomodos_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.acomodos_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: acomodos_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.acomodos_id_seq OWNED BY public.acomodos.id;


--
-- Name: archivos_ticket; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.archivos_ticket (
    id integer NOT NULL,
    ticket_id integer NOT NULL,
    tipo public.tipo_archivo NOT NULL,
    nombre_original character varying(255) NOT NULL,
    ruta_disco text NOT NULL,
    extension character varying(10) NOT NULL,
    hash_sha256 text NOT NULL,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    etapa text,
    version integer,
    material_id integer,
    operacion text,
    ruta_relativa text,
    mime text,
    tamano_bytes bigint,
    analisis jsonb,
    acomodo_id integer,
    subido_por text
);


--
-- Name: archivos_ticket_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.archivos_ticket_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: archivos_ticket_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.archivos_ticket_id_seq OWNED BY public.archivos_ticket.id;


--
-- Name: calidades_grabado; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.calidades_grabado (
    clave text NOT NULL,
    etiqueta text NOT NULL,
    multiplicador numeric(8,3) DEFAULT 1 NOT NULL,
    orden integer DEFAULT 0 NOT NULL
);


--
-- Name: compras_faltantes; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.compras_faltantes (
    id integer NOT NULL,
    codigo_barras character varying(50),
    nombre character varying(150) NOT NULL,
    cantidad_a_comprar integer,
    lugar_compra character varying(255),
    coordenadas_maps text,
    estado character varying(20) DEFAULT 'pendiente'::character varying NOT NULL,
    costo_unitario numeric(10,2) DEFAULT 0.00,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    actualizado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    motivo_compra text DEFAULT 'falta_stock'::text NOT NULL,
    ticket_id integer,
    unidad_medida text DEFAULT 'cm2'::text NOT NULL,
    cantidad_presentacion numeric(12,4) DEFAULT 1 NOT NULL,
    lugar text,
    link text,
    es_estimado boolean DEFAULT false NOT NULL,
    material_id integer,
    producto_id integer,
    proveedor text,
    telefono text,
    ancho_cm numeric(12,3),
    alto_cm numeric(12,3),
    unidad text,
    es_paquete boolean DEFAULT false NOT NULL,
    precio_unitario numeric(12,4) DEFAULT 0 NOT NULL,
    costo_estimado numeric(12,2) DEFAULT 0 NOT NULL,
    prioridad text,
    aplicada_a_stock boolean DEFAULT false NOT NULL,
    datos_v2 jsonb DEFAULT '{}'::jsonb NOT NULL
);


--
-- Name: compras_faltantes_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.compras_faltantes_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: compras_faltantes_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.compras_faltantes_id_seq OWNED BY public.compras_faltantes.id;


--
-- Name: config_colores; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.config_colores (
    id integer NOT NULL,
    hex character varying(7) NOT NULL,
    operacion text NOT NULL,
    etiqueta text NOT NULL,
    medida text NOT NULL,
    separa_material boolean DEFAULT false NOT NULL,
    quitar_al_exportar boolean DEFAULT false NOT NULL,
    orden integer DEFAULT 0 NOT NULL,
    activo boolean DEFAULT true NOT NULL,
    CONSTRAINT config_colores_medida_check CHECK ((medida = ANY (ARRAY['longitud'::text, 'area'::text, 'marca_taller'::text, 'marca_cliente'::text, 'zona_cortada'::text, 'ignorar'::text])))
);


--
-- Name: config_colores_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.config_colores_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: config_colores_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.config_colores_id_seq OWNED BY public.config_colores.id;


--
-- Name: configuracion; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.configuracion (
    clave text NOT NULL,
    valor text NOT NULL,
    descripcion text
);


--
-- Name: correcciones_ticket; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.correcciones_ticket (
    id integer NOT NULL,
    ticket_id integer NOT NULL,
    nota text NOT NULL,
    costo_extra numeric(10,2) DEFAULT 0.00 NOT NULL,
    creado_en timestamp without time zone DEFAULT now()
);


--
-- Name: correcciones_ticket_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.correcciones_ticket_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: correcciones_ticket_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.correcciones_ticket_id_seq OWNED BY public.correcciones_ticket.id;


--
-- Name: gastos_consumos; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.gastos_consumos (
    id integer NOT NULL,
    concepto character varying(200) NOT NULL,
    cantidad numeric(10,2) DEFAULT 1 NOT NULL,
    unidad character varying(30) DEFAULT 'pza'::character varying NOT NULL,
    costo_total numeric(10,2) DEFAULT 0.00 NOT NULL,
    ticket_id integer,
    producto_id integer,
    lugar_compra character varying(255),
    coordenadas_maps text,
    creado_por integer,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    tipo_gasto text DEFAULT 'negocio'::text NOT NULL,
    categoria text,
    monto numeric(12,2) DEFAULT 0 NOT NULL,
    fecha date,
    estado text,
    lugar text,
    link text,
    datos_v2 jsonb DEFAULT '{}'::jsonb NOT NULL,
    CONSTRAINT gastos_consumos_tipo_gasto_check CHECK ((tipo_gasto = ANY (ARRAY['negocio'::text, 'personal'::text])))
);


--
-- Name: gastos_consumos_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.gastos_consumos_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: gastos_consumos_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.gastos_consumos_id_seq OWNED BY public.gastos_consumos.id;


--
-- Name: gastos_taller; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.gastos_taller (
    id integer NOT NULL,
    concepto character varying(200) NOT NULL,
    cantidad numeric(10,2) DEFAULT 1 NOT NULL,
    unidad character varying(30) DEFAULT 'pza'::character varying NOT NULL,
    costo_total numeric(10,2) DEFAULT 0.00 NOT NULL,
    producto_id integer,
    creado_en timestamp without time zone DEFAULT now(),
    tipo_gasto text DEFAULT 'negocio'::text NOT NULL,
    CONSTRAINT gastos_taller_tipo_gasto_check CHECK ((tipo_gasto = ANY (ARRAY['negocio'::text, 'personal'::text])))
);


--
-- Name: gastos_taller_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.gastos_taller_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: gastos_taller_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.gastos_taller_id_seq OWNED BY public.gastos_taller.id;


--
-- Name: historial_estados_ticket; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.historial_estados_ticket (
    id integer NOT NULL,
    ticket_id integer NOT NULL,
    estado_anterior text,
    estado_nuevo text NOT NULL,
    cambiado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP NOT NULL
);


--
-- Name: historial_estados_ticket_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.historial_estados_ticket_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: historial_estados_ticket_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.historial_estados_ticket_id_seq OWNED BY public.historial_estados_ticket.id;


--
-- Name: logs_asignaciones; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.logs_asignaciones (
    id integer NOT NULL,
    ticket_id integer NOT NULL,
    tipo character varying(50) NOT NULL,
    usuario_anterior character varying(100),
    usuario_nuevo character varying(100),
    asignado_por character varying(100) NOT NULL,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP
);


--
-- Name: logs_asignaciones_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.logs_asignaciones_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: logs_asignaciones_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.logs_asignaciones_id_seq OWNED BY public.logs_asignaciones.id;


--
-- Name: materiales; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.materiales (
    id integer NOT NULL,
    codigo character varying(80),
    nombre character varying(150) NOT NULL,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    proveedor text,
    telefono text,
    unidad text,
    ancho_cm numeric(12,3),
    alto_cm numeric(12,3),
    costo_placa numeric(12,4) DEFAULT 0 NOT NULL,
    factor_multiplicador numeric(12,4) DEFAULT 2 NOT NULL,
    stock_actual integer DEFAULT 0 NOT NULL,
    stock_minimo integer DEFAULT 0 NOT NULL,
    lugar text,
    link text,
    es_pedaceria boolean DEFAULT false NOT NULL,
    activo boolean DEFAULT true NOT NULL,
    margen_borde_mm numeric(8,3),
    separacion_mm numeric(8,3),
    rotaciones text,
    segundos_acomodo integer,
    tamano_merma_mm numeric(8,3),
    datos_v2 jsonb DEFAULT '{}'::jsonb NOT NULL
);


--
-- Name: materiales_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.materiales_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: materiales_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.materiales_id_seq OWNED BY public.materiales.id;


--
-- Name: materiales_ticket; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.materiales_ticket (
    id integer NOT NULL,
    ticket_id integer NOT NULL,
    concepto character varying(200),
    cantidad numeric(10,2) DEFAULT 1 NOT NULL,
    unidad character varying(30) DEFAULT 'pza'::character varying NOT NULL,
    desde_inventario boolean DEFAULT true NOT NULL,
    producto_id integer,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    unidad_medida text DEFAULT 'cm2'::text NOT NULL,
    es_estimado boolean DEFAULT false NOT NULL,
    precio_estimado numeric(12,2) DEFAULT 0 NOT NULL,
    proveedor_id integer,
    nombre_material_libre text,
    lugar text,
    link text
);


--
-- Name: materiales_ticket_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.materiales_ticket_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: materiales_ticket_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.materiales_ticket_id_seq OWNED BY public.materiales_ticket.id;


--
-- Name: movimientos_caja; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.movimientos_caja (
    id integer NOT NULL,
    idempotency_key uuid NOT NULL,
    monto numeric(10,2) NOT NULL,
    concepto character varying(255) NOT NULL,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP
);


--
-- Name: movimientos_caja_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.movimientos_caja_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: movimientos_caja_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.movimientos_caja_id_seq OWNED BY public.movimientos_caja.id;


--
-- Name: notificaciones; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.notificaciones (
    id integer NOT NULL,
    tipo character varying(50) DEFAULT 'info'::character varying NOT NULL,
    titulo character varying(200) NOT NULL,
    mensaje text NOT NULL,
    leida boolean DEFAULT false NOT NULL,
    usuario_id integer,
    ticket_id integer,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP
);


--
-- Name: notificaciones_admin; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.notificaciones_admin (
    id integer NOT NULL,
    mensaje text NOT NULL,
    leida boolean DEFAULT false NOT NULL,
    creado_en timestamp without time zone DEFAULT now()
);


--
-- Name: notificaciones_admin_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.notificaciones_admin_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: notificaciones_admin_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.notificaciones_admin_id_seq OWNED BY public.notificaciones_admin.id;


--
-- Name: notificaciones_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.notificaciones_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: notificaciones_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.notificaciones_id_seq OWNED BY public.notificaciones.id;


--
-- Name: placas; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.placas (
    id integer NOT NULL,
    material_id integer NOT NULL,
    tipo text DEFAULT 'placa'::text NOT NULL,
    ancho_mm numeric(12,3) NOT NULL,
    alto_mm numeric(12,3) NOT NULL,
    contorno jsonb DEFAULT '[]'::jsonb NOT NULL,
    zonas_cortadas jsonb DEFAULT '[]'::jsonb NOT NULL,
    zonas_grabadas jsonb DEFAULT '[]'::jsonb NOT NULL,
    area_util_mm2 numeric(14,3) DEFAULT 0 NOT NULL,
    estado text DEFAULT 'disponible'::text NOT NULL,
    reservada_ticket_id integer,
    reservada_acomodo_id integer,
    origen text,
    compra_id integer,
    placa_padre_id integer,
    ticket_origen_id integer,
    notas text,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    actualizado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT placas_estado_check CHECK ((estado = ANY (ARRAY['disponible'::text, 'reservada'::text, 'agotada'::text, 'merma'::text, 'baja'::text]))),
    CONSTRAINT placas_tipo_check CHECK ((tipo = ANY (ARRAY['placa'::text, 'retazo'::text])))
);


--
-- Name: placas_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.placas_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: placas_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.placas_id_seq OWNED BY public.placas.id;


--
-- Name: productos; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.productos (
    id integer NOT NULL,
    codigo_barras character varying(50) NOT NULL,
    nombre character varying(150) NOT NULL,
    stock_actual integer DEFAULT 0 NOT NULL,
    stock_minimo integer DEFAULT 5 NOT NULL,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    precio numeric(10,2) DEFAULT 0.00 NOT NULL,
    lugar_compra text,
    costo numeric(12,2) DEFAULT 0 NOT NULL,
    lugar text,
    link text,
    activo boolean DEFAULT true NOT NULL,
    datos_v2 jsonb DEFAULT '{}'::jsonb NOT NULL
);


--
-- Name: productos_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.productos_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: productos_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.productos_id_seq OWNED BY public.productos.id;


--
-- Name: proveedores_costos; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.proveedores_costos (
    id integer NOT NULL,
    proveedor character varying(150) DEFAULT ''::character varying NOT NULL,
    articulo character varying(150) DEFAULT ''::character varying NOT NULL,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    telefono text,
    ancho_cm numeric(12,3),
    alto_cm numeric(12,3),
    cantidad numeric(12,3) DEFAULT 1 NOT NULL,
    unidad text,
    es_paquete boolean DEFAULT false NOT NULL,
    precio_unitario numeric(12,4) DEFAULT 0 NOT NULL,
    precio_total numeric(12,4) DEFAULT 0 NOT NULL,
    lugar text,
    link text,
    material_id integer,
    activo boolean DEFAULT true NOT NULL,
    datos_v2 jsonb DEFAULT '{}'::jsonb NOT NULL
);


--
-- Name: proveedores_costos_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.proveedores_costos_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: proveedores_costos_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.proveedores_costos_id_seq OWNED BY public.proveedores_costos.id;


--
-- Name: reservas_material; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.reservas_material (
    id integer NOT NULL,
    ticket_id integer NOT NULL,
    material_id integer NOT NULL,
    area_mm2 numeric(14,3) DEFAULT 0 NOT NULL,
    estado text DEFAULT 'reservada'::text NOT NULL,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    actualizado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT reservas_material_estado_check CHECK ((estado = ANY (ARRAY['reservada'::text, 'consumida'::text, 'liberada'::text])))
);


--
-- Name: reservas_material_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.reservas_material_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: reservas_material_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.reservas_material_id_seq OWNED BY public.reservas_material.id;


--
-- Name: tarifas_operacion; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.tarifas_operacion (
    id integer NOT NULL,
    material_id integer,
    operacion text NOT NULL,
    precio_unidad numeric(12,6) DEFAULT 0 NOT NULL,
    minutos_unidad numeric(12,6) DEFAULT 0 NOT NULL,
    actualizado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP
);


--
-- Name: tarifas_operacion_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.tarifas_operacion_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: tarifas_operacion_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.tarifas_operacion_id_seq OWNED BY public.tarifas_operacion.id;


--
-- Name: tickets; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.tickets (
    id integer NOT NULL,
    folio character varying(20) NOT NULL,
    cliente_nombre character varying(150) NOT NULL,
    cliente_telefono character varying(20),
    descripcion text NOT NULL,
    estado_pago public.estado_pago DEFAULT 'pendiente_pago'::public.estado_pago NOT NULL,
    estado_produccion public.estado_produccion DEFAULT 'pendiente'::public.estado_produccion NOT NULL,
    total numeric(10,2) DEFAULT 0.0 NOT NULL,
    monto_pagado numeric(10,2) DEFAULT 0.0 NOT NULL,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    actualizado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP,
    fecha_tentativa date,
    fecha_evento date,
    anticipo_acordado numeric(10,2) DEFAULT 0.00 NOT NULL,
    responsable_diseno character varying(100),
    responsable_corte character varying(100),
    lugar text,
    link text,
    mano_obra numeric(12,2) DEFAULT 0 NOT NULL,
    notas text,
    carpeta text,
    datos_v2 jsonb DEFAULT '{}'::jsonb NOT NULL
);


--
-- Name: tickets_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.tickets_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: tickets_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.tickets_id_seq OWNED BY public.tickets.id;


--
-- Name: usuarios; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.usuarios (
    id integer NOT NULL,
    nombre character varying(100) NOT NULL,
    email character varying(100) NOT NULL,
    password_hash text NOT NULL,
    rol public.rol_usuario DEFAULT 'vendedor'::public.rol_usuario NOT NULL,
    activo boolean DEFAULT true NOT NULL,
    creado_en timestamp with time zone DEFAULT CURRENT_TIMESTAMP
);


--
-- Name: usuarios_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.usuarios_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: usuarios_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.usuarios_id_seq OWNED BY public.usuarios.id;


--
-- Name: vista_compras_priorizadas; Type: VIEW; Schema: public; Owner: -
--

CREATE VIEW public.vista_compras_priorizadas AS
 SELECT id,
    codigo_barras,
    nombre,
    cantidad_a_comprar,
    lugar_compra,
    coordenadas_maps,
    estado,
    costo_unitario,
    creado_en,
    actualizado_en,
    motivo_compra,
    ticket_id,
    unidad_medida,
    cantidad_presentacion,
    lugar,
    link,
    es_estimado,
        CASE
            WHEN ((ticket_id IS NOT NULL) OR (motivo_compra = 'pedido'::text)) THEN 1
            ELSE 2
        END AS prioridad_orden,
        CASE
            WHEN ((ticket_id IS NOT NULL) OR (motivo_compra = 'pedido'::text)) THEN 'para_pedidos'::text
            ELSE 'falta_stock'::text
        END AS seccion_compra
   FROM public.compras_faltantes cf
  ORDER BY
        CASE
            WHEN ((ticket_id IS NOT NULL) OR (motivo_compra = 'pedido'::text)) THEN 1
            ELSE 2
        END, id DESC;


--
-- Name: vista_stock_materiales; Type: VIEW; Schema: public; Owner: -
--

CREATE VIEW public.vista_stock_materiales AS
 SELECT m.id AS material_id,
    count(p.id) FILTER (WHERE ((p.tipo = 'placa'::text) AND (p.estado = 'disponible'::text))) AS placas_disponibles,
    count(p.id) FILTER (WHERE ((p.tipo = 'retazo'::text) AND (p.estado = 'disponible'::text))) AS retazos_disponibles,
    COALESCE(sum(p.area_util_mm2) FILTER (WHERE (p.estado = ANY (ARRAY['disponible'::text, 'reservada'::text]))), (0)::numeric) AS area_fisica_mm2,
    COALESCE(( SELECT sum(r.area_mm2) AS sum
           FROM public.reservas_material r
          WHERE ((r.material_id = m.id) AND (r.estado = 'reservada'::text))), (0)::numeric) AS area_reservada_mm2
   FROM (public.materiales m
     LEFT JOIN public.placas p ON ((p.material_id = m.id)))
  GROUP BY m.id;


--
-- Name: acomodos id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.acomodos ALTER COLUMN id SET DEFAULT nextval('public.acomodos_id_seq'::regclass);


--
-- Name: archivos_ticket id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.archivos_ticket ALTER COLUMN id SET DEFAULT nextval('public.archivos_ticket_id_seq'::regclass);


--
-- Name: compras_faltantes id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.compras_faltantes ALTER COLUMN id SET DEFAULT nextval('public.compras_faltantes_id_seq'::regclass);


--
-- Name: config_colores id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.config_colores ALTER COLUMN id SET DEFAULT nextval('public.config_colores_id_seq'::regclass);


--
-- Name: correcciones_ticket id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.correcciones_ticket ALTER COLUMN id SET DEFAULT nextval('public.correcciones_ticket_id_seq'::regclass);


--
-- Name: gastos_consumos id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gastos_consumos ALTER COLUMN id SET DEFAULT nextval('public.gastos_consumos_id_seq'::regclass);


--
-- Name: gastos_taller id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gastos_taller ALTER COLUMN id SET DEFAULT nextval('public.gastos_taller_id_seq'::regclass);


--
-- Name: historial_estados_ticket id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.historial_estados_ticket ALTER COLUMN id SET DEFAULT nextval('public.historial_estados_ticket_id_seq'::regclass);


--
-- Name: logs_asignaciones id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.logs_asignaciones ALTER COLUMN id SET DEFAULT nextval('public.logs_asignaciones_id_seq'::regclass);


--
-- Name: materiales id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.materiales ALTER COLUMN id SET DEFAULT nextval('public.materiales_id_seq'::regclass);


--
-- Name: materiales_ticket id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.materiales_ticket ALTER COLUMN id SET DEFAULT nextval('public.materiales_ticket_id_seq'::regclass);


--
-- Name: movimientos_caja id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.movimientos_caja ALTER COLUMN id SET DEFAULT nextval('public.movimientos_caja_id_seq'::regclass);


--
-- Name: notificaciones id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notificaciones ALTER COLUMN id SET DEFAULT nextval('public.notificaciones_id_seq'::regclass);


--
-- Name: notificaciones_admin id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notificaciones_admin ALTER COLUMN id SET DEFAULT nextval('public.notificaciones_admin_id_seq'::regclass);


--
-- Name: placas id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.placas ALTER COLUMN id SET DEFAULT nextval('public.placas_id_seq'::regclass);


--
-- Name: productos id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.productos ALTER COLUMN id SET DEFAULT nextval('public.productos_id_seq'::regclass);


--
-- Name: proveedores_costos id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.proveedores_costos ALTER COLUMN id SET DEFAULT nextval('public.proveedores_costos_id_seq'::regclass);


--
-- Name: reservas_material id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.reservas_material ALTER COLUMN id SET DEFAULT nextval('public.reservas_material_id_seq'::regclass);


--
-- Name: tarifas_operacion id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tarifas_operacion ALTER COLUMN id SET DEFAULT nextval('public.tarifas_operacion_id_seq'::regclass);


--
-- Name: tickets id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tickets ALTER COLUMN id SET DEFAULT nextval('public.tickets_id_seq'::regclass);


--
-- Name: usuarios id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.usuarios ALTER COLUMN id SET DEFAULT nextval('public.usuarios_id_seq'::regclass);


--
-- Name: acomodos acomodos_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.acomodos
    ADD CONSTRAINT acomodos_pkey PRIMARY KEY (id);


--
-- Name: archivos_ticket archivos_ticket_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.archivos_ticket
    ADD CONSTRAINT archivos_ticket_pkey PRIMARY KEY (id);


--
-- Name: calidades_grabado calidades_grabado_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.calidades_grabado
    ADD CONSTRAINT calidades_grabado_pkey PRIMARY KEY (clave);


--
-- Name: compras_faltantes compras_faltantes_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.compras_faltantes
    ADD CONSTRAINT compras_faltantes_pkey PRIMARY KEY (id);


--
-- Name: config_colores config_colores_operacion_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.config_colores
    ADD CONSTRAINT config_colores_operacion_key UNIQUE (operacion);


--
-- Name: config_colores config_colores_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.config_colores
    ADD CONSTRAINT config_colores_pkey PRIMARY KEY (id);


--
-- Name: configuracion configuracion_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.configuracion
    ADD CONSTRAINT configuracion_pkey PRIMARY KEY (clave);


--
-- Name: correcciones_ticket correcciones_ticket_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.correcciones_ticket
    ADD CONSTRAINT correcciones_ticket_pkey PRIMARY KEY (id);


--
-- Name: gastos_consumos gastos_consumos_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gastos_consumos
    ADD CONSTRAINT gastos_consumos_pkey PRIMARY KEY (id);


--
-- Name: gastos_taller gastos_taller_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gastos_taller
    ADD CONSTRAINT gastos_taller_pkey PRIMARY KEY (id);


--
-- Name: historial_estados_ticket historial_estados_ticket_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.historial_estados_ticket
    ADD CONSTRAINT historial_estados_ticket_pkey PRIMARY KEY (id);


--
-- Name: logs_asignaciones logs_asignaciones_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.logs_asignaciones
    ADD CONSTRAINT logs_asignaciones_pkey PRIMARY KEY (id);


--
-- Name: materiales materiales_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.materiales
    ADD CONSTRAINT materiales_pkey PRIMARY KEY (id);


--
-- Name: materiales_ticket materiales_ticket_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.materiales_ticket
    ADD CONSTRAINT materiales_ticket_pkey PRIMARY KEY (id);


--
-- Name: movimientos_caja movimientos_caja_idempotency_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.movimientos_caja
    ADD CONSTRAINT movimientos_caja_idempotency_key_key UNIQUE (idempotency_key);


--
-- Name: movimientos_caja movimientos_caja_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.movimientos_caja
    ADD CONSTRAINT movimientos_caja_pkey PRIMARY KEY (id);


--
-- Name: notificaciones_admin notificaciones_admin_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notificaciones_admin
    ADD CONSTRAINT notificaciones_admin_pkey PRIMARY KEY (id);


--
-- Name: notificaciones notificaciones_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notificaciones
    ADD CONSTRAINT notificaciones_pkey PRIMARY KEY (id);


--
-- Name: placas placas_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.placas
    ADD CONSTRAINT placas_pkey PRIMARY KEY (id);


--
-- Name: productos productos_codigo_barras_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.productos
    ADD CONSTRAINT productos_codigo_barras_key UNIQUE (codigo_barras);


--
-- Name: productos productos_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.productos
    ADD CONSTRAINT productos_pkey PRIMARY KEY (id);


--
-- Name: proveedores_costos proveedores_costos_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.proveedores_costos
    ADD CONSTRAINT proveedores_costos_pkey PRIMARY KEY (id);


--
-- Name: reservas_material reservas_material_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.reservas_material
    ADD CONSTRAINT reservas_material_pkey PRIMARY KEY (id);


--
-- Name: tarifas_operacion tarifas_operacion_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tarifas_operacion
    ADD CONSTRAINT tarifas_operacion_pkey PRIMARY KEY (id);


--
-- Name: tickets tickets_folio_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tickets
    ADD CONSTRAINT tickets_folio_key UNIQUE (folio);


--
-- Name: tickets tickets_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tickets
    ADD CONSTRAINT tickets_pkey PRIMARY KEY (id);


--
-- Name: usuarios usuarios_email_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.usuarios
    ADD CONSTRAINT usuarios_email_key UNIQUE (email);


--
-- Name: usuarios usuarios_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.usuarios
    ADD CONSTRAINT usuarios_pkey PRIMARY KEY (id);


--
-- Name: idx_acomodos_ticket; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_acomodos_ticket ON public.acomodos USING btree (ticket_id);


--
-- Name: idx_archivos_ticket_etapa; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_archivos_ticket_etapa ON public.archivos_ticket USING btree (ticket_id, etapa);


--
-- Name: idx_compras_estado; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_compras_estado ON public.compras_faltantes USING btree (estado);


--
-- Name: idx_compras_faltantes_estado; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_compras_faltantes_estado ON public.compras_faltantes USING btree (estado);


--
-- Name: idx_correcciones_ticket; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_correcciones_ticket ON public.correcciones_ticket USING btree (ticket_id);


--
-- Name: idx_gastos_ticket; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_gastos_ticket ON public.gastos_consumos USING btree (ticket_id);


--
-- Name: idx_historial_estados_ticket_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_historial_estados_ticket_id ON public.historial_estados_ticket USING btree (ticket_id, cambiado_en);


--
-- Name: idx_logs_ticket; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_logs_ticket ON public.logs_asignaciones USING btree (ticket_id);


--
-- Name: idx_logs_tipo; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_logs_tipo ON public.logs_asignaciones USING btree (tipo);


--
-- Name: idx_materiales_ticket; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_materiales_ticket ON public.materiales_ticket USING btree (ticket_id);


--
-- Name: idx_notificaciones_leida; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notificaciones_leida ON public.notificaciones USING btree (leida);


--
-- Name: idx_placas_material_estado; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_placas_material_estado ON public.placas USING btree (material_id, estado);


--
-- Name: uq_reserva_activa; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_reserva_activa ON public.reservas_material USING btree (ticket_id, material_id) WHERE (estado = 'reservada'::text);


--
-- Name: uq_tarifas_material_operacion; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_tarifas_material_operacion ON public.tarifas_operacion USING btree (COALESCE(material_id, 0), operacion);


--
-- Name: tickets trg_tickets_historial_estado; Type: TRIGGER; Schema: public; Owner: -
--

CREATE TRIGGER trg_tickets_historial_estado AFTER INSERT OR UPDATE OF estado_produccion ON public.tickets FOR EACH ROW EXECUTE FUNCTION public.fn_registrar_historial_estado_ticket();


--
-- Name: tickets trg_validar_entrega_ticket_materiales; Type: TRIGGER; Schema: public; Owner: -
--

CREATE TRIGGER trg_validar_entrega_ticket_materiales BEFORE UPDATE OF estado_produccion ON public.tickets FOR EACH ROW EXECUTE FUNCTION public.fn_validar_entrega_ticket_materiales();


--
-- Name: acomodos acomodos_archivo_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.acomodos
    ADD CONSTRAINT acomodos_archivo_id_fkey FOREIGN KEY (archivo_id) REFERENCES public.archivos_ticket(id) ON DELETE SET NULL;


--
-- Name: acomodos acomodos_material_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.acomodos
    ADD CONSTRAINT acomodos_material_id_fkey FOREIGN KEY (material_id) REFERENCES public.materiales(id) ON DELETE CASCADE;


--
-- Name: acomodos acomodos_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.acomodos
    ADD CONSTRAINT acomodos_ticket_id_fkey FOREIGN KEY (ticket_id) REFERENCES public.tickets(id) ON DELETE CASCADE;


--
-- Name: archivos_ticket archivos_ticket_material_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.archivos_ticket
    ADD CONSTRAINT archivos_ticket_material_id_fkey FOREIGN KEY (material_id) REFERENCES public.materiales(id) ON DELETE SET NULL;


--
-- Name: archivos_ticket archivos_ticket_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.archivos_ticket
    ADD CONSTRAINT archivos_ticket_ticket_id_fkey FOREIGN KEY (ticket_id) REFERENCES public.tickets(id) ON DELETE CASCADE;


--
-- Name: compras_faltantes compras_faltantes_material_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.compras_faltantes
    ADD CONSTRAINT compras_faltantes_material_id_fkey FOREIGN KEY (material_id) REFERENCES public.materiales(id) ON DELETE SET NULL;


--
-- Name: compras_faltantes compras_faltantes_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.compras_faltantes
    ADD CONSTRAINT compras_faltantes_ticket_id_fkey FOREIGN KEY (ticket_id) REFERENCES public.tickets(id) ON DELETE SET NULL;


--
-- Name: correcciones_ticket correcciones_ticket_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.correcciones_ticket
    ADD CONSTRAINT correcciones_ticket_ticket_id_fkey FOREIGN KEY (ticket_id) REFERENCES public.tickets(id) ON DELETE CASCADE;


--
-- Name: gastos_consumos gastos_consumos_creado_por_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gastos_consumos
    ADD CONSTRAINT gastos_consumos_creado_por_fkey FOREIGN KEY (creado_por) REFERENCES public.usuarios(id);


--
-- Name: gastos_consumos gastos_consumos_producto_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gastos_consumos
    ADD CONSTRAINT gastos_consumos_producto_id_fkey FOREIGN KEY (producto_id) REFERENCES public.productos(id);


--
-- Name: gastos_consumos gastos_consumos_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gastos_consumos
    ADD CONSTRAINT gastos_consumos_ticket_id_fkey FOREIGN KEY (ticket_id) REFERENCES public.tickets(id) ON DELETE SET NULL;


--
-- Name: gastos_taller gastos_taller_producto_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gastos_taller
    ADD CONSTRAINT gastos_taller_producto_id_fkey FOREIGN KEY (producto_id) REFERENCES public.productos(id);


--
-- Name: historial_estados_ticket historial_estados_ticket_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.historial_estados_ticket
    ADD CONSTRAINT historial_estados_ticket_ticket_id_fkey FOREIGN KEY (ticket_id) REFERENCES public.tickets(id) ON DELETE CASCADE;


--
-- Name: logs_asignaciones logs_asignaciones_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.logs_asignaciones
    ADD CONSTRAINT logs_asignaciones_ticket_id_fkey FOREIGN KEY (ticket_id) REFERENCES public.tickets(id) ON DELETE CASCADE;


--
-- Name: materiales_ticket materiales_ticket_producto_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.materiales_ticket
    ADD CONSTRAINT materiales_ticket_producto_id_fkey FOREIGN KEY (producto_id) REFERENCES public.productos(id);


--
-- Name: materiales_ticket materiales_ticket_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.materiales_ticket
    ADD CONSTRAINT materiales_ticket_ticket_id_fkey FOREIGN KEY (ticket_id) REFERENCES public.tickets(id) ON DELETE CASCADE;


--
-- Name: notificaciones notificaciones_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notificaciones
    ADD CONSTRAINT notificaciones_ticket_id_fkey FOREIGN KEY (ticket_id) REFERENCES public.tickets(id) ON DELETE SET NULL;


--
-- Name: notificaciones notificaciones_usuario_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notificaciones
    ADD CONSTRAINT notificaciones_usuario_id_fkey FOREIGN KEY (usuario_id) REFERENCES public.usuarios(id);


--
-- Name: placas placas_material_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.placas
    ADD CONSTRAINT placas_material_id_fkey FOREIGN KEY (material_id) REFERENCES public.materiales(id) ON DELETE CASCADE;


--
-- Name: placas placas_placa_padre_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.placas
    ADD CONSTRAINT placas_placa_padre_id_fkey FOREIGN KEY (placa_padre_id) REFERENCES public.placas(id) ON DELETE SET NULL;


--
-- Name: placas placas_reservada_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.placas
    ADD CONSTRAINT placas_reservada_ticket_id_fkey FOREIGN KEY (reservada_ticket_id) REFERENCES public.tickets(id) ON DELETE SET NULL;


--
-- Name: placas placas_ticket_origen_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.placas
    ADD CONSTRAINT placas_ticket_origen_id_fkey FOREIGN KEY (ticket_origen_id) REFERENCES public.tickets(id) ON DELETE SET NULL;


--
-- Name: proveedores_costos proveedores_costos_material_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.proveedores_costos
    ADD CONSTRAINT proveedores_costos_material_id_fkey FOREIGN KEY (material_id) REFERENCES public.materiales(id) ON DELETE SET NULL;


--
-- Name: reservas_material reservas_material_material_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.reservas_material
    ADD CONSTRAINT reservas_material_material_id_fkey FOREIGN KEY (material_id) REFERENCES public.materiales(id) ON DELETE CASCADE;


--
-- Name: reservas_material reservas_material_ticket_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.reservas_material
    ADD CONSTRAINT reservas_material_ticket_id_fkey FOREIGN KEY (ticket_id) REFERENCES public.tickets(id) ON DELETE CASCADE;


--
-- Name: tarifas_operacion tarifas_operacion_material_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tarifas_operacion
    ADD CONSTRAINT tarifas_operacion_material_id_fkey FOREIGN KEY (material_id) REFERENCES public.materiales(id) ON DELETE CASCADE;


--
-- PostgreSQL database dump complete
--


