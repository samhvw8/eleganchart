use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process;

use eleganchart_core::{
    builtin_presets, builtin_profile, builtin_profile_names, edge_style_guides, layout_guides,
    motion_guides, parse_json_input, parse_mermaid_any, parse_theme_profile_json,
    render_editorial_excalidraw, render_editorial_html, render_editorial_svg,
    resolve_render_options, Direction, EditorialMetric, EditorialPage, MermaidParseOptions,
    ParsedJsonInput, ParsedMermaidDiagram, ProfileSpec, RenderOptions,
};

const VERSION: &str = "0.1.0";

fn usage() -> String {
    let preset_names: Vec<String> = builtin_presets().into_iter().map(|p| p.name).collect();
    let profile_names = builtin_profile_names().join(", ");
    format!(
        "eleganchart {VERSION} — editorial SVG & interactive HTML diagram engine

Usage:
  eleganchart render <file|-> [options]     Auto-detect input format (.mmd or .json)
  eleganchart mermaid <file|-> [options]    Render Mermaid (stateDiagram-v2, flowchart LR|TD)
  eleganchart json <file|-> [options]       Render typed IR JSON (section or page)
  eleganchart presets [--json]              List built-in presets, profiles, layout/edge guides & targets

Render options:
  --from <auto|mermaid|json>   Input format override (default: auto)
  --format <svg|html|excalidraw> Output format (default: svg)
  --preset <name>              Built-in preset ({})
  --layout <mode>              Placement mode: flow (default), bands, columns, atlas, organic, or auto
  --edge-style <style>         Edge elbow style: rounded (default), sharp (90deg corners), curved (bezier splines)
  --motion <off|hover|flow>    SVG-only interaction/motion: off (default), hover (CSS path trace), flow (hover + dash flow)
  --target <audience>          Medium: auto, report, slides, doc, print, wide, dark
  --density <mode>             Layout spacing: compact, balanced (default), spacious
  --theme <auto|light|dark>    Color scheme (default: auto, or preset default)
  --profile <name|file.json>   Built-in ({profile_names}) or custom JSON profile
  --direction <LR|TD>          Layout direction override
  --title <text>               Diagram or HTML title override
  --out <file>                 Write output to file instead of stdout

Other:
  -h, --help                   Show help
  -v, --version                Print version",
        preset_names.join(", ")
    )
}

#[derive(Default)]
struct RenderCliArgs {
    source: Option<String>,
    from: Option<String>,
    format: Option<String>,
    preset: Option<String>,
    layout: Option<String>,
    edge_style: Option<String>,
    motion: Option<String>,
    target: Option<String>,
    density: Option<String>,
    theme: Option<String>,
    profile: Option<String>,
    direction: Option<String>,
    title: Option<String>,
    out: Option<String>,
    help: bool,
}

fn parse_render_cli_args(args: &[String]) -> Result<RenderCliArgs, String> {
    let mut out = RenderCliArgs::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "-h" || arg == "--help" {
            out.help = true;
            return Ok(out);
        }
        if arg == "--" {
            i += 1;
            while i < args.len() {
                if out.source.is_none() {
                    out.source = Some(args[i].clone());
                } else {
                    return Err(format!("Unexpected positional argument \"{}\".", args[i]));
                }
                i += 1;
            }
            break;
        }
        if let Some(rest) = arg.strip_prefix("--") {
            let (flag, inline_val) = match rest.split_once('=') {
                Some((k, v)) => (k, Some(v.to_string())),
                None => (rest, None),
            };
            let take_val = |i: &mut usize| -> Result<String, String> {
                if let Some(v) = inline_val.clone() {
                    Ok(v)
                } else if *i + 1 < args.len() {
                    *i += 1;
                    Ok(args[*i].clone())
                } else {
                    Err(format!("Missing value for flag --{flag}."))
                }
            };
            match flag {
                "from" => out.from = Some(take_val(&mut i)?),
                "format" => out.format = Some(take_val(&mut i)?),
                "preset" => out.preset = Some(take_val(&mut i)?),
                "layout" => out.layout = Some(take_val(&mut i)?),
                "edge-style" => out.edge_style = Some(take_val(&mut i)?),
                "motion" => out.motion = Some(take_val(&mut i)?),
                "target" => out.target = Some(take_val(&mut i)?),
                "density" => out.density = Some(take_val(&mut i)?),
                "theme" => out.theme = Some(take_val(&mut i)?),
                "profile" => out.profile = Some(take_val(&mut i)?),
                "direction" => out.direction = Some(take_val(&mut i)?),
                "title" => out.title = Some(take_val(&mut i)?),
                "out" => out.out = Some(take_val(&mut i)?),
                other => return Err(format!("Unknown option \"--{other}\".")),
            }
            i += 1;
            continue;
        }
        if arg == "-o" {
            if i + 1 >= args.len() {
                return Err("Missing value for flag -o.".to_string());
            }
            i += 1;
            out.out = Some(args[i].clone());
            i += 1;
            continue;
        }
        if let Some(val) = arg.strip_prefix("-o=") {
            out.out = Some(val.to_string());
            i += 1;
            continue;
        }
        if arg.starts_with('-') && arg != "-" {
            return Err(format!("Unknown option \"{arg}\"."));
        }
        if out.source.is_none() {
            out.source = Some(arg.clone());
        } else {
            return Err(format!("Unexpected positional argument \"{arg}\"."));
        }
        i += 1;
    }
    Ok(out)
}

