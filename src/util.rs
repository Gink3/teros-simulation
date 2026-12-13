use serde_json::{Map, Value};

pub fn i(value: &Value) -> i64 {
    value
        .as_i64()
        .or_else(|| value.as_f64().filter(|v| v.is_finite()).map(|v| v as i64))
        .unwrap_or(0)
}
pub fn s(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}
pub fn b(value: &Value) -> bool {
    value.as_bool().unwrap_or(false)
}
pub fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or(&[])
}
pub fn object(value: &Value) -> Option<&Map<String, Value>> {
    value.as_object()
}
pub fn whole(value: &Value, low: i64, high: i64) -> bool {
    value
        .as_f64()
        .map(|n| n.is_finite() && n.fract() == 0.0 && n >= low as f64 && n <= high as f64)
        .unwrap_or(false)
}
pub fn ensure_object(value: &mut Value) -> &mut Map<String, Value> {
    if !value.is_object() {
        *value = Value::Object(Map::new());
    }
    value.as_object_mut().expect("object initialized")
}
pub fn find<'a>(rows: &'a Value, id: &str) -> Option<&'a Value> {
    array(rows).iter().find(|row| s(&row["id"]) == id)
}
pub fn find_mut<'a>(rows: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    rows.as_array_mut()?
        .iter_mut()
        .find(|row| s(&row["id"]) == id)
}
pub fn keys(value: &Value) -> Vec<String> {
    value
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default()
}
pub fn canonical(value: &Value) -> Value {
    match value {
        Value::Number(n) if n.as_i64().is_none() => n
            .as_f64()
            .filter(|v| v.is_finite() && v.fract() == 0.0 && v.abs() <= 9_007_199_254_740_991.0)
            .map(|v| Value::from(v as i64))
            .unwrap_or_else(|| value.clone()),
        Value::Array(a) => Value::Array(a.iter().map(canonical).collect()),
        Value::Object(m) => {
            Value::Object(m.iter().map(|(k, v)| (k.clone(), canonical(v))).collect())
        }
        _ => value.clone(),
    }
}
/// Compare with the same whole-float rule as canonical() without materializing
/// two copies of arbitrarily large receipts. Numbers are the only leaves
/// whose representations can change during canonicalization.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(left, right)| same(left, right))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, left)| y.get(key).is_some_and(|right| same(left, right)))
        }
        (Value::Number(x), Value::Number(y)) => {
            x == y || (x.is_f64() != y.is_f64() && canonical(a) == canonical(b))
        }
        _ => a == b,
    }
}

/// GDScript JSON decodes whole numbers as floats. Normalize only at the boundary;
/// numeric meaning stays the same and internal integer lookups remain cheap.
pub fn canonicalize_in_place(value: &mut Value) {
    match value {
        Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                if n.as_i64().is_none()
                    && f.is_finite()
                    && f.fract() == 0.0
                    && f.abs() <= 9_007_199_254_740_991.0
                {
                    *value = Value::from(f as i64);
                }
            }
        }
        Value::Array(rows) => {
            for row in rows {
                canonicalize_in_place(row)
            }
        }
        Value::Object(map) => {
            for child in map.values_mut() {
                canonicalize_in_place(child)
            }
        }
        _ => {}
    }
}
