use serde_json::{Value, json};

use crate::common::{PlanError, Step, boolean, box_step, choice, cylinder_step, number, round};
use crate::pcb_inspect::PcbSpec;

const OVERRUN: f64 = 0.2;
pub const LID_STYLES: &[&str] = &["snap", "screw", "none"];
pub const CONNECTOR_WALLS: &[&str] = &["none", "left", "right", "front", "back"];

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub auto_detect_holes: bool,
    pub auto_detect_components: bool,
    pub component_margin: f64,
    pub clearance: f64,
    pub wall: f64,
    pub floor: f64,
    pub standoff_height: f64,
    pub standoff_od: f64,
    pub screw_hole: f64,
    pub headroom: f64,
    pub lid_style: String,
    pub vent_slots: bool,
    pub mounting_flanges: bool,
    pub connector_wall: String,
    pub connector_width: f64,
    pub connector_height: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    Ok(Request {
        auto_detect_holes: boolean(params, "auto_detect_holes", true)?,
        auto_detect_components: boolean(params, "auto_detect_components", true)?,
        component_margin: number(params, "component_margin", 2.0, (0.5, 15.0))?,
        clearance: number(params, "clearance", 0.5, (0.1, 5.0))?,
        wall: number(params, "wall", 2.2, (1.2, 6.0))?,
        floor: number(params, "floor", 2.0, (1.2, 6.0))?,
        standoff_height: number(params, "standoff_height", 5.0, (2.0, 20.0))?,
        standoff_od: number(params, "standoff_od", 6.5, (4.0, 12.0))?,
        screw_hole: number(params, "screw_hole", 2.8, (1.5, 5.0))?,
        headroom: number(params, "headroom", 12.0, (4.0, 60.0))?,
        lid_style: choice(params, "lid_style", "snap", LID_STYLES)?,
        vent_slots: boolean(params, "vent_slots", true)?,
        mounting_flanges: boolean(params, "mounting_flanges", false)?,
        connector_wall: choice(params, "connector_wall", "front", CONNECTOR_WALLS)?,
        connector_width: number(params, "connector_width", 14.0, (4.0, 60.0))?,
        connector_height: number(params, "connector_height", 7.0, (3.0, 30.0))?,
    })
}

pub fn effective_headroom(r: &Request, pcb: &PcbSpec) -> f64 {
    if r.auto_detect_components && pcb.max_top_component_height > 0.0 {
        r.headroom
            .max(round(pcb.max_top_component_height + r.component_margin))
            .min(120.0)
    } else {
        r.headroom
    }
}

pub fn effective_standoff(r: &Request, pcb: &PcbSpec) -> f64 {
    if r.auto_detect_components && pcb.max_bottom_component_depth > 0.0 {
        r.standoff_height
            .max(round(pcb.max_bottom_component_depth + 1.0))
            .min(30.0)
    } else {
        r.standoff_height
    }
}

#[derive(Clone, Copy)]
struct WallFrame {
    x0: f64,
    outer_w: f64,
    outer_d: f64,
    pcb_ox: f64,
    pcb_oy: f64,
    wall_t: f64,
}

fn wall_cutout_box(
    wall: &str,
    offset_along: f64,
    width: f64,
    cz0: f64,
    cz1: f64,
    f: WallFrame,
) -> Option<([f64; 3], [f64; 3])> {
    if cz1 <= cz0 + 1.0 {
        return None;
    }
    Some(match wall {
        "front" => {
            let cx = f.pcb_ox + offset_along;
            ([cx - width * 0.5, -OVERRUN, cz0], [cx + width * 0.5, f.wall_t + OVERRUN, cz1])
        }
        "back" => {
            let cx = f.pcb_ox + offset_along;
            (
                [cx - width * 0.5, f.outer_d - f.wall_t - OVERRUN, cz0],
                [cx + width * 0.5, f.outer_d + OVERRUN, cz1],
            )
        }
        "left" => {
            let cy = f.pcb_oy + offset_along;
            ([f.x0 - OVERRUN, cy - width * 0.5, cz0], [f.x0 + f.wall_t + OVERRUN, cy + width * 0.5, cz1])
        }
        "right" => {
            let cy = f.pcb_oy + offset_along;
            (
                [f.x0 + f.outer_w - f.wall_t - OVERRUN, cy - width * 0.5, cz0],
                [f.x0 + f.outer_w + OVERRUN, cy + width * 0.5, cz1],
            )
        }
        _ => return None,
    })
}