fn read_input(source: &str) -> Result<String, String> {
    if source == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("Failed reading stdin: {e}"))?;
        return Ok(buf);
    }
    let path = Path::new(source);
    if !path.exists() {
        return Err(format!("Input file not found: {source}"));
    }
    fs::read_to_string(path).map_err(|e| format!("Failed reading {source}: {e}"))
}

fn detect_format(source: &str, content: &str, explicit: &str) -> Result<&'static str, String> {
    if explicit == "mermaid" {
        return Ok("mermaid");
    }
    if explicit == "json" {
        return Ok("json");
    }
    if explicit != "auto" {
        return Err(format!(
            "Unsupported --from \"{explicit}\". Use auto, mermaid, or json."
        ));
    }
    if source != "-" {
        if let Some(ext) = Path::new(source).extension().and_then(|s| s.to_str()) {
            let ext_l = ext.to_ascii_lowercase();
            if ext_l == "json" {
                return Ok("json");
            }
            if ext_l == "mmd" || ext_l == "mermaid" || ext_l == "md" {
                return Ok("mermaid");
            }
        }
    }
    let trimmed = content.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        Ok("json")
    } else {
        Ok("mermaid")
    }
}

fn resolve_cli_profile(spec: Option<&str>) -> Result<Option<ProfileSpec>, String> {
    let Some(raw) = spec else {
        return Ok(None);
    };
    let key = raw.trim();
    if key.is_empty() || key == "default" || builtin_profile(key).is_some() {
        return Ok(Some(ProfileSpec::Name(key.to_string())));
    }
    let looks_like_path =
        key.ends_with(".json") || key.contains('/') || key.contains('\\');
    let p = Path::new(key);
    if !looks_like_path || !p.exists() {
        return Ok(Some(ProfileSpec::Name(key.to_string())));
    }
    let abs = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let abs_str = abs.to_string_lossy();
    let content = fs::read_to_string(&abs)
        .map_err(|e| format!("Failed reading profile \"{abs_str}\": {e}"))?;
    let parsed = parse_theme_profile_json(&content, &abs_str)?;
    Ok(Some(ProfileSpec::Profile(parsed)))
}

fn write_out(output: &str, out_file: Option<&str>) -> Result<(), String> {
    if let Some(file) = out_file {
        let out_path = Path::new(file);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating directory {}: {e}", parent.display()))?;
            }
        }
        fs::write(out_path, format!("{output}\n"))
            .map_err(|e| format!("Failed writing {file}: {e}"))?;
        eprintln!("Wrote {file}");
    } else {
        let mut stdout = io::stdout().lock();
        stdout
            .write_all(output.as_bytes())
            .and_then(|_| stdout.write_all(b"\n"))
            .map_err(|e| format!("Failed writing stdout: {e}"))?;
    }
    Ok(())
}

