use serde_json::{Value, json};

use crate::common::{PlanError, Step, boolean, box_step, choice, cylinder_step, number, round};
use crate::pcb_inspect::PcbSpec;

const OVERRUN: f64 = 0.2;
pub const LID_STYLES: &[&str] = &["snap", "screw", "none"];
pub const CONNECTOR_WALLS: &[&str] = &["none", "left", "right", "front", "back"];

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub auto_detect_holes: bool,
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

pub fn steps(r: &Request, pcb: &PcbSpec, x0: f64) -> Vec<Step> {
    let inner_w = pcb.width + 2.0 * r.clearance;
    let inner_d = pcb.depth + 2.0 * r.clearance;
    let outer_w = inner_w + 2.0 * r.wall;
    let outer_d = inner_d + 2.0 * r.wall;
    let outer_h = r.floor + r.standoff_height + pcb.thickness + r.headroom;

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
            r.standoff_height + 0.1,
            "join",
        ));
        out.push(cylinder_step(
            0,
            false,
            base_name,
            [cx, cy, r.floor - 0.1],
            r.screw_hole,
            r.standoff_height + 0.3,
            "cut",
        ));
    }

    // Connector cutout on the selected wall
    if r.connector_wall != "none" {
        let cz0 = r.floor + r.standoff_height;
        let cz1 = (cz0 + r.connector_height).min(outer_h - 1.5);
        if cz1 > cz0 + 1.0 {
            let cw = r.connector_width.min(inner_w - 4.0).min(inner_d - 4.0).max(3.0);
            let (min, max) = match r.connector_wall.as_str() {
                "front" => {
                    let cx = x0 + outer_w * 0.5;
                    ([cx - cw * 0.5, -OVERRUN, cz0], [cx + cw * 0.5, r.wall + OVERRUN, cz1])
                }
                "back" => {
                    let cx = x0 + outer_w * 0.5;
                    (
                        [cx - cw * 0.5, outer_d - r.wall - OVERRUN, cz0],
                        [cx + cw * 0.5, outer_d + OVERRUN, cz1],
                    )
                }
                "left" => {
                    let cy = outer_d * 0.5;
                    ([x0 - OVERRUN, cy - cw * 0.5, cz0], [x0 + r.wall + OVERRUN, cy + cw * 0.5, cz1])
                }
                "right" => {
                    let cy = outer_d * 0.5;
                    (
                        [x0 + outer_w - r.wall - OVERRUN, cy - cw * 0.5, cz0],
                        [x0 + outer_w + OVERRUN, cy + cw * 0.5, cz1],
                    )
                }
                _ => ([0.0; 3], [0.0; 3]),
            };
            out.push(box_step(0, false, base_name, min, max, "cut"));
        }
    }

    // Side ventilation slots along left/right walls (high up)
    if r.vent_slots && outer_d > 30.0 && outer_h > 14.0 {
        let vz0 = outer_h - 6.0;
        let vz1 = outer_h - 2.5;
        let n_slots = ((inner_d - 12.0) / 6.0).floor().clamp(2.0, 6.0) as usize;
        let start_y = outer_d * 0.5 - ((n_slots as f64 - 1.0) * 6.0) * 0.5;
        for i in 0..n_slots {
            let cy = start_y + i as f64 * 6.0;
            if r.connector_wall != "left" {
                out.push(box_step(
                    0,
                    false,
                    base_name,
                    [x0 - OVERRUN, cy - 1.0, vz0],
                    [x0 + r.wall + OVERRUN, cy + 1.0, vz1],
                    "cut",
                ));
            }
            if r.connector_wall != "right" {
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
    let outer_w = round(pcb.width + 2.0 * (r.clearance + r.wall));
    let outer_d = round(pcb.depth + 2.0 * (r.clearance + r.wall));
    let outer_h = round(r.floor + r.standoff_height + pcb.thickness + r.headroom);
    json!({
        "pcb_body": pcb.body,
        "pcb_size_mm": [pcb.width, pcb.depth, pcb.thickness],
        "detected_holes": pcb.detected_holes,
        "standoffs": pcb.holes.len(),
        "outer_size_mm": [outer_w, outer_d, outer_h],
        "lid_style": r.lid_style,
        "bodies": bodies,
    })
}
