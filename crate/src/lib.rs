#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod common;
mod enclosure;
mod pcb_inspect;
mod tray;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

    use craft::plugin::commands;
    use craft::plugin::types::{FieldFailure, PluginError};
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};

    use crate::common::{self, PlanError, Step};
    use crate::{enclosure, pcb_inspect, tray};

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params: Value =
                serde_json::from_str(&params).map_err(|e| invalid("params", e.to_string()))?;
            common::object(&params).map_err(from_plan)?;
            let result = match entry.as_str() {
                "build-enclosure" => run_enclosure(&params),
                "pcb-tray" => run_tray(&params),
                other => Err(invalid("entry", format!("unknown entry: {other}"))),
            };
            if result.is_ok() {
                let _ = commands::run("view.fit", "{}");
            }
            result
        }
    }

    fn run(command: &str, params: &Value) -> Result<Value, PluginError> {
        parse(&commands::run(command, &params.to_string())?)
    }

    fn run_steps(steps: &[Step], mut names: Vec<String>) -> Result<Vec<String>, PluginError> {
        for step in steps {
            let mut call = step.params.clone();
            if !step.creates
                && let Some(target) = names.get(step.part)
            {
                call["targets"] = json!([target]);
            }
            let reply = commands::run(step.command, &call.to_string())?;
            if step.creates
                && let Some(slot) = names.get_mut(step.part)
            {
                *slot = created(&reply, slot);
            }
        }
        Ok(names)
    }

    fn run_enclosure(params: &Value) -> Result<String, PluginError> {
        let pcb_name = common::selected_body(params, "pcb_body").map_err(from_plan)?;
        let r = enclosure::request(params).map_err(from_plan)?;
        let measure = run("inspect.measure", &json!({"summary": true}))?;
        let faces = run("model.faces", &json!({"body": pcb_name}))?;
        let pcb = pcb_inspect::inspect_pcb(&pcb_name, &measure, &faces, r.auto_detect_holes)
            .map_err(from_plan)?;
        let x0 = common::origin_x(&measure);
        let initial = if r.lid_style == "none" {
            vec!["PCB Enclosure Base".into()]
        } else {
            vec!["PCB Enclosure Base".into(), "PCB Enclosure Lid".into()]
        };
        let bodies = run_steps(&enclosure::steps(&r, &pcb, x0), initial)?;
        Ok(enclosure::reply(&r, &pcb, &bodies).to_string())
    }

    fn run_tray(params: &Value) -> Result<String, PluginError> {
        let pcb_name = common::selected_body(params, "pcb_body").map_err(from_plan)?;
        let r = tray::request(params).map_err(from_plan)?;
        let measure = run("inspect.measure", &json!({"summary": true}))?;
        let faces = run("model.faces", &json!({"body": pcb_name}))?;
        let pcb = pcb_inspect::inspect_pcb(&pcb_name, &measure, &faces, true).map_err(from_plan)?;
        let x0 = common::origin_x(&measure);
        let bodies = run_steps(&tray::steps(&r, &pcb, x0), vec!["PCB Carrier Tray".into()])?;
        Ok(tray::reply(&r, &pcb, bodies.first().map(String::as_str).unwrap_or_default()).to_string())
    }

    fn parse(reply: &str) -> Result<Value, PluginError> {
        serde_json::from_str(reply).map_err(|e| invalid("reply", e.to_string()))
    }

    fn created(reply: &str, default: &str) -> String {
        parse(reply)
            .ok()
            .and_then(|v| {
                v.get("created_bodies")
                    .and_then(Value::as_array)
                    .and_then(|a| a.first())
                    .and_then(Value::as_str)
                    .or_else(|| v.get("body").and_then(Value::as_str))
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| default.to_owned())
    }

    fn from_plan(err: PlanError) -> PluginError {
        match err {
            PlanError::Field { field, reason } => invalid(field, reason),
        }
    }

    fn invalid(field: &'static str, reason: impl Into<String>) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: field.into(),
            reason: reason.into(),
        })
    }

    export!(Plugin);
}
