use serde_json::Value;

use crate::common::{PlanError, field, round};

#[derive(Debug, Clone, PartialEq)]
pub struct ConnectorCutout {
    pub name: String,
    pub wall: String,
    pub offset_along: f64,
    pub width: f64,
    pub z_bottom: f64,
    pub z_top: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PcbSpec {
    pub body: String,
    pub width: f64,
    pub depth: f64,
    pub thickness: f64,
    /// Relative to the PCB's own min_x / min_y corner (mm).
    pub holes: Vec<[f64; 2]>,
    pub detected_holes: usize,
    pub detected_components: usize,
    pub max_top_component_height: f64,
    pub max_bottom_component_depth: f64,
    pub auto_connectors: Vec<ConnectorCutout>,
}

fn vec3(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    let x = a.first()?.as_f64()?;
    let y = a.get(1)?.as_f64()?;
    let z = a.get(2)?.as_f64()?;
    (x.is_finite() && y.is_finite() && z.is_finite()).then_some([x, y, z])
}

/// Resolves the target PCB body from `pcb_body` selection, or falls back to a body named
/// `"PCB"` / `"KiCad PCB"` (case-insensitive) when left empty (for 1-click KiCad imports).
pub fn resolve_pcb_body(params: &Value, measure: &Value) -> Result<String, PlanError> {
    if let Ok(explicit) = crate::common::selected_body(params, "pcb_body") {
        return Ok(explicit);
    }
    if let Some(bodies) = measure.get("bodies").and_then(Value::as_array) {
        for b in bodies {
            if let Some(name) = b.get("name").and_then(Value::as_str) {
                let lower = name.trim().to_ascii_lowercase();
                if lower == "pcb" || lower == "kicad pcb" {
                    return Ok(name.to_string());
                }
            }
        }
    }
    Err(field(
        "pcb_body",
        "select a PCB body (or import a KiCad board named PCB)",
    ))
}

pub fn inspect_pcb(
    body_name: &str,
    measure: &Value,
    faces: &Value,
    auto_detect_holes: bool,
    auto_detect_components: bool,
    component_clearance: f64,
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

    let mut detected_components = 0usize;
    let mut max_top_component_height = 0.0_f64;
    let mut max_bottom_component_depth = 0.0_f64;
    let mut raw_connectors: Vec<ConnectorCutout> = Vec::new();

    if auto_detect_components {
        for other in bodies {
            let Some(oname) = other.get("name").and_then(Value::as_str) else {
                continue;
            };
            if oname == body_name
                || oname.starts_with("PCB Enclosure")
                || oname.starts_with("PCB Carrier")
            {
                continue;
            }
            let Some(obb) = other.get("bbox") else {
                continue;
            };
            let (Some(omin), Some(omax)) = (vec3(obb.get("min")), vec3(obb.get("max"))) else {
                continue;
            };
            // Must overlap the PCB neighborhood in XY and Z.
            if omax[0] < min[0] - 5.0
                || omin[0] > max[0] + 5.0
                || omax[1] < min[1] - 5.0
                || omin[1] > max[1] + 5.0
                || omax[2] < min[2] - 30.0
                || omin[2] > max[2] + 80.0
            {
                continue;
            }

            detected_components += 1;
            max_top_component_height = max_top_component_height.max(round(omax[2] - max[2]));
            max_bottom_component_depth = max_bottom_component_depth.max(round(min[2] - omin[2]));

            // Edge connector detection: components above board top near/overhanging an edge.
            if omax[2] > max[2] + 1.5 {
                let d_front = omin[1] - min[1];
                let d_back = max[1] - omax[1];
                let d_left = omin[0] - min[0];
                let d_right = max[0] - omax[0];
                let candidates = [
                    ("front", d_front, omax[0] - omin[0], (omin[0] + omax[0]) * 0.5 - min[0], width),
                    ("back", d_back, omax[0] - omin[0], (omin[0] + omax[0]) * 0.5 - min[0], width),
                    ("left", d_left, omax[1] - omin[1], (omin[1] + omax[1]) * 0.5 - min[1], depth),
                    ("right", d_right, omax[1] - omin[1], (omin[1] + omax[1]) * 0.5 - min[1], depth),
                ];
                if let Some(&(wall, _dist, span, center_along, edge_len)) = candidates
                    .iter()
                    .filter(|&&(_, dist, span, _, edge_len)| {
                        dist <= 2.0 && span >= 3.0 && span <= edge_len * 0.85
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                {
                    let z_bottom = round((omin[2] - min[2]).max(thickness));
                    let z_top = round(omax[2] - min[2] + component_clearance);
                    if z_top > z_bottom + 1.0 {
                        let cw = round((span + 2.0 * component_clearance).min(edge_len - 2.0));
                        raw_connectors.push(ConnectorCutout {
                            name: oname.to_string(),
                            wall: wall.to_string(),
                            offset_along: round(center_along),
                            width: cw,
                            z_bottom,
                            z_top,
                        });
                    }
                }
            }
        }
    }

    let auto_connectors = merge_connectors(raw_connectors);

    Ok(PcbSpec {
        body: body_name.to_string(),
        width,
        depth,
        thickness,
        holes,
        detected_holes,
        detected_components,
        max_top_component_height,
        max_bottom_component_depth,
        auto_connectors,
    })
}

fn merge_connectors(mut list: Vec<ConnectorCutout>) -> Vec<ConnectorCutout> {
    list.sort_by(|a, b| {
        a.wall
            .cmp(&b.wall)
            .then_with(|| a.offset_along.total_cmp(&b.offset_along))
    });
    let mut merged: Vec<ConnectorCutout> = Vec::new();
    for item in list {
        if let Some(prev) = merged.last_mut().filter(|p| p.wall == item.wall) {
            let p0 = prev.offset_along - prev.width * 0.5;
            let p1 = prev.offset_along + prev.width * 0.5;
            let c0 = item.offset_along - item.width * 0.5;
            let c1 = item.offset_along + item.width * 0.5;
            if c0 <= p1 + 1.0 {
                let n0 = p0.min(c0);
                let n1 = p1.max(c1);
                prev.offset_along = round((n0 + n1) * 0.5);
                prev.width = round(n1 - n0);
                prev.z_bottom = prev.z_bottom.min(item.z_bottom);
                prev.z_top = prev.z_top.max(item.z_top);
                prev.name = format!("{}+{}", prev.name, item.name);
                continue;
            }
        }
        merged.push(item);
    }
    merged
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
        let spec = inspect_pcb("PCB", &measure, &faces, true, true, 0.5).unwrap();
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
        let spec = inspect_pcb("Plain", &measure, &faces, true, true, 0.5).unwrap();
        assert_eq!(spec.detected_holes, 0);
        assert_eq!(spec.holes.len(), 4);
    }

    #[test]
    fn resolves_kicad_pcb_without_explicit_selection() {
        let measure = json!({
            "bodies": [
                {"name": "PCB", "bbox": {"min": [0.0, 0.0, 0.0], "max": [50.0, 40.0, 1.6]}}
            ]
        });
        assert_eq!(resolve_pcb_body(&json!({}), &measure).unwrap(), "PCB");
        let non_pcb = json!({
            "bodies": [
                {"name": "Sample PCB", "bbox": {"min": [0.0, 0.0, 0.0], "max": [50.0, 40.0, 1.6]}}
            ]
        });
        assert!(resolve_pcb_body(&json!({"pcb_body": []}), &non_pcb).is_err());
    }

    #[test]
    fn detects_tall_bottom_and_edge_connector_keepouts_and_merges() {
        let measure = json!({
            "bodies": [
                {"name": "PCB", "bbox": {"min": [0.0, 0.0, 0.0], "max": [60.0, 40.0, 1.6]}},
                {"name": "U1", "bbox": {"min": [20.0, 15.0, 1.6], "max": [32.0, 27.0, 19.6]}},
                {"name": "BOT1", "bbox": {"min": [10.0, 10.0, -6.0], "max": [18.0, 18.0, 0.0]}},
                {"name": "J1", "bbox": {"min": [10.0, -1.0, 1.6], "max": [19.0, 6.0, 5.6]}},
                {"name": "J2", "bbox": {"min": [19.5, -0.5, 1.6], "max": [25.5, 6.0, 5.0]}},
                {"name": "J3", "bbox": {"min": [55.0, 14.0, 1.6], "max": [61.0, 24.0, 7.6]}}
            ]
        });
        let faces = json!({"faces": []});
        let spec = inspect_pcb("PCB", &measure, &faces, true, true, 0.5).unwrap();
        assert_eq!(spec.detected_components, 5);
        assert_eq!(spec.max_top_component_height, 18.0);
        assert_eq!(spec.max_bottom_component_depth, 6.0);
        assert_eq!(spec.auto_connectors.len(), 2);
        assert_eq!(spec.auto_connectors[0].wall, "front");
        assert_eq!(spec.auto_connectors[1].wall, "right");

        let disabled = inspect_pcb("PCB", &measure, &faces, true, false, 0.5).unwrap();
        assert_eq!(disabled.detected_components, 0);
        assert!(disabled.auto_connectors.is_empty());
    }
}
