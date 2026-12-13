use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tla::backends::cfg::{bound_run, chart_run, config_text};
use crate::tla::backends::plain_text::plain_text;
use crate::tla::frontends::config::read_config;
use crate::tla::frontends::dot::parse_dot;
use crate::tla::frontends::marks::{read_counterexample, read_marks};
use crate::tla::frontends::messages::read_messages;
use crate::tla::frontends::spec::{initial_only_properties, read_checks, read_sany, read_spec};
use crate::tla::frontends::trace::read_trace;
use crate::tla::frontends::verdict::{read_verdict, Break};
use crate::tla::ir::{
    has_section, level, state_rules, CheckResult, CheckStatesSummary, ConfigSection, Lasso,
    Mark, Outcome, Part, Property, Rule, RuleKind, Stop, Trace, Verdict, CHART_STATES,
    RERUN_STATES,
};
use crate::tla::passes::annotate::{add_past, dead_ends, lasso, mark, Finder};
use crate::tla::passes::paths::PathGraph;

pub const PINNED_FLAGS: [&str; 6] = ["-workers", "1", "-fp", "0", "-lncheck", "final"];

struct TlcRunner {
    bin: String,
    prefix: Vec<String>,
    jar: String,
}

struct ChildOutput {
    status: Option<i32>,
    stdout_text: String,
    combined_text: String,
    spawn_error: Option<String>,
}

fn probe_bin(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        None
    }
}

fn find_tlc() -> Result<TlcRunner, String> {
    if let Ok(jar) = std::env::var("TLA2TOOLS") {
        if !jar.is_empty() {
            let java = std::env::var("JAVA")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "java".to_string());
            return Ok(TlcRunner {
                bin: java,
                prefix: Vec::new(),
                jar,
            });
        }
    }

    if let Ok(explicit) = std::env::var("EVERYSTATE") {
        if !explicit.is_empty() {
            if probe_bin(&explicit, &["--version"]).is_some() {
                return Ok(TlcRunner {
                    bin: explicit,
                    prefix: vec!["java".to_string()],
                    jar: "everystate".to_string(),
                });
            }
            return Err(format!("Cannot run EVERYSTATE ({explicit})."));
        }
    }

    if probe_bin("everystate", &["--version"]).is_some() {
        return Ok(TlcRunner {
            bin: "everystate".to_string(),
            prefix: vec!["java".to_string()],
            jar: "everystate".to_string(),
        });
    }

    if let Some(home) = std::env::var_os("HOME") {
        let shim = Path::new(&home).join(".local/share/mise/shims/everystate");
        if shim.exists() {
            let shim_str = shim.to_string_lossy().into_owned();
            if probe_bin(&shim_str, &["--version"]).is_some() {
                return Ok(TlcRunner {
                    bin: shim_str,
                    prefix: vec!["java".to_string()],
                    jar: "everystate".to_string(),
                });
            }
        }
        let direct_install = Path::new(&home)
            .join(".local/share/mise/installs/github-mattzcarey-everystate/latest/everystate");
        if direct_install.exists() {
            let direct_str = direct_install.to_string_lossy().into_owned();
            if probe_bin(&direct_str, &["--version"]).is_some() {
                return Ok(TlcRunner {
                    bin: direct_str,
                    prefix: vec!["java".to_string()],
                    jar: "everystate".to_string(),
                });
            }
        }
    }

    if let Some(found) = probe_bin(
        "mise",
        &["which", "everystate", "--tool", "github:mattzcarey/everystate@latest"],
    ) {
        if !found.is_empty() {
            return Ok(TlcRunner {
                bin: found,
                prefix: vec!["java".to_string()],
                jar: "everystate".to_string(),
            });
        }
    }

    Err("Cannot find everystate on PATH or at ~/.local/share/mise/shims/everystate. Install it globally with `mise use -g github:mattzcarey/everystate` (or set TLA2TOOLS to tla2tools.jar).".to_string())
}

fn exit_class(status: Option<i32>) -> i32 {
    match status {
        Some(0) => 0,
        Some(11 | 12 | 13) => 1,
        _ => 2,
    }
}

