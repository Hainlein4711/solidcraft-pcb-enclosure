use serde_json::{Value, json};

use crate::common::{PlanError, Step, box_step, cylinder_step, number, round};
use crate::pcb_inspect::PcbSpec;

const OVERRUN: f64 = 0.2;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub base_thickness: f64,
    pub standoff_height: f64,
    pub standoff_od: f64,
    pub screw_hole: f64,
    pub margin: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    Ok(Request {
        base_thickness: number(params, "base_thickness", 2.4, (1.5, 6.0))?,
        standoff_height: number(params, "standoff_height", 5.0, (2.0, 20.0))?,
        standoff_od: number(params, "standoff_od", 6.5, (4.0, 12.0))?,
        screw_hole: number(params, "screw_hole", 2.8, (1.5, 5.0))?,
        margin: number(params, "margin", 3.0, (1.0, 15.0))?,
    })
}

pub fn steps(r: &Request, pcb: &PcbSpec, x0: f64) -> Vec<Step> {
    let tray_w = pcb.width + 2.0 * r.margin;
    let tray_d = pcb.depth + 2.0 * r.margin;
    let name = "PCB Carrier Tray";

    let mut out = vec![box_step(
        0,
        true,
        name,
        [x0, 0.0, 0.0],
        [x0 + tray_w, tray_d, r.base_thickness],
        "new",
    )];

    // Weight-saving center cutout if tray is wide enough
    if tray_w > 34.0 && tray_d > 34.0 {
        out.push(box_step(
            0,
            false,
            name,
            [x0 + 10.0, 10.0, -OVERRUN],
            [x0 + tray_w - 10.0, tray_d - 10.0, r.base_thickness + OVERRUN],
            "cut",
        ));
    }

    // Standoffs at detected PCB mounting holes
    for &[hx, hy] in &pcb.holes {
        let cx = x0 + r.margin + hx;
        let cy = r.margin + hy;
        out.push(cylinder_step(
            0,
            false,
            name,
            [cx, cy, r.base_thickness - 0.1],
            r.standoff_od,
            r.standoff_height + 0.1,
            "join",
        ));
        out.push(cylinder_step(
            0,
            false,
            name,
            [cx, cy, r.base_thickness - 0.1],
            r.screw_hole,
            r.standoff_height + 0.3,
            "cut",
        ));
    }

    out
}

pub fn reply(r: &Request, pcb: &PcbSpec, body: &str) -> Value {
    json!({
        "body": body,
        "pcb_body": pcb.body,
        "pcb_size_mm": [pcb.width, pcb.depth, pcb.thickness],
        "detected_holes": pcb.detected_holes,
        "standoffs": pcb.holes.len(),
        "tray_size_mm": [round(pcb.width + 2.0 * r.margin), round(pcb.depth + 2.0 * r.margin), round(r.base_thickness + r.standoff_height)],
    })
}