pub fn steps(r: &Request, pcb: &PcbSpec, x0: f64) -> Vec<Step> {
    let inner_w = pcb.width + 2.0 * r.clearance;
    let inner_d = pcb.depth + 2.0 * r.clearance;
    let outer_w = inner_w + 2.0 * r.wall;
    let outer_d = inner_d + 2.0 * r.wall;
    let eff_standoff = effective_standoff(r, pcb);
    let eff_headroom = effective_headroom(r, pcb);
    let outer_h = r.floor + eff_standoff + pcb.thickness + eff_headroom;

    let base_name = "PCB Enclosure Base";
    let mut out = vec![box_step(
        0,
        true,
        base_name,
        [x0, 0.0, 0.0],
        [x0 + outer_w, outer_d, outer_h],
        "new",
    )];

    // Hollow cavity
    out.push(box_step(
        0,
        false,
        base_name,
        [x0 + r.wall, r.wall, r.floor],
        [x0 + r.wall + inner_w, r.wall + inner_d, outer_h + OVERRUN],
        "cut",
    ));

    // Standoffs matching detected PCB holes (or 4 corners)
    let pcb_ox = x0 + r.wall + r.clearance;
    let pcb_oy = r.wall + r.clearance;
    for &[hx, hy] in &pcb.holes {
        let cx = pcb_ox + hx;
        let cy = pcb_oy + hy;
        out.push(cylinder_step(
            0,
            false,
            base_name,
            [cx, cy, r.floor - 0.1],
            r.standoff_od,
            eff_standoff + 0.1,
            "join",
        ));
        out.push(cylinder_step(
            0,
            false,
            base_name,
            [cx, cy, r.floor - 0.1],
            r.screw_hole,
            eff_standoff + 0.3,
            "cut",
        ));
    }

    let wf = WallFrame {
        x0,
        outer_w,
        outer_d,
        pcb_ox,
        pcb_oy,
        wall_t: r.wall,
    };
    // Auto-detected edge connector cutouts from KiCad keep-outs
    let mut cutout_walls: Vec<(&str, f64, f64)> = Vec::new();
    for conn in &pcb.auto_connectors {
        let cz0 = r.floor + eff_standoff + conn.z_bottom;
        let cz1 = (r.floor + eff_standoff + conn.z_top).min(outer_h - 1.5);
        if let Some((min, max)) = wall_cutout_box(
            &conn.wall,
            conn.offset_along,
            conn.width,
            cz0,
            cz1,
            wf,
        ) {
            out.push(box_step(0, false, base_name, min, max, "cut"));
            cutout_walls.push((conn.wall.as_str(), cz0, cz1));
        }
    }

    // Manual connector cutout on the selected wall (if no auto-cutout already on that wall)
    if r.connector_wall != "none"
        && !cutout_walls.iter().any(|(w, _, _)| *w == r.connector_wall)
    {
        let cz0 = r.floor + eff_standoff;
        let cz1 = (cz0 + r.connector_height).min(outer_h - 1.5);
        let cw = r.connector_width.min(inner_w - 4.0).min(inner_d - 4.0).max(3.0);
        let center_along = match r.connector_wall.as_str() {
            "front" | "back" => pcb.width * 0.5,
            _ => pcb.depth * 0.5,
        };
        if let Some((min, max)) = wall_cutout_box(
            &r.connector_wall,
            center_along,
            cw,
            cz0,
            cz1,
            wf,
        ) {
            out.push(box_step(0, false, base_name, min, max, "cut"));
            cutout_walls.push((r.connector_wall.as_str(), cz0, cz1));
        }
    }

    // Side ventilation slots along left/right walls (high up), skipping walls with cutouts overlapping vents
    if r.vent_slots && outer_d > 30.0 && outer_h > 14.0 {
        let vz0 = outer_h - 6.0;
        let vz1 = outer_h - 2.5;
        let left_blocked = cutout_walls.iter().any(|&(w, c0, c1)| w == "left" && c1 > vz0 - 1.0 && c0 < vz1 + 1.0);
        let right_blocked = cutout_walls.iter().any(|&(w, c0, c1)| w == "right" && c1 > vz0 - 1.0 && c0 < vz1 + 1.0);
        let n_slots = ((inner_d - 12.0) / 6.0).floor().clamp(2.0, 6.0) as usize;
        let start_y = outer_d * 0.5 - ((n_slots as f64 - 1.0) * 6.0) * 0.5;
        for i in 0..n_slots {
            let cy = start_y + i as f64 * 6.0;
            if !left_blocked {
                out.push(box_step(
                    0,
                    false,
                    base_name,
                    [x0 - OVERRUN, cy - 1.0, vz0],
                    [x0 + r.wall + OVERRUN, cy + 1.0, vz1],
                    "cut",
                ));
            }
            if !right_blocked {
                out.push(box_step(
                    0,
                    false,
                    base_name,
                    [x0 + outer_w - r.wall - OVERRUN, cy - 1.0, vz0],
                    [x0 + outer_w + OVERRUN, cy + 1.0, vz1],
                    "cut",
                ));
            }
        }
    }

    // Optional external mounting flanges
    if r.mounting_flanges {
        let fw = 10.0;
        let fl = 18.0_f64.min(outer_d * 0.4);
        let fy0 = (outer_d - fl) * 0.5;
        for (fx0, fx1, hx) in [
            (x0 - fw, x0 + 0.2, x0 - fw * 0.5),
            (x0 + outer_w - 0.2, x0 + outer_w + fw, x0 + outer_w + fw * 0.5),
        ] {
            out.push(box_step(
                0,
                false,
                base_name,
                [fx0, fy0, 0.0],
                [fx1, fy0 + fl, 3.0],
                "join",
            ));
            out.push(cylinder_step(
                0,
                false,
                base_name,
                [hx, outer_d * 0.5, -OVERRUN],
                3.4,
                3.0 + 2.0 * OVERRUN,
                "cut",
            ));
        }
    }

    // Optional lid placed cleanly next to the base along +Y
    if r.lid_style != "none" {
        let lid_name = "PCB Enclosure Lid";
        let ly0 = outer_d + 12.0;
        let lid_t = r.floor;
        out.push(box_step(
            1,
            true,
            lid_name,
            [x0, ly0, 0.0],
            [x0 + outer_w, ly0 + outer_d, lid_t],
            "new",
        ));
        if r.lid_style == "snap" {
            let lip_inset = r.wall + 0.25;
            let lip_w = outer_w - 2.0 * lip_inset;
            let lip_d = outer_d - 2.0 * lip_inset;
            if lip_w > 6.0 && lip_d > 6.0 {
                out.push(box_step(
                    1,
                    false,
                    lid_name,
                    [x0 + lip_inset, ly0 + lip_inset, lid_t - 0.1],
                    [x0 + outer_w - lip_inset, ly0 + outer_d - lip_inset, lid_t + 2.4],
                    "join",
                ));
                out.push(box_step(
                    1,
                    false,
                    lid_name,
                    [x0 + lip_inset + 1.4, ly0 + lip_inset + 1.4, lid_t - 0.05],
                    [
                        x0 + outer_w - lip_inset - 1.4,
                        ly0 + outer_d - lip_inset - 1.4,
                        lid_t + 2.6,
                    ],
                    "cut",
                ));
            }
        } else if r.lid_style == "screw" {
            for (hx, hy) in [
                (r.wall * 0.5 + 2.0, r.wall * 0.5 + 2.0),
                (outer_w - r.wall * 0.5 - 2.0, r.wall * 0.5 + 2.0),
                (r.wall * 0.5 + 2.0, outer_d - r.wall * 0.5 - 2.0),
                (outer_w - r.wall * 0.5 - 2.0, outer_d - r.wall * 0.5 - 2.0),
            ] {
                out.push(cylinder_step(
                    1,
                    false,
                    lid_name,
                    [x0 + hx, ly0 + hy, -OVERRUN],
                    3.2,
                    lid_t + 2.0 * OVERRUN,
                    "cut",
                ));
            }
        }
    }

    out
}

