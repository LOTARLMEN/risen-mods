//! Classify the names of an in-game `name_trace.log` (mods/name-trace) by the `ScriptNames` rule that
//! explains them: script/library literal, native-module literal, reviewed pattern, template property,
//! or a same-name group of mounted carriers (e.g. roaming anchors). Read-only; prints JSON.
use risen_formats::{
    references,
    script_refs::{Rule, ScriptNames, SourceKind},
    vfs::GameVfs,
};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "name_trace_check GAME TRACE_LOG";
    let vfs = GameVfs::open(args.next().ok_or(usage)?)?;
    let log = std::fs::read_to_string(args.next().ok_or(usage)?)?;
    let scripts = ScriptNames::mounted(&vfs)?;
    // Lowercase entity name -> property set classes of its mounted carriers.
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut classes = BTreeMap::<String, BTreeSet<String>>::new();
    for node in refs.nodes() {
        classes.entry(node.name.to_lowercase()).or_default().extend(node.classes.iter().cloned());
    }
    // name -> (functions, results, callers)
    let mut names = BTreeMap::<String, (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>)>::new();
    for line in log.lines() {
        let f: Vec<_> = line.split('\t').collect();
        if f.len() < 5 {
            continue;
        }
        let entry = names.entry(f[2].to_owned()).or_default();
        entry.0.insert(f[1].to_owned());
        entry.1.insert(f[3].to_owned());
        entry.2.insert(f[4].split(' ').take(2).collect::<Vec<_>>().join(" "));
    }
    let mut counts = BTreeMap::<&str, usize>::new();
    let mut rows = vec![];
    for (name, (functions, results, callers)) in &names {
        let matches = scripts.matches(name);
        let group = classes
            .get(&name.to_lowercase())
            .into_iter()
            .flatten()
            .find_map(|c| scripts.same_name_group(c));
        let literal = |native: bool| {
            matches.iter().any(|m| m.rule == Rule::Literal && (m.source.kind == SourceKind::NativeModule) == native)
        };
        let class = if name.is_empty() {
            "empty"
        } else if literal(false) {
            "literal"
        } else if literal(true) {
            "native_literal"
        } else if matches.iter().any(|m| matches!(m.rule, Rule::Pattern { .. })) {
            "pattern"
        } else if matches.iter().any(|m| matches!(m.rule, Rule::TemplateProperty { .. })) {
            "template_property"
        } else if group.is_some() {
            "same_name_group"
        } else {
            "unexplained"
        };
        *counts.entry(class).or_default() += 1;
        if class != "literal" {
            let sources: BTreeSet<_> = matches.iter().chain(&group).map(|m| m.source.path.as_str()).collect();
            rows.push(json!({"name":name,"class":class,"functions":functions,"results":results,
                "callers":callers,"sources":sources}));
        }
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"distinct_names":names.len(),"classes":counts,
        "script_sources":scripts.sources().len(),"non_literal":rows}))?
    );
    Ok(())
}
