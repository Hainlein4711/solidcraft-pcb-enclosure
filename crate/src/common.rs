use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub enum PlanError {
    Field {
        field: &'static str,
        reason: String,
    },
}

pub fn field(field: &'static str, reason: impl Into<String>) -> PlanError {
    PlanError::Field {
        field,
        reason: reason.into(),
    }
}

pub fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

pub fn object(params: &Value) -> Result<(), PlanError> {
    if params.is_object() {
        Ok(())
    } else {
        Err(field("params", "must be a JSON object"))
    }
}

pub fn number(
    params: &Value,
    key: &'static str,
    default: f64,
    (min, max): (f64, f64),
) -> Result<f64, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => {
            let n = v.as_f64().ok_or_else(|| field(key, "must be a number"))?;
            if !n.is_finite() || n < min || n > max {
                return Err(field(key, format!("must be between {min} and {max}")));
            }
            Ok(n)
        }
    }
}

pub fn boolean(params: &Value, key: &'static str, default: bool) -> Result<bool, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_bool().ok_or_else(|| field(key, "must be true or false")),
    }
}

pub fn choice(
    params: &Value,
    key: &'static str,
    default: &str,
    allowed: &[&str],
) -> Result<String, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default.to_string()),
        Some(v) => {
            let s = v.as_str().ok_or_else(|| field(key, "must be a text value"))?;
            if allowed.contains(&s) {
                Ok(s.to_string())
            } else {
                Err(field(key, format!("must be one of: {}", allowed.join(", "))))
            }
        }
    }
}

pub fn selected_body(params: &Value, key: &'static str) -> Result<String, PlanError> {
    let Some(val) = params.get(key) else {
        return Err(field(key, "select a PCB body"));
    };
    if let Some(s) = val.as_str().filter(|s| !s.trim().is_empty()) {
        return Ok(s.to_string());
    }
    if let Some(arr) = val.as_array() {
        for item in arr {
            if let Some(s) = item.as_str().filter(|s| !s.trim().is_empty()) {
                return Ok(s.to_string());
            }
            if let Some(s) = item
                .get("body")
                .or_else(|| item.get("name"))
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
            {
                return Ok(s.to_string());
            }
        }
    }
    if let Some(s) = val
        .get("body")
        .or_else(|| val.get("name"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        return Ok(s.to_string());
    }
    Err(field(key, "select a valid PCB body"))
}

pub fn origin_x(measure: &Value) -> f64 {
    let Some(max_x) = measure
        .get("total")
        .and_then(|t| t.get("bbox"))
        .and_then(|b| b.get("max"))
        .and_then(|m| m.get(0))
        .and_then(Value::as_f64)
    else {
        return 0.0;
    };
    if max_x.is_finite() {
        round(max_x + 20.0)
    } else {
        0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub command: &'static str,
    pub params: Value,
    pub part: usize,
    pub creates: bool,
}

pub fn box_step(
    part: usize,
    creates: bool,
    body_name: &str,
    min: [f64; 3],
    max: [f64; 3],
    op: &str,
) -> Step {
    let mut params = json!({
        "length": round(max[0] - min[0]),
        "width": round(max[1] - min[1]),
        "height": round(max[2] - min[2]),
        "corner": [round(min[0]), round(min[1]), round(min[2])],
    });
    if creates {
        params["body_name"] = json!(body_name);
    } else {
        params["operation"] = json!(op);
    }
    Step {
        command: "solid.box",
        params,
        part,
        creates,
    }
}

pub fn cylinder_step(
    part: usize,
    creates: bool,
    body_name: &str,
    base: [f64; 3],
    diameter: f64,
    height: f64,
    op: &str,
) -> Step {
    let mut params = json!({
        "diameter": round(diameter),
        "height": round(height),
        "base": [round(base[0]), round(base[1]), round(base[2])],
    });
    if creates {
        params["body_name"] = json!(body_name);
    } else {
        params["operation"] = json!(op);
    }
    Step {
        command: "solid.cylinder",
        params,
        part,
        creates,
    }
}
