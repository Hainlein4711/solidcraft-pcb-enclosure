use serde_json::Value;

use crate::common::{PlanError, field, round};

#[derive(Debug, Clone, PartialEq)]
pub struct PcbSpec {
    pub body: String,
    pub width: f64,
    pub depth: f64,
    pub thickness: f64,
    /// Relative to the PCB's own min_x / min_y corner (mm).
    pub holes: Vec<[f64; 2]>,
    pub detected_holes: usize,
}

fn vec3(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    let x = a.first()?.as_f64()?;
    let y = a.get(1)?.as_f64()?;
    let z = a.get(2)?.as_f64()?;
    (x.is_finite() && y.is_finite() && z.is_finite()).then_some([x, y, z])
}

pub fn inspect_pcb(
    body_name: &str,
    measure: &Value,
    faces: &Value,
    auto_detect_holes: bool,
) -> Result<PcbSpec, PlanError> {
    let Some(bodies) = measure.get("bodies").and_then(Value::as_array) else {
        return Err(field("pcb_body", "no bodies found in design"));
    };
    let Some(body) = bodies
        .iter()
        .find(|b| b.get("name").and_then(Value::as_str) == Some(body_name))
    else {
        return Err(field("pcb_body", format!("body `{body_name}` not found")));
    };
    let bb = body
        .get("bbox")
        .ok_or_else(|| field("pcb_body", "selected body has no bounding box"))?;
    let min = vec3(bb.get("min")).ok_or_else(|| field("pcb_body", "invalid bounding box"))?;
    let max = vec3(bb.get("max")).ok_or_else(|| field("pcb_body", "invalid bounding box"))?;

    let width = round((max[0] - min[0]).max(0.0));
    let depth = round((max[1] - min[1]).max(0.0));
    let thickness = round((max[2] - min[2]).max(0.0));
    if width < 10.0 || depth < 10.0 {
        return Err(field(
            "pcb_body",
            "selected PCB body must be at least 10 x 10 mm",
        ));
    }

    let mut detected = Vec::new();
    if auto_detect_holes
        && let Some(face_arr) = faces.get("faces").and_then(Value::as_array)
    {
        for f in face_arr {
            if f.get("surface_type").and_then(Value::as_str) != Some("cylinder") {
                continue;
            }
            let Some(cyl) = f.get("cylinder") else {
                continue;
            };
            let Some(axis) = vec3(cyl.get("axis")) else {
                continue;
            };
            if axis[2].abs() < 0.99 {
                continue;
            }
            let Some(radius) = cyl.get("radius").and_then(Value::as_f64) else {
                continue;
            };
            if !(0.75..=3.5).contains(&radius) {
                continue;
            }
            let Some(orig) = vec3(cyl.get("origin")) else {
                continue;
            };
            let rx = round(orig[0] - min[0]);
            let ry = round(orig[1] - min[1]);
            // Must be strictly inside the board outline (not a rounded outer corner).
            if rx < 1.5 || rx > width - 1.5 || ry < 1.5 || ry > depth - 1.5 {
                continue;
            }
            if !detected
                .iter()
                .any(|p: &[f64; 2]| ((p[0] - rx).powi(2) + (p[1] - ry).powi(2)).sqrt() < 0.5)
            {
                detected.push([rx, ry]);
            }
        }
    }

    let detected_holes = detected.len();
    let holes = if detected.is_empty() {
        let inset = 4.0_f64.min(width * 0.2).min(depth * 0.2);
        vec![
            [round(inset), round(inset)],
            [round(width - inset), round(inset)],
            [round(inset), round(depth - inset)],
            [round(width - inset), round(depth - inset)],
        ]
    } else {
        detected
    };

    Ok(PcbSpec {
        body: body_name.to_string(),
        width,
        depth,
        thickness,
        holes,
        detected_holes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detects_interior_vertical_mounting_holes_and_deduplicates() {
        let measure = json!({
            "bodies": [{
                "name": "PCB",
                "bbox": {"min": [10.0, 20.0, 0.0], "max": [70.0, 60.0, 1.6]}
            }]
        });
        let faces = json!({
            "faces": [
                {"surface_type": "plane"},
                {"surface_type": "cylinder", "cylinder": {"origin": [13.5, 23.5, 0.0], "axis": [0.0, 0.0, 1.0], "radius": 1.6}},
                {"surface_type": "cylinder", "cylinder": {"origin": [13.5, 23.5, 1.6], "axis": [0.0, 0.0, 1.0], "radius": 1.6}},
                {"surface_type": "cylinder", "cylinder": {"origin": [66.5, 56.5, 0.0], "axis": [0.0, 0.0, 1.0], "radius": 1.6}},
                {"surface_type": "cylinder", "cylinder": {"origin": [10.0, 20.0, 0.0], "axis": [0.0, 0.0, 1.0], "radius": 1.6}}
            ]
        });
        let spec = inspect_pcb("PCB", &measure, &faces, true).unwrap();
        assert_eq!(spec.width, 60.0);
        assert_eq!(spec.depth, 40.0);
        assert_eq!(spec.detected_holes, 2);
        assert_eq!(spec.holes, vec![[3.5, 3.5], [56.5, 36.5]]);
    }

    #[test]
    fn falls_back_to_four_corners_when_no_holes_detected() {
        let measure = json!({
            "bodies": [{
                "name": "Plain",
                "bbox": {"min": [0.0, 0.0, 0.0], "max": [50.0, 40.0, 1.6]}
            }]
        });
        let faces = json!({"faces": [{"surface_type": "plane"}]});
        let spec = inspect_pcb("Plain", &measure, &faces, true).unwrap();
        assert_eq!(spec.detected_holes, 0);
        assert_eq!(spec.holes.len(), 4);
    }
}