fn first_lines(text: &str) -> String {
    let lines: Vec<&str> = text.trim().lines().collect();
    if lines.len() > 40 {
        let mut kept: Vec<String> = lines[..40].iter().map(|s| (*s).to_string()).collect();
        kept.push(format!("... {} more lines", lines.len() - 40));
        kept.join("\n")
    } else {
        lines.join("\n")
    }
}

fn tail_output(r: &ChildOutput) -> String {
    if let Some(ref err) = r.spawn_error {
        return err.clone();
    }
    let msgs = read_messages(&r.combined_text);
    let txt = plain_text(&msgs);
    let lines: Vec<&str> = txt.trim().lines().collect();
    let start = lines.len().saturating_sub(30);
    lines[start..].join("\n")
}

fn stop_of(r: &ChildOutput) -> Stop {
    if r.spawn_error.is_some() {
        return Stop {
            status: r.status,
            message: tail_output(r),
        };
    }
    let msgs = read_messages(&r.combined_text);
    let mut errors = Vec::new();
    for part in msgs {
        if let Part::Message(ref m) = part {
            if m.level == level::ERROR
                || m.level == level::TLCBUG
                || (!errors.is_empty() && m.level == level::STATE)
            {
                errors.push(part);
            }
        }
    }
    if errors.is_empty() {
        Stop {
            status: r.status,
            message: tail_output(r),
        }
    } else {
        Stop {
            status: r.status,
            message: first_lines(&plain_text(&errors)),
        }
    }
}

fn sany_errors(r: &ChildOutput) -> Option<String> {
    if r.spawn_error.is_some() {
        return None;
    }
    let msgs = read_messages(&r.combined_text);
    let text = plain_text(&msgs);
    for marker in [
        "*** Errors",
        "***Errors",
        "*** Abort messages",
        "***Abort messages",
        "*** Parse Error",
        "***Parse Error",
    ] {
        if let Some(at) = text.find(marker) {
            return Some(first_lines(&text[at..]));
        }
    }
    None
}

fn rule_names(rules: &[Rule], kind: RuleKind) -> Vec<String> {
    rules
        .iter()
        .filter(|r| r.kind == kind)
        .map(|r| r.name.clone())
        .collect()
}

fn broken_rule<'a>(rules: &'a [Rule], broke: &Break) -> Option<&'a Rule> {
    match broke {
        Break::Temporal => None,
        Break::Deadlock => rules.iter().find(|r| r.kind == RuleKind::Deadlock),
        Break::Invariant(name) => rules
            .iter()
            .find(|r| r.kind == RuleKind::Invariant && &r.name == name)
            .or_else(|| {
                rules
                    .iter()
                    .find(|r| r.kind == RuleKind::Property && &r.name == name)
            }),
        Break::Property(name) => rules
            .iter()
            .find(|r| r.kind == RuleKind::Property && &r.name == name),
    }
}

fn filter_marks(marks: Vec<Mark>, broken_set: &BTreeSet<String>) -> Vec<Mark> {
    marks
        .into_iter()
        .filter_map(|m| {
            let kept: Vec<String> = m
                .broken
                .into_iter()
                .filter(|name| broken_set.contains(name))
                .collect();
            (!kept.is_empty()).then_some(Mark {
                values: m.values,
                broken: kept,
            })
        })
        .collect()
}

