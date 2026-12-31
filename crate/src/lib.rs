#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod common;
mod enclosure;
mod pcb_inspect;
mod tray;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

    use craft::plugin::{commands, forms, storage};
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
                "edit-last" => run_edit_last(),
                other => Err(invalid("entry", format!("unknown entry: {other}"))),
            };
            if result.is_ok() && entry != "edit-last" {
                let _ = commands::run("view.fit", "{}");
                if !is_preview() {
                    let saved = json!({ "entry": entry, "params": params });
                    let _ = storage::put_blob(
                        "last_run.json",
                        saved.to_string().as_bytes(),
                        false,
                        false,
                    );
                }
            }
            result
        }
    }

    fn is_preview() -> bool {
        commands::run("plugin.preview", "{}")
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("preview")?.as_bool())
            .unwrap_or(false)
    }

    fn run_edit_last() -> Result<String, PluginError> {
        let Ok(bytes) = storage::get_blob(None, "last_run.json", 0, 1_048_576) else {
            return Err(invalid(
                "edit-last",
                "no previous PCB enclosure or tray found in this design yet: create one first",
            ));
        };
        if bytes.is_empty() {
            return Err(invalid(
                "edit-last",
                "no previous PCB enclosure or tray found in this design yet: create one first",
            ));
        }
        let text = String::from_utf8(bytes)
            .map_err(|e| invalid("edit-last", format!("invalid stored UTF-8: {e}")))?;
        let saved: Value = serde_json::from_str(&text)
            .map_err(|e| invalid("edit-last", format!("invalid stored JSON: {e}")))?;
        let entry = saved
            .get("entry")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("edit-last", "stored run has no entry name"))?;
        let params = saved.get("params").cloned().unwrap_or_else(|| json!({}));
        match forms::open(entry, &params.to_string()) {
            Ok(()) => Ok(json!({"opened": true, "entry": entry, "params": params}).to_string()),
            Err(_) => Ok(json!({
                "opened": false,
                "entry": entry,
                "params": params,
                "note": "Run Edit Last Part interactively in SolidCraft to reopen the pre-filled dialog."
            })
            .to_string()),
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
        let r = enclosure::request(params).map_err(from_plan)?;
        let measure = run("inspect.measure", &json!({"summary": true}))?;
        let pcb_name = pcb_inspect::resolve_pcb_body(params, &measure).map_err(from_plan)?;
        let faces = run("model.faces", &json!({"body": pcb_name}))?;
        let pcb = pcb_inspect::inspect_pcb(
            &pcb_name,
            &measure,
            &faces,
            r.auto_detect_holes,
            r.auto_detect_components,
            r.clearance,
        )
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
        let r = tray::request(params).map_err(from_plan)?;
        let measure = run("inspect.measure", &json!({"summary": true}))?;
        let pcb_name = pcb_inspect::resolve_pcb_body(params, &measure).map_err(from_plan)?;
        let faces = run("model.faces", &json!({"body": pcb_name}))?;
        let pcb = pcb_inspect::inspect_pcb(&pcb_name, &measure, &faces, true, false, 0.0)
            .map_err(from_plan)?;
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
