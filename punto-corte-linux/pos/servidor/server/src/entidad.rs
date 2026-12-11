//! Traducción entre los objetos de la v2 (nombres del frontend) y las columnas de la base.
//!
//! Cada entidad declara qué campo de la v2 va a qué columna y de qué tipo es. Todo lo que la v2
//! mande y no tenga columna se guarda en `datos_v2` (JSONB) y se devuelve igual, así no se pierde
//! nada aunque el frontend agregue campos nuevos.

use crate::comun::{como_bool, como_f64, como_i64, como_texto, contexto_actual, notificar, ApiError, Resultado};
use serde_json::{Map, Value};
use sqlx::{Postgres, Row};

#[derive(Clone, Copy, PartialEq)]
pub enum Tipo {
    Texto,
    Numero,
    Entero,
    Bool,
    Fecha,
    /// Tipo enum de Postgres (el nombre del tipo va en `Campo::tipo_sql`).
    Enum,
}

pub struct Campo {
    /// Nombres que acepta de la v2 (el primero es el que se devuelve).
    pub v2: &'static [&'static str],
    pub columna: &'static str,
    pub tipo: Tipo,
    pub tipo_sql: &'static str,
}

pub const fn campo(v2: &'static [&'static str], columna: &'static str, tipo: Tipo) -> Campo {
    let tipo_sql = match tipo {
        Tipo::Texto => "text",
        Tipo::Numero => "numeric",
        Tipo::Entero => "integer",
        Tipo::Bool => "boolean",
        Tipo::Fecha => "date",
        Tipo::Enum => "text",
    };
    Campo { v2, columna, tipo, tipo_sql }
}

pub const fn campo_enum(v2: &'static [&'static str], columna: &'static str, tipo_sql: &'static str) -> Campo {
    Campo { v2, columna, tipo: Tipo::Enum, tipo_sql }
}

pub struct Entidad {
    pub tabla: &'static str,
    pub campos: &'static [Campo],
    /// Condición extra para listar (por ejemplo, solo activos).
    pub filtro_listado: &'static str,
    pub orden: &'static str,
}

/// Campos de la v2 que nunca se guardan en `datos_v2` (se calculan o vienen de otra tabla).
const CAMPOS_EXCLUIDOS: &[&str] = &["id", "creado_en", "actualizado_en", "archivos", "_local", "uid", "_base", "_op"];

/// Campos calculados por el servidor: nunca se comparan al sincronizar.
const CAMPOS_CALCULADOS: &[&str] = &[
    "saldo", "costo_extra", "precios_pendientes", "reservas", "acomodos", "archivos", "folio", "carpeta",
    "hubo_pedaceria", "detalle_pedaceria", "stock", "existencia", "disponible", "reservado", "es_area", "ticket_folio",
    "area_cm2", "costo_cm2", "placas_disponibles", "retazos_disponibles", "area_fisica_cm2", "area_reservada_cm2", "area_disponible_cm2",
];

/// Campos que son sumas de dinero: si el servidor y el dispositivo los cambiaron, se suman las dos diferencias.
const CAMPOS_ACUMULABLES: &[&str] = &["monto_pagado", "anticipo"];

fn normalizar_valor(v: &Value, tipo: Tipo) -> Value {
    match tipo {
        Tipo::Texto | Tipo::Enum => como_texto(Some(v))
            .filter(|s| !s.is_empty() || tipo == Tipo::Texto)
            .map(Value::String)
            .unwrap_or(Value::Null),
        Tipo::Numero => como_f64(Some(v))
            .filter(|f| f.is_finite())
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        Tipo::Entero => como_i64(Some(v)).map(|i| Value::Number(i.into())).unwrap_or(Value::Null),
        Tipo::Bool => como_bool(Some(v)).map(Value::Bool).unwrap_or(Value::Null),
        Tipo::Fecha => como_texto(Some(v))
            .map(|s| s.chars().take(10).collect::<String>())
            .filter(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok())
            .map(Value::String)
            .unwrap_or(Value::Null),
    }
}

impl Entidad {
    /// Separa el objeto de la v2 en columnas (por nombre de columna) y extras (para datos_v2).
    pub fn separar(&self, cuerpo: &Value) -> (Map<String, Value>, Map<String, Value>) {
        let entrada = cuerpo.as_object().cloned().unwrap_or_default();
        let mut columnas = Map::new();
        let mut extras = Map::new();
        let mut usados: Vec<&str> = Vec::new();
        for c in self.campos {
            if let Some((clave, v)) = c.v2.iter().find_map(|k| entrada.get(*k).map(|v| (*k, v))) {
                columnas.insert(c.columna.to_string(), normalizar_valor(v, c.tipo));
                usados.push(clave);
            }
            for k in c.v2 {
                usados.push(k);
            }
        }
        for (k, v) in entrada {
            if !usados.contains(&k.as_str()) && !CAMPOS_EXCLUIDOS.contains(&k.as_str()) && !k.starts_with('_') {
                extras.insert(k, v);
            }
        }
        (columnas, extras)
    }