fn random_hex_tag() -> String {
    let mut buf = [0u8; 16];
    if let Ok(mut f) = File::open("/dev/urandom") {
        if f.read_exact(&mut buf).is_ok() {
            let mut s = String::from("chart-");
            for b in buf {
                s.push_str(&format!("{b:02x}"));
            }
            return s;
        }
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let pid = std::process::id();
    format!("chart-{nanos:032x}{pid:08x}")
}

fn run_java(
    tlc: &TlcRunner,
    dir: &Path,
    folder: &str,
    name: &str,
    main_class: &str,
    args: &[String],
    jvm: &[&str],
) -> ChildOutput {
    let tmp = dir.join(format!("tmp-{name}"));
    if let Err(e) = fs::create_dir_all(&tmp) {
        return ChildOutput {
            status: None,
            stdout_text: String::new(),
            combined_text: String::new(),
            spawn_error: Some(format!("Failed creating temp dir {}: {e}", tmp.display())),
        };
    }

    let mut cmd = Command::new(&tlc.bin);
    cmd.current_dir(dir);
    for p in &tlc.prefix {
        cmd.arg(p);
    }
    cmd.arg(format!("-Djava.io.tmpdir={}", tmp.display()));
    cmd.arg(format!("-DTLA-Library={folder}"));
    cmd.arg("-Dstdout.encoding=UTF-8");
    cmd.arg("-Dstderr.encoding=UTF-8");
    for j in jvm {
        cmd.arg(j);
    }
    cmd.arg("-cp");
    cmd.arg(&tlc.jar);
    cmd.arg(main_class);
    for a in args {
        cmd.arg(a);
    }
    if cfg!(not(target_os = "macos")) {
        cmd.env("LC_ALL", "C.UTF-8");
    }
    cmd.stdin(Stdio::null());

    match cmd.output() {
        Ok(out) => {
            let stdout_text = String::from_utf8_lossy(&out.stdout).into_owned();
            let stderr_text = String::from_utf8_lossy(&out.stderr).into_owned();
            let combined_text = if stderr_text.is_empty() {
                stdout_text.clone()
            } else if stdout_text.is_empty() {
                stderr_text
            } else if stdout_text.ends_with('\n') {
                format!("{stdout_text}{stderr_text}")
            } else {
                format!("{stdout_text}\n{stderr_text}")
            };
            ChildOutput {
                status: out.status.code(),
                stdout_text,
                combined_text,
                spawn_error: None,
            }
        }
        Err(e) => ChildOutput {
            status: None,
            stdout_text: String::new(),
            combined_text: String::new(),
            spawn_error: Some(e.to_string()),
        },
    }
}

fn write_cfg(
    dir: &Path,
    name: &str,
    sections: &[ConfigSection],
    extra: &[String],
) -> Result<Vec<String>, String> {
    let cfg_path = dir.join(format!("{name}.cfg"));
    fs::write(&cfg_path, config_text(sections, extra))
        .map_err(|e| format!("Failed writing {}: {e}", cfg_path.display()))?;
    let meta_path = dir.join(format!("meta-{name}"));
    Ok(vec![
        "-metadir".to_string(),
        meta_path.to_string_lossy().into_owned(),
        "-config".to_string(),
        cfg_path.to_string_lossy().into_owned(),
    ])
}

pub fn check(spec_file: &str, config_file: &str, work_dir: &Path) -> Result<CheckResult, String> {
    let cfg_text = fs::read_to_string(config_file)
        .map_err(|e| format!("Cannot read TLC config {config_file}: {e}"))?;
    let cfg = read_config(config_file, &cfg_text)?;
    let checks = read_checks(config_file, &cfg)?;

    let abs_spec = fs::canonicalize(spec_file)
        .unwrap_or_else(|_| PathBuf::from(spec_file));
    let folder = abs_spec
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".to_string());

    fs::create_dir_all(work_dir)
        .map_err(|e| format!("Failed creating TLC work dir {}: {e}", work_dir.display()))?;
    let tlc = find_tlc()?;

    let abs_spec_str = abs_spec.to_string_lossy().into_owned();
    let xml = run_java(
        &tlc,
        work_dir,
        &folder,
        "sany",
        "tla2sany.xml.XMLExporter",
        &["-o".to_string(), "-I".to_string(), folder.clone(), abs_spec_str.clone()],
        &["-XX:TieredStopAtLevel=1"],
    );
    if xml.status != Some(0) {
        let err_detail = if xml.spawn_error.is_none() {
            let sany_run = run_java(
                &tlc,
                work_dir,
                &folder,
                "sany-errors",
                "tla2sany.SANY",
                std::slice::from_ref(&abs_spec_str),
                &["-XX:TieredStopAtLevel=1"],
            );
            sany_errors(&sany_run)
        } else {
            None
        }
        .unwrap_or_else(|| tail_output(&xml));
        let exit_s = xml
            .status
            .map_or_else(|| "null".to_string(), |s| s.to_string());
        return Err(format!(
            "SANY could not read {spec_file} (exit {exit_s}):\n{err_detail}"
        ));
    }

    let sany = read_sany(&xml.stdout_text);
    let module = Path::new(spec_file)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Spec")
        .to_string();
    let spec = read_spec(module, folder.clone(), &sany, checks);
    let rules = state_rules(&spec);
    let mut all = rules.clone();
    for name in &spec.properties {
        all.push(Rule {
            kind: RuleKind::Property,
            name: name.clone(),
        });
    }

    let bound_path = work_dir.join("ChartBound.tla");
    fs::write(&bound_path, bound_run(&spec.module))
        .map_err(|e| format!("Failed writing {}: {e}", bound_path.display()))?;

    let mut verdicts: BTreeMap<String, Verdict> = BTreeMap::new();
    let mut groups: Vec<Vec<Rule>> = vec![all.clone()];
    let mut first_output: Option<ChildOutput> = None;
    let mut stop: Option<Stop> = None;
    let mut states_summary = CheckStatesSummary {
        distinct: 0,
        initial: 0,
        complete: false,
        cut: false,
    };

    let mut run_idx = 1usize;
    while !groups.is_empty() {
        let group: Vec<Rule> = groups[0]
            .iter()
            .filter(|r| !verdicts.contains_key(&r.key()))
            .cloned()
            .collect();
        if first_output.is_some() && group.is_empty() {
            groups.remove(0);
            continue;
        }
        let name = format!("verdict-{run_idx}");
        run_idx += 1;
        let mut extra = Vec::new();
        let invariants = rule_names(&group, RuleKind::Invariant);
        let properties = rule_names(&group, RuleKind::Property);
        if !invariants.is_empty() {
            extra.push(format!("INVARIANT {}", invariants.join(" ")));
        }
        if !properties.is_empty() {
            extra.push(format!("PROPERTY {}", properties.join(" ")));
        }
        let bounded = first_output.is_some() && !states_summary.complete;
        if bounded {
            extra.push("CONSTRAINT ChartBound".to_string());
        }
        let mut tlc_args = vec!["-tool".to_string()];
        for f in PINNED_FLAGS {
            tlc_args.push(f.to_string());
        }
        if rule_names(&group, RuleKind::Deadlock).is_empty() {
            tlc_args.push("-deadlock".to_string());
        }
        tlc_args.extend(write_cfg(work_dir, &name, &spec.written, &extra)?);
        tlc_args.push(if bounded {
            "ChartBound".to_string()
        } else {
            spec.module.clone()
        });

        let r = run_java(&tlc, work_dir, &folder, &name, "tlc2.TLC", &tlc_args, &[]);
        let msgs = read_messages(&r.combined_text);
        let verdict = read_verdict(&msgs);
        states_summary.distinct = states_summary.distinct.max(verdict.distinct);
        states_summary.initial = states_summary.initial.max(verdict.initial);
        let cut = bounded && verdict.distinct >= RERUN_STATES;
        let ec = exit_class(r.status);

        if ec == 2 {
            stop = Some(stop_of(&r));
            if first_output.is_none() {
                first_output = Some(r);
            }
            break;
        }

        if let Some(rule) = verdict
            .broke
            .as_ref()
            .and_then(|b| broken_rule(&group, b))
            .cloned()
        {
            verdicts.insert(
                rule.key(),
                Verdict {
                    rule,
                    outcome: Outcome::Broken,
                    messages: Some(msgs),
                },
            );
            if first_output.is_none() {
                first_output = Some(r);
            }
        } else if cut
            && (r.status == Some(0) || matches!(verdict.broke, Some(Break::Temporal)))
        {
            states_summary.cut = true;
            for rule in &group {
                verdicts.insert(
                    rule.key(),
                    Verdict {
                        rule: rule.clone(),
                        outcome: Outcome::NotChecked,
                        messages: None,
                    },
                );
            }
            if first_output.is_none() {
                first_output = Some(r);
            }
        } else if r.status == Some(0) {
            states_summary.complete = true;
            for rule in &group {
                verdicts.insert(
                    rule.key(),
                    Verdict {
                        rule: rule.clone(),
                        outcome: Outcome::Holds,
                        messages: Some(msgs.clone()),
                    },
                );
            }
            if first_output.is_none() {
                first_output = Some(r);
            }
        } else if verdict.broke.is_some() && !properties.is_empty() {
            if matches!(verdict.broke, Some(Break::Temporal)) {
                states_summary.complete = true;
                for rule in &group {
                    if rule.kind != RuleKind::Property {
                        verdicts.insert(
                            rule.key(),
                            Verdict {
                                rule: rule.clone(),
                                outcome: Outcome::Holds,
                                messages: Some(msgs.clone()),
                            },
                        );
                    }
                }
            }
            let mut pending: Vec<Vec<Rule>> = Vec::new();
            let mut rest: Vec<Rule> = Vec::new();
            for rule in &group {
                if rule.kind == RuleKind::Property {
                    pending.push(vec![rule.clone()]);
                } else if !verdicts.contains_key(&rule.key()) {
                    rest.push(rule.clone());
                }
            }
            if pending.len() == 1 {
                let single = pending.into_iter().next().unwrap().into_iter().next().unwrap();
                verdicts.insert(
                    single.key(),
                    Verdict {
                        rule: single,
                        outcome: Outcome::Broken,
                        messages: Some(msgs),
                    },
                );
                if first_output.is_none() {
                    first_output = Some(r);
                }
            } else {
                if first_output.is_none() {
                    first_output = Some(r);
                }
                let mut replacement = Vec::with_capacity(1 + pending.len());
                replacement.push(rest);
                replacement.extend(pending);
                groups.splice(0..1, replacement);
            }
        } else {
            let status_s = r
                .status
                .map_or_else(|| "null".to_string(), |s| s.to_string());
            return Err(format!(
                "TLC exited {status_s} on {spec_file}, but its output names no rule that broke:\n{}",
                tail_output(&r)
            ));
        }
    }

    for rule in &all {
        verdicts.entry(rule.key()).or_insert_with(|| Verdict {
            rule: rule.clone(),
            outcome: Outcome::NotChecked,
            messages: None,
        });
    }

    let first = first_output.ok_or_else(|| format!("TLC produced no output on {spec_file}."))?;
    let exit = exit_class(first.status);
    if exit == 2 {
        let status_s = first
            .status
            .map_or_else(|| "null".to_string(), |s| s.to_string());
        return Err(format!(
            "TLC could not check {spec_file} (exit {status_s}):\n{}",
            stop_of(&first).message
        ));
    }

    let first_messages = read_messages(&first.combined_text);
    let initial_only = initial_only_properties(&sany, &spec);

    let checked_rules: Vec<Verdict> = rules
        .iter()
        .map(|r| verdicts.get(&r.key()).unwrap().clone())
        .collect();

    if states_summary.distinct <= CHART_STATES {
        let tag = random_hex_tag();
        let chart_run_path = work_dir.join("ChartRun.tla");
        fs::write(&chart_run_path, chart_run(&spec, &tag))
            .map_err(|e| format!("Failed writing {}: {e}", chart_run_path.display()))?;

        let mut draw_args = vec!["-tool".to_string()];
        for f in PINNED_FLAGS {
            draw_args.push(f.to_string());
        }
        draw_args.push("-deadlock".to_string());
        draw_args.extend(write_cfg(
            work_dir,
            "ChartRun",
            &spec.written,
            &[
                "INVARIANT ChartMark".to_string(),
                "CONSTRAINT ChartBudget".to_string(),
            ],
        )?);
        let graph_base = work_dir.join("graph");
        draw_args.push("-dump".to_string());
        draw_args.push("dot,actionlabels".to_string());
        draw_args.push(graph_base.to_string_lossy().into_owned());
        draw_args.push("ChartRun".to_string());

        let drawn = run_java(
            &tlc,
            work_dir,
            &folder,
            "ChartRun",
            "tlc2.TLC",
            &draw_args,
            &[],
        );
        let dot_file = work_dir.join("graph.dot");
        if !dot_file.exists() {
            let status_s = drawn
                .status
                .map_or_else(|| "null".to_string(), |s| s.to_string());
            return Err(format!(
                "TLC could not check {spec_file} (exit {status_s}):\n{}",
                stop_of(&drawn).message
            ));
        }

        let drawn_msgs = read_messages(&drawn.combined_text);
        let drawn_verdict = read_verdict(&drawn_msgs);
        if drawn_verdict.distinct <= CHART_STATES {
            let dot_text = fs::read_to_string(&dot_file)
                .map_err(|e| format!("Failed reading {}: {e}", dot_file.display()))?;
            let mut graph = parse_dot(&dot_text)?;
            let mut finder = Finder::new(&spec.variables);
            let drawing = (drawn.status != Some(0)).then_some(drawn.status);

            let mut broken_invs = BTreeSet::new();
            for v in verdicts.values() {
                if v.rule.kind == RuleKind::Invariant && v.outcome == Outcome::Broken {
                    broken_invs.insert(v.rule.name.clone());
                }
            }
            let stdout_msgs = read_messages(&drawn.stdout_text);
            let marks = filter_marks(read_marks(&stdout_msgs, &tag)?, &broken_invs);
            let past = mark(&mut graph, &marks, &spec.variables, &rules, &mut finder)?;
            let excludes = has_section(&spec, &["ACTION_CONSTRAINT"]);

            for rule in &rules {
                let v = verdicts.get(&rule.key()).unwrap();
                if rule.kind == RuleKind::Deadlock
                    && v.outcome == Outcome::Broken
                    && drawing.is_none()
                    && !has_section(&spec, &["CONSTRAINT", "ACTION_CONSTRAINT"])
                {
                    dead_ends(&mut graph, rule);
                }
                if v.outcome != Outcome::Broken {
                    continue;
                }
                let Some(ref msgs) = v.messages else {
                    continue;
                };
                let counterexample = read_counterexample(msgs)?;
                let has_lasso = if drawing.is_some() {
                    let tr = Trace {
                        seq: counterexample
                            .iter()
                            .map(|ts| crate::tla::ir::TraceEntry {
                                action: ts.action.clone(),
                                vars: Some(ts.vars.clone()),
                            })
                            .collect(),
                        loop_idx: None,
                    };
                    lasso(&graph, &tr, &spec.variables, &mut finder)?.is_some()
                } else {
                    true
                };
                if has_lasso {
                    add_past(
                        &mut graph,
                        &counterexample,
                        &spec.variables,
                        rule,
                        &past,
                        excludes,
                        &mut finder,
                    )?;
                }
            }

            let mut properties = Vec::new();
            for rule in &all {
                if rule.kind != RuleKind::Property {
                    continue;
                }
                let v = verdicts.get(&rule.key()).unwrap();
                let bug = if v.outcome == Outcome::Broken {
                    if let Some(ref msgs) = v.messages {
                        let tr = read_trace(msgs)?;
                        lasso(&graph, &tr, &spec.variables, &mut finder)?
                    } else {
                        None
                    }
                } else {
                    None
                };
                properties.push(Property {
                    rule: v.rule.clone(),
                    outcome: v.outcome,
                    messages: v.messages.clone(),
                    bug,
                    initial_only: initial_only.contains(&rule.name),
                });
            }

            return Ok(CheckResult {
                spec,
                graph,
                paths: None,
                rules: checked_rules,
                properties,
                exit,
                stop,
                drawing,
                states: states_summary,
                messages: first_messages,
            });
        }
    }

    let mut path_graph = PathGraph::new(spec.variables.clone());
    let mut paths = Vec::new();
    for rule in &rules {
        let v = verdicts.get(&rule.key()).unwrap();
        if v.outcome == Outcome::Broken {
            if let Some(ref msgs) = v.messages {
                let ce = read_counterexample(msgs)?;
                paths.push(path_graph.bug(rule.clone(), &ce)?);
            }
        }
    }
    let mut properties = Vec::new();
    for rule in &all {
        if rule.kind != RuleKind::Property {
            continue;
        }
        let v = verdicts.get(&rule.key()).unwrap();
        let bug: Option<Lasso> = if v.outcome == Outcome::Broken {
            if let Some(ref msgs) = v.messages {
                let tr = read_trace(msgs)?;
                path_graph.lasso(&tr)?
            } else {
                None
            }
        } else {
            None
        };
        properties.push(Property {
            rule: v.rule.clone(),
            outcome: v.outcome,
            messages: v.messages.clone(),
            bug,
            initial_only: initial_only.contains(&rule.name),
        });
    }

    Ok(CheckResult {
        spec,
        graph: path_graph.graph,
        paths: Some(paths),
        rules: checked_rules,
        properties,
        exit,
        stop,
        drawing: None,
        states: states_summary,
        messages: first_messages,
    })
}