fn run_presets(rest: &[String]) -> Result<i32, String> {
    let json_flag = rest.iter().any(|a| a == "--json");
    let presets = builtin_presets();
    let profiles = builtin_profile_names();
    if json_flag {
        let layout_guides_json: Vec<Vec<&str>> = layout_guides()
            .into_iter()
            .map(|(a, b, c)| vec![a, b, c])
            .collect();
        let edge_guides_json: Vec<Vec<&str>> = edge_style_guides()
            .into_iter()
            .map(|(a, b, c)| vec![a, b, c])
            .collect();
        let motion_guides_json: Vec<Vec<&str>> = motion_guides()
            .into_iter()
            .map(|(a, b, c)| vec![a, b, c])
            .collect();
        let presets_json: Vec<serde_json::Value> = presets
            .into_iter()
            .map(|p| {
                serde_json::json!({
                    "name": p.name,
                    "description": p.description,
                    "bestFor": p.best_for,
                    "profile": p.profile,
                    "theme": p.theme,
                    "density": p.density,
                    "layout": p.layout.map(|l| l.as_str()).unwrap_or("flow"),
                    "edgeStyle": p.edge_style.map(|e| e.as_str()).unwrap_or("rounded"),
                    "motion": p.motion.map(|m| m.as_str()).unwrap_or("off"),
                })
            })
            .collect();
        let payload = serde_json::json!({
            "presets": presets_json,
            "profiles": profiles,
            "densities": ["compact", "balanced", "spacious"],
            "layouts": ["auto", "flow", "bands", "columns", "atlas", "organic"],
            "layoutGuides": layout_guides_json,
            "edgeStyles": ["rounded", "sharp", "curved"],
            "edgeStyleGuides": edge_guides_json,
            "motions": ["off", "hover", "flow"],
            "motionGuides": motion_guides_json,
            "targets": ["auto", "report", "slides", "doc", "print", "wide", "dark"],
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?
        );
    } else {
        println!("Built-in presets (use with --preset <name>):");
        for p in presets {
            let l = p.layout.map(|x| x.as_str()).unwrap_or("flow");
            let e = p.edge_style.map(|x| x.as_str()).unwrap_or("rounded");
            let m = p.motion.map(|x| x.as_str()).unwrap_or("off");
            println!(
                "  {:<13} {:<15} {:<6} {:<9} {:<8} {:<8} {:<6} {}",
                p.name,
                p.profile,
                p.theme.as_str(),
                p.density.as_str(),
                l,
                e,
                m,
                p.best_for
            );
        }
        println!("\nProfiles (--profile): {}", profiles.join(", "));
        println!("Densities (--density): compact, balanced, spacious");
        println!("Layouts (--layout): auto, flow, bands, columns, atlas, organic");
        println!("Edge styles (--edge-style): rounded, sharp, curved");
        println!("Motion modes (--motion, SVG only): off, hover, flow");
        println!("Targets (--target): auto, report, slides, doc, print, wide, dark");
    }
    Ok(0)
}

fn run_render(forced_from: &str, rest: &[String]) -> Result<i32, String> {
    let args = parse_render_cli_args(rest)?;
    if args.help {
        println!("{}", usage());
        return Ok(0);
    }
    let source = args.source.ok_or_else(|| {
        "Missing input path (or pass '-' to read stdin). Run with --help for usage.".to_string()
    })?;
    let format = args.format.as_deref().unwrap_or("svg");
    if format != "svg" && format != "html" && format != "excalidraw" {
        return Err(format!(
            "Unsupported --format \"{format}\". Use svg, html, or excalidraw."
        ));
    }

    let profile_spec = resolve_cli_profile(args.profile.as_deref())?;
    let render_options = RenderOptions {
        preset: args.preset,
        layout: args.layout,
        edge_style: args.edge_style,
        motion: args.motion,
        target: args.target,
        theme: args.theme,
        profile: profile_spec,
        density: args.density,
    };
    let resolved = resolve_render_options(Some(&render_options))?;

    let dir_override = match args.direction.as_deref() {
        Some(raw_d) => match raw_d.to_ascii_uppercase().as_str() {
            "LR" => Some(Direction::LR),
            "TD" => Some(Direction::TD),
            _ => {
                return Err(format!(
                    "Unsupported --direction \"{raw_d}\". Use LR or TD."
                ));
            }
        },
        None => None,
    };

    let raw = read_input(&source)?;
    let explicit_from = if forced_from == "auto" {
        args.from.as_deref().unwrap_or("auto")
    } else {
        forced_from
    };
    let fmt = detect_format(&source, &raw, explicit_from)?;
    let source_label = if source == "-" {
        "stdin".to_string()
    } else {
        Path::new(&source)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&source)
            .to_string()
    };

    let final_opts = RenderOptions {
        theme: Some(resolved.theme.as_str().to_string()),
        profile: resolved.profile.clone().map(ProfileSpec::Profile),
        density: Some(resolved.density.as_str().to_string()),
        layout: if resolved.layout_explicit {
            Some(resolved.layout.as_str().to_string())
        } else if resolved.layout_auto {
            Some("auto".to_string())
        } else {
            None
        },
        edge_style: Some(resolved.edge_style.as_str().to_string()),
        motion: Some(resolved.motion.as_str().to_string()),
        target: None,
        preset: None,
    };
    let profile_name = resolved
        .profile
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "default".to_string());
    let layout_str = resolved.layout.as_str().to_string();

    let output = if fmt == "mermaid" {
        let parse_opts = MermaidParseOptions {
            direction: dir_override,
            title: args.title.clone(),
        };
        let ParsedMermaidDiagram::Graph(section) = parse_mermaid_any(&raw, Some(&parse_opts))?;
        if format == "svg" {
            render_editorial_svg(&[section.clone()], &section.id, Some(&final_opts))?.svg
        } else if format == "excalidraw" {
            render_editorial_excalidraw(&[section.clone()], &section.id, Some(&final_opts))?
        } else {
            let page = EditorialPage {
                title: section
                    .title
                    .clone()
                    .unwrap_or_else(|| "Editorial Diagram".to_string()),
                eyebrow: "ELEGANCHART · MERMAID".to_string(),
                subtitle: section.subtitle.clone().unwrap_or_default(),
                metrics: vec![
                    EditorialMetric {
                        label: "Nodes".to_string(),
                        value: section.nodes.len().to_string(),
                        note: None,
                        focal: None,
                    },
                    EditorialMetric {
                        label: "Edges".to_string(),
                        value: section.edges.len().to_string(),
                        note: None,
                        focal: None,
                    },
                    EditorialMetric {
                        label: "Layout".to_string(),
                        value: format!("{:?} / {layout_str}", section.direction),
                        note: None,
                        focal: None,
                    },
                ],
                sections: vec![section],
                cards_heading: None,
                cards_meta: None,
                cards: None,
                ledger_heading: None,
                ledger_meta: None,
                ledger: None,
                notes_heading: None,
                notes: None,
                transitions_heading: None,
                footer_left: format!("Source: {source_label}"),
                footer_right: format!("Profile: {profile_name}"),
            };
            render_editorial_html(&page, Some(&final_opts))?
        }
    } else {
        match parse_json_input(&raw)? {
            ParsedJsonInput::Section(mut section) => {
                if let Some(d) = dir_override {
                    section.direction = d;
                }
                if let Some(t) = args.title.clone() {
                    section.title = Some(t);
                }
                if format == "svg" {
                    render_editorial_svg(&[section.clone()], &section.id, Some(&final_opts))?.svg
                } else if format == "excalidraw" {
                    render_editorial_excalidraw(&[section.clone()], &section.id, Some(&final_opts))?
                } else {
                    let sub = section.subtitle.clone().unwrap_or_else(|| {
                        format!(
                            "{} nodes · {} edges",
                            section.nodes.len(),
                            section.edges.len()
                        )
                    });
                    let page = EditorialPage {
                        title: section
                            .title
                            .clone()
                            .unwrap_or_else(|| "Editorial Diagram".to_string()),
                        eyebrow: "ELEGANCHART · JSON IR".to_string(),
                        subtitle: sub,
                        metrics: vec![
                            EditorialMetric {
                                label: "Nodes".to_string(),
                                value: section.nodes.len().to_string(),
                                note: None,
                                focal: None,
                            },
                            EditorialMetric {
                                label: "Edges".to_string(),
                                value: section.edges.len().to_string(),
                                note: None,
                                focal: None,
                            },
                            EditorialMetric {
                                label: "Layout".to_string(),
                                value: format!("{:?} / {layout_str}", section.direction),
                                note: None,
                                focal: None,
                            },
                        ],
                        sections: vec![section],
                        cards_heading: None,
                        cards_meta: None,
                        cards: None,
                        ledger_heading: None,
                        ledger_meta: None,
                        ledger: None,
                        notes_heading: None,
                        notes: None,
                        transitions_heading: None,
                        footer_left: format!("Source: {source_label}"),
                        footer_right: format!("Profile: {profile_name}"),
                    };
                    render_editorial_html(&page, Some(&final_opts))?
                }
            }
            ParsedJsonInput::Page(mut page) => {
                if let Some(t) = args.title.clone() {
                    page.title = t;
                }
                if let Some(d) = dir_override {
                    for sec in &mut page.sections {
                        sec.direction = d;
                    }
                }
                if format == "svg" {
                    render_editorial_svg(&page.sections, "eleganchart", Some(&final_opts))?.svg
                } else if format == "excalidraw" {
                    render_editorial_excalidraw(&page.sections, "eleganchart", Some(&final_opts))?
                } else {
                    render_editorial_html(&page, Some(&final_opts))?
                }
            }
        }
    };

    write_out(&output, args.out.as_deref())?;
    Ok(0)
}

fn dispatch() -> Result<i32, String> {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() || argv[0] == "-h" || argv[0] == "--help" {
        println!("{}", usage());
        return Ok(0);
    }
    if argv[0] == "-v" || argv[0] == "--version" {
        println!("{VERSION}");
        return Ok(0);
    }
    let cmd = argv[0].as_str();
    let rest = &argv[1..];
    match cmd {
        "presets" => run_presets(rest),
        "render" => run_render("auto", rest),
        "mermaid" => run_render("mermaid", rest),
        "json" => run_render("json", rest),
        _ if cmd == "-"
            || cmd.ends_with(".mmd")
            || cmd.ends_with(".mermaid")
            || cmd.ends_with(".json") =>
        {
            run_render("auto", &argv)
        }
        _ => {
            eprintln!("Unknown subcommand \"{cmd}\".\n\n{}", usage());
            Ok(2)
        }
    }
}

fn main() {
    match dispatch() {
        Ok(code) => process::exit(code),
        Err(err) => {
            eprintln!("{err}");
            process::exit(2);
        }
    }
}
