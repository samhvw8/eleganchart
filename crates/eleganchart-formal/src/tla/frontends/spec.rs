use std::collections::{BTreeMap, BTreeSet};

use crate::tla::frontends::value::is_name;
use crate::tla::ir::{Config, ConfigSection, Spec};

pub struct Checks {
    pub invariants: Vec<String>,
    pub properties: Vec<String>,
    pub deadlock: bool,
    pub written: Vec<ConfigSection>,
}

pub fn read_checks(config_file: &str, config: &Config) -> Result<Checks, String> {
    let refuse = |words: &str| format!("TLC refuses the config {config_file}. {words}");
    if config.spec.is_some() && (config.init.is_some() || config.next.is_some()) {
        return Err(refuse(
            "The configuration file cannot specify both INIT/NEXT and SPECIFICATION fields.",
        ));
    }
    if config.spec.is_none() && config.init.is_none() {
        return Err(refuse(
            "The configuration file did not specify the initial state predicate.",
        ));
    }
    let written = config
        .sections
        .iter()
        .filter(|s| !matches!(s.key.as_str(), "INVARIANT" | "PROPERTY" | "CHECK_DEADLOCK"))
        .cloned()
        .collect();
    Ok(Checks {
        invariants: config.invariants.clone(),
        properties: config.properties.clone(),
        deadlock: config.check_deadlock != Some(false),
        written,
    })
}

#[derive(Debug, Clone)]
pub struct XmlNode {
    pub tag: String,
    pub text: String,
    pub children: Vec<XmlNode>,
}

impl XmlNode {
    fn child(&self, tag: &str) -> Option<&XmlNode> {
        self.children.iter().find(|c| c.tag == tag)
    }

    fn child_text(&self, tag: &str) -> &str {
        self.child(tag).map_or("", |n| n.text.as_str())
    }
}

fn decode_xml_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < text.len() {
        let rest = &text[i..];
        if let Some(amp) = rest.find('&') {
            out.push_str(&rest[..amp]);
            let after = &rest[amp + 1..];
            if let Some(semi) = after.find(';') {
                let ent = &after[..semi];
                let decoded = match ent {
                    "amp" => Some("&".to_string()),
                    "apos" => Some("'".to_string()),
                    "gt" => Some(">".to_string()),
                    "lt" => Some("<".to_string()),
                    "quot" => Some("\"".to_string()),
                    _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string()),
                    _ if ent.starts_with('#') => ent[1..]
                        .parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string()),
                    _ => None,
                };
                if let Some(s) = decoded {
                    out.push_str(&s);
                    i += amp + 1 + semi + 1;
                    continue;
                }
            }
            out.push('&');
            i += amp + 1;
        } else {
            out.push_str(rest);
            break;
        }
    }
    out
}

fn parse_xml(xml: &str) -> XmlNode {
    let mut stack = vec![XmlNode {
        tag: String::new(),
        text: String::new(),
        children: Vec::new(),
    }];
    let bytes = xml.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let Some(rel_end) = xml[i + 1..].find('>') else {
                break;
            };
            let inner = &xml[i + 1..i + 1 + rel_end];
            i = i + 1 + rel_end + 1;
            if inner.starts_with('?') || inner.starts_with('!') {
                continue;
            }
            if inner.starts_with('/') {
                if stack.len() > 1 {
                    let done = stack.pop().unwrap();
                    stack.last_mut().unwrap().children.push(done);
                }
                continue;
            }
            let self_closing = inner.ends_with('/');
            let body = inner.strip_suffix('/').unwrap_or(inner).trim();
            let tag = body
                .split(|c: char| c.is_whitespace())
                .next()
                .unwrap_or("")
                .to_string();
            if tag.is_empty() {
                continue;
            }
            let node = XmlNode {
                tag,
                text: String::new(),
                children: Vec::new(),
            };
            if self_closing {
                stack.last_mut().unwrap().children.push(node);
            } else {
                stack.push(node);
            }
        } else {
            let end = xml[i..].find('<').map_or(bytes.len(), |off| i + off);
            let decoded = decode_xml_entities(&xml[i..end]);
            stack.last_mut().unwrap().text.push_str(&decoded);
            i = end;
        }
    }
    while stack.len() > 1 {
        let done = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(done);
    }
    stack.pop().unwrap()
}

pub struct Sany {
    pub variables: Vec<String>,
    pub definitions: BTreeMap<String, XmlNode>,
}

const VARIABLE_KIND: &str = "3";
const STATE_LEVEL: i32 = 1;

pub fn read_sany(xml: &str) -> Sany {
    let doc = parse_xml(xml);
    let modules = doc.child("modules");
    let mut symbols: BTreeMap<String, XmlNode> = BTreeMap::new();
    if let Some(ctx) = modules.and_then(|m| m.child("context")) {
        for entry in &ctx.children {
            let uid = entry.child_text("UID").to_string();
            if let Some(second) = entry.children.get(1) {
                symbols.insert(uid, second.clone());
            }
        }
    }
    let root = modules.map_or("", |m| m.child_text("RootModule"));
    let module_node = symbols
        .values()
        .find(|n| n.tag == "ModuleNode" && n.child_text("uniquename") == root)
        .cloned();

    let mut definitions = BTreeMap::new();
    let mut variables: Vec<(u64, String)> = Vec::new();

    if let Some(module) = module_node {
        for r in &module.children {
            if r.tag != "OpDeclNodeRef" && r.tag != "UserDefinedOpKindRef" {
                continue;
            }
            let uid_str = r.child_text("UID");
            if let Some(node) = symbols.get(uid_str) {
                let name = node.child_text("uniquename").to_string();
                definitions.insert(name.clone(), node.clone());
                if node.tag == "OpDeclNode" && node.child_text("kind") == VARIABLE_KIND {
                    let uid = uid_str.parse::<u64>().unwrap_or(0);
                    variables.push((uid, name));
                }
            }
        }
    }
    variables.sort_by_key(|(uid, _)| *uid);
    Sany {
        variables: variables.into_iter().map(|(_, n)| n).collect(),
        definitions,
    }
}

pub fn read_spec(module: String, folder: String, sany: &Sany, checks: Checks) -> Spec {
    Spec {
        module,
        variables: sany.variables.clone(),
        invariants: checks.invariants,
        properties: checks.properties,
        deadlock: checks.deadlock,
        written: checks.written,
        folder,
    }
}

pub fn initial_only_properties(sany: &Sany, spec: &Spec) -> BTreeSet<String> {
    let mut replaced: BTreeMap<String, String> = BTreeMap::new();
    for s in &spec.written {
        if s.key == "CONSTANT" {
            for i in 1..s.tokens.len().saturating_sub(1) {
                if s.tokens[i] == "<-" && is_name(&s.tokens[i + 1]) {
                    replaced.insert(s.tokens[i - 1].clone(), s.tokens[i + 1].clone());
                }
            }
        }
    }
    let mut names = BTreeSet::new();
    for name in &spec.properties {
        let lookup = replaced.get(name).unwrap_or(name);
        if let Some(def) = sany.definitions.get(lookup) {
            if let Ok(lvl) = def.child_text("level").parse::<i32>() {
                if lvl <= STATE_LEVEL {
                    names.insert(name.clone());
                }
            }
        }
    }
    names
}
