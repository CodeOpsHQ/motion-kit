// SPDX-License-Identifier: MIT
//! `motion elements`: a quick reference of the scene elements and their fields, read from the
//! JSON Schema of the scene-file model (so it always matches what the parser accepts).
use anyhow::{Result, bail};
use serde_json::Value;

/// Animation fields shared by most elements; listed last, after the element's own fields.
const ANIM: [&str; 4] = ["in", "anim", "dur", "out"];

/// Every element: (name, schema of its value, description).
fn elements() -> Result<Vec<(String, Value, String)>> {
    let schema = serde_json::to_value(schemars::schema_for!(crate::scenefile::model::SceneFile))?;
    let defs = &schema["$defs"];
    let mut els = vec![];
    for v in defs["Element"]["oneOf"].as_array().into_iter().flatten() {
        let Some((key, val)) = v["properties"].as_object().and_then(|m| m.iter().next()) else { continue };
        let body = resolve(defs, val);
        let desc = text(v).or_else(|| text(&body)).unwrap_or_default();
        els.push((key.clone(), body, desc));
    }
    Ok(els)
}

/// Element names with their one-line descriptions (for shell completion).
pub fn names() -> Vec<(String, String)> {
    elements().unwrap_or_default().into_iter().map(|(n, _, d)| (n, first_sentence(&d).to_string())).collect()
}

pub fn print(name: Option<&str>) -> Result<()> {
    let els = elements()?;
    match name {
        None => {
            println!("Elements (write them as `- name: {{ fields }}` in a scene's `elements:` list):\n");
            for (n, _, d) in &els {
                println!("  {n:<9} {}", first_sentence(d));
            }
            println!("\nScene-level `chapter: {{ n, title, sub }}` makes a chapter card.");
            println!("Run `motion elements <name>` for the fields of one element.");
        }
        Some(want) => {
            let Some((n, body, d)) = els.iter().find(|(n, ..)| n == want) else {
                let names: Vec<&str> = els.iter().map(|(n, ..)| n.as_str()).collect();
                let hint = crate::scenefile::suggest(want, &names).map(|s| format!(" (did you mean `{s}`?)")).unwrap_or_default();
                bail!("unknown element `{want}`{hint}; one of: {}", names.join(", "));
            };
            println!("{n}: {d}\n");
            let Some(props) = body["properties"].as_object() else {
                println!("  value: {}", type_name(body));
                return Ok(());
            };
            let required: Vec<&str> = body["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let mut keys: Vec<&String> = props.keys().collect();
            let rank = |k: &str| match (required.iter().position(|r| *r == k), ANIM.iter().position(|a| *a == k)) {
                (Some(i), _) => (0, i),
                (None, None) => (1, 0),
                (None, Some(i)) => (2, i),
            };
            keys.sort_by_key(|k| (rank(k), (*k).clone()));
            let w = keys.iter().map(|k| k.len()).max().unwrap_or(0);
            for k in keys {
                let p = &props[k.as_str()];
                let req = if required.contains(&k.as_str()) { "required" } else { "optional" };
                let desc = text(p).unwrap_or_else(|| default_text(k).to_string());
                println!("{}", format!("  {k:<w$}  {req}  {:<8}  {desc}", type_name(p)).trim_end());
            }
            println!("\nNumbers may be expressions with variables, e.g. \"$x0 + 20\". Colors: g o w gr b line bg, #hex, rgba().");
        }
    }
    Ok(())
}

/// Follow a `$ref` into `$defs`.
fn resolve(defs: &Value, v: &Value) -> Value {
    match v["$ref"].as_str().and_then(|r| r.strip_prefix("#/$defs/")) {
        Some(name) => defs[name].clone(),
        None => v.clone(),
    }
}

fn text(v: &Value) -> Option<String> {
    v["description"].as_str().map(|s| s.replace('\n', " "))
}

fn first_sentence(s: &str) -> &str {
    let mut from = 0;
    while let Some(i) = s[from..].find(". ").map(|i| i + from) {
        if !(s[..i].ends_with("e.g") || s[..i].ends_with("i.e")) {
            return &s[..i];
        }
        from = i + 2;
    }
    s.trim_end_matches('.')
}

/// Descriptions for the geometry fields that the model leaves undocumented.
fn default_text(field: &str) -> &'static str {
    match field {
        "x" => "Left edge in px.",
        "y" => "Top edge in px.",
        "w" => "Width in px.",
        "h" => "Height in px.",
        "from" => "Start point `[x, y]` (with `to`).",
        "to" => "End point `[x, y]`; the head is here.",
        _ => "",
    }
}

/// A short type label for a field: number, text, color, yes/no, list, ...
fn type_name(v: &Value) -> String {
    if let Some(r) = v["$ref"].as_str() {
        return match r.trim_start_matches("#/$defs/") {
            "Num" => "number".into(),
            "AnimName" => "anim".into(),
            "IconKind" => "kind".into(),
            "Fit" => "fit".into(),
            "CodeTheme" => "theme".into(),
            other => other.to_lowercase().trim_end_matches("def").to_string(),
        };
    }
    if let Some(any) = v["anyOf"].as_array() {
        // Option<T>: the non-null alternative
        if let Some(t) = any.iter().find(|a| a["type"] != "null") {
            return type_name(t);
        }
    }
    let t = match &v["type"] {
        Value::Array(a) => a.iter().filter_map(Value::as_str).find(|t| *t != "null").unwrap_or("any").to_string(),
        Value::String(s) => s.clone(),
        _ => "any".into(),
    };
    match t.as_str() {
        "string" => "text",
        "boolean" => "yes/no",
        "array" => "list",
        "integer" | "number" => "number",
        _ => &t,
    }
    .to_string()
}