    fn definicion_record(&self, columnas: &Map<String, Value>) -> String {
        self.campos
            .iter()
            .filter(|c| columnas.contains_key(c.columna))
            .map(|c| format!("{} {}", c.columna, if c.tipo == Tipo::Enum { "text" } else { c.tipo_sql }))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn expresion(&self, c: &Campo) -> String {
        if c.tipo == Tipo::Enum {
            format!("x.{}::{}", c.columna, c.tipo_sql)
        } else {
            format!("x.{}", c.columna)
        }
    }

    pub async fn insertar<'e, E>(&self, ejecutor: E, cuerpo: &Value, fijos: &[(&str, Value)]) -> Resultado<i32>
    where
        E: sqlx::Executor<'e, Database = Postgres>,
    {
        let (mut columnas, extras) = self.separar(cuerpo);
        for (col, v) in fijos {
            columnas.insert(col.to_string(), v.clone());
        }
        let campos: Vec<&Campo> = self.campos.iter().filter(|c| columnas.contains_key(c.columna)).collect();
        let mut nombres: Vec<String> = campos.iter().map(|c| c.columna.to_string()).collect();
        let mut valores: Vec<String> = campos.iter().map(|c| self.expresion(c)).collect();
        nombres.push("datos_v2".into());
        valores.push("$2::jsonb".into());
        let sql = if campos.is_empty() {
            format!("INSERT INTO {} (datos_v2) VALUES ($2::jsonb) RETURNING id", self.tabla)
        } else {
            format!(
                "INSERT INTO {} ({}) SELECT {} FROM jsonb_to_record($1::jsonb) AS x({}) RETURNING id",
                self.tabla,
                nombres.join(", "),
                valores.join(", "),
                self.definicion_record(&columnas)
            )
        };
        let id: i32 = sqlx::query_scalar(&sql)
            .bind(Value::Object(columnas))
            .bind(Value::Object(extras))
            .fetch_one(ejecutor)
            .await?;
        Ok(id)
    }

    /// Actualiza solo los campos que vienen en el cuerpo. Los extras se mezclan con los guardados.
    pub async fn actualizar<'e, E>(&self, ejecutor: E, id: i32, cuerpo: &Value, fijos: &[(&str, Value)]) -> Resultado<()>
    where
        E: sqlx::Executor<'e, Database = Postgres>,
    {
        let (mut columnas, extras) = self.separar(cuerpo);
        for (col, v) in fijos {
            columnas.insert(col.to_string(), v.clone());
        }
        let mut sets: Vec<String> = self
            .campos
            .iter()
            .filter(|c| columnas.contains_key(c.columna))
            .map(|c| format!("{} = {}", c.columna, self.expresion(c)))
            .collect();
        sets.push("datos_v2 = COALESCE(t.datos_v2, '{}'::jsonb) || $2::jsonb".into());
        let definicion = self.definicion_record(&columnas);
        let sql = if definicion.is_empty() {
            format!("UPDATE {} AS t SET {} WHERE t.id = $3 AND $1::jsonb IS NOT NULL", self.tabla, sets.join(", "))
        } else {
            format!(
                "UPDATE {} AS t SET {} FROM jsonb_to_record($1::jsonb) AS x({}) WHERE t.id = $3",
                self.tabla,
                sets.join(", "),
                definicion
            )
        };
        let r = sqlx::query(&sql)
            .bind(Value::Object(columnas))
            .bind(Value::Object(extras))
            .bind(id)
            .execute(ejecutor)
            .await?;
        if r.rows_affected() == 0 {
            return Err(ApiError::no_encontrado(format!("{} #{id} no existe", self.tabla)));
        }
        Ok(())
    }

    /// Convierte una fila (como JSON) al formato de la v2: extras + campos con su nombre v2.
    pub fn a_v2(&self, fila: &Value) -> Value {
        let f = fila.as_object().cloned().unwrap_or_default();
        let mut salida = f.get("datos_v2").and_then(|d| d.as_object()).cloned().unwrap_or_default();
        for c in self.campos {
            if let Some(v) = f.get(c.columna) {
                salida.insert(c.v2[0].to_string(), v.clone());
            }
        }
        for extra in ["id", "creado_en", "actualizado_en"] {
            if let Some(v) = f.get(extra) {
                salida.insert(extra.to_string(), v.clone());
            }
        }
        Value::Object(salida)
    }

    pub async fn obtener<'e, E>(&self, ejecutor: E, id: i32) -> Resultado<Value>
    where
        E: sqlx::Executor<'e, Database = Postgres>,
    {
        let fila: Value = sqlx::query(&format!("SELECT to_jsonb(t) AS fila FROM {} t WHERE t.id = $1", self.tabla))
            .bind(id)
            .fetch_optional(ejecutor)
            .await?
            .ok_or_else(|| ApiError::no_encontrado(format!("{} #{id} no existe", self.tabla)))?
            .get("fila");
        Ok(self.a_v2(&fila))
    }

    pub async fn listar<'e, E>(&self, ejecutor: E) -> Resultado<Vec<Value>>
    where
        E: sqlx::Executor<'e, Database = Postgres>,
    {
        let filtro = if self.filtro_listado.is_empty() { "TRUE" } else { self.filtro_listado };
        let filas = sqlx::query(&format!(
            "SELECT to_jsonb(t) AS fila FROM {} t WHERE {} ORDER BY {}",
            self.tabla, filtro, self.orden
        ))
        .fetch_all(ejecutor)
        .await?;
        Ok(filas.iter().map(|r| self.a_v2(&r.get::<Value, _>("fila"))).collect())
    }

    /// Sincronización: si el cuerpo trae `_base` (los valores que tenía el dispositivo antes de editar
    /// sin conexión), se compara campo por campo con lo que hay ahora en el servidor:
    /// - campo que el servidor no tocó → se aplica el del dispositivo;
    /// - dinero (pagos) que cambiaron los dos → se suman las dos diferencias;
    /// - mismo campo cambiado en los dos → se queda el del servidor y se registra un conflicto por revisar.
    pub async fn preparar_sync(&self, pool: &sqlx::PgPool, id: i32, cuerpo: &Value) -> Resultado<Value> {
        let mut c = cuerpo.clone();
        let Some(base) = c.get("_base").and_then(|b| b.as_object()).cloned() else {
            return Ok(c);
        };
        let actual = self.obtener(pool, id).await?;
        let ctx = contexto_actual();
        let mut conflictos = Vec::new();
        if let Some(obj) = c.as_object_mut() {
            obj.remove("_base");
            let claves: Vec<String> = obj.keys().filter(|k| !k.starts_with('_') && !CAMPOS_CALCULADOS.contains(&k.as_str())).cloned().collect();
            for k in claves {
                let Some(v_base) = base.get(&k) else { continue };
                let v_disp = obj.get(&k).cloned().unwrap_or(Value::Null);
                let v_srv = actual.get(&k).cloned().unwrap_or(Value::Null);
                if iguales(&v_srv, v_base) || iguales(&v_srv, &v_disp) {
                    continue;
                }
                if CAMPOS_ACUMULABLES.contains(&k.as_str()) {
                    let suma = como_f64(Some(&v_srv)).unwrap_or(0.0) + como_f64(Some(&v_disp)).unwrap_or(0.0) - como_f64(Some(v_base)).unwrap_or(0.0);
                    obj.insert(k, serde_json::json!((suma * 100.0).round() / 100.0));
                    continue;
                }
                obj.remove(&k);
                conflictos.push((k, v_srv, v_disp));
            }
        }
        for (campo, v_srv, v_disp) in &conflictos {
            sqlx::query(
                "INSERT INTO conflictos (tabla, registro_id, campo, valor_servidor, valor_dispositivo, usuario_id, usuario, hora_real)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, NULLIF($8, '')::timestamptz)",
            )
            .bind(self.tabla)
            .bind(id)
            .bind(campo)
            .bind(v_srv)
            .bind(v_disp)
            .bind(ctx.usuario_id)
            .bind(&ctx.usuario)
            .bind(&ctx.hora_real)
            .execute(pool)
            .await?;
        }
        if !conflictos.is_empty() {
            let campos: Vec<&str> = conflictos.iter().map(|(k, _, _)| k.as_str()).collect();
            notificar(
                pool,
                "conflicto",
                "Conflicto por revisar",
                &format!("{} #{id}: {} cambió sin conexión {} y alguien más ya lo había cambiado. Revísalo en Bitácora → Conflictos.", self.tabla, ctx.usuario, campos.join(", ")),
                None,
            )
            .await;
        }
        Ok(c)
    }
}

/// Compara dos valores como los vería una persona: "10" = 10 = 10.0, null = "".
fn iguales(a: &Value, b: &Value) -> bool {
    let vacio = |v: &Value| v.is_null() || v.as_str().map(|s| s.trim().is_empty()).unwrap_or(false);
    if vacio(a) && vacio(b) {
        return true;
    }
    if let (Some(x), Some(y)) = (como_f64(Some(a)), como_f64(Some(b))) {
        if !matches!(a, Value::Bool(_)) && !matches!(b, Value::Bool(_)) {
            return (x - y).abs() < 0.005;
        }
    }
    match (a, b) {
        (Value::String(x), Value::String(y)) => x.trim() == y.trim(),
        _ => a == b,
    }
}