pub fn reply(r: &Request, pcb: &PcbSpec, bodies: &[String]) -> Value {
    let eff_standoff = effective_standoff(r, pcb);
    let eff_headroom = effective_headroom(r, pcb);
    let outer_w = round(pcb.width + 2.0 * (r.clearance + r.wall));
    let outer_d = round(pcb.depth + 2.0 * (r.clearance + r.wall));
    let outer_h = round(r.floor + eff_standoff + pcb.thickness + eff_headroom);
    json!({
        "pcb_body": pcb.body,
        "pcb_size_mm": [pcb.width, pcb.depth, pcb.thickness],
        "detected_holes": pcb.detected_holes,
        "detected_components": pcb.detected_components,
        "effective_headroom_mm": eff_headroom,
        "effective_standoff_mm": eff_standoff,
        "auto_connector_cutouts": pcb.auto_connectors.len(),
        "standoffs": pcb.holes.len(),
        "outer_size_mm": [outer_w, outer_d, outer_h],
        "lid_style": r.lid_style,
        "bodies": bodies,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pcb_inspect::ConnectorCutout;

    #[test]
    fn auto_adjusts_headroom_standoffs_and_cuts_connectors() {
        let pcb = PcbSpec {
            body: "PCB".into(),
            width: 60.0,
            depth: 40.0,
            thickness: 1.6,
            holes: vec![[3.5, 3.5]],
            detected_holes: 1,
            detected_components: 3,
            max_top_component_height: 18.0,
            max_bottom_component_depth: 6.0,
            auto_connectors: vec![ConnectorCutout {
                name: "J1".into(),
                wall: "right".into(),
                offset_along: 20.0,
                width: 10.0,
                z_bottom: 1.6,
                z_top: 8.1,
            }],
        };
        let r = request(&json!({"lid_style": "none"})).unwrap();
        assert_eq!(effective_headroom(&r, &pcb), 20.0);
        assert_eq!(effective_standoff(&r, &pcb), 7.0);
        let s = steps(&r, &pcb, 0.0);
        assert!(!s.is_empty());
        let rep = reply(&r, &pcb, &["PCB Enclosure Base".into()]);
        assert_eq!(rep["detected_components"], 3);
        assert_eq!(rep["auto_connector_cutouts"], 1);
        assert_eq!(rep["effective_headroom_mm"], 20.0);
        assert_eq!(rep["effective_standoff_mm"], 7.0);
    }
}
