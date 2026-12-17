use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process;

use eleganchart_core::{
    builtin_presets, builtin_profile, builtin_profile_names, parse_from_format,
    parse_output_format, parse_theme_profile_json, resolve_render_options, DiagramDocument,
    Direction, MermaidParseOptions, OutputFormat, ProfileSpec, RecommendOptions, RenderOptions,
};
use eleganchart_formal::{run_lean_command, run_tla_command, LeanCommandArgs, TlaCommandArgs};

mod png;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn usage() -> String {
    let preset_names: Vec<&str> = builtin_presets().into_iter().map(|p| p.name).collect();
    let profile_names = builtin_profile_names().join(", ");
    format!(
        "eleganchart {VERSION} — editorial SVG & interactive HTML diagram engine

Usage:
  eleganchart render <file|-> [options]     Auto-detect input (.mmd, .json, .dot, .d2, .puml, .excalidraw)
  eleganchart mermaid <file|-> [options]    Render Mermaid / DSL diagram (29 families)
  eleganchart json <file|-> [options]       Render typed IR JSON (29 families)
  eleganchart formats [name] [--json]       List supported formats & print starter example for [name]
  eleganchart recommend <file|-> [options]  Score & rank layout/style variants with dimensions & CLI flags
  eleganchart compare <file|-> [options]    Generate self-contained interactive HTML variant picker
  eleganchart tla <Spec.tla> [options]      Check TLA+ spec with everystate & draw statechart
  eleganchart lean <File.lean> <THM>        Audit Lean 4 theorem & draw proof tree
  eleganchart presets [--json]              List built-in presets, profiles, layout/edge guides & targets

Supported Formats:
  Inputs (--from):
    auto (default), mermaid, json, dot, d2, puml, excalidraw
    Formal pipelines: tla (.tla + .cfg + .view.json|.mjs), lean (.lean + Theorem)
  Diagram families (29):
    Graph / C4 / State : flowchart, stateDiagram-v2, patternmap, mindmap (+ JSON section, page)
    Systems & Arch     : wardleyMap, eventModel, deployment, pert, serviceBlueprint
    Specs & Process    : sequenceDiagram, erDiagram, classDiagram, swimlane, deltaDiagram / %% diff:,
                         fishbone, traceability, securityMatrix, kanban / storyMap, loop / flywheel
    Planning & Charts  : timeline, layers (JSON), gantt, sankey-beta, quadrantChart, gitGraph,
                         packet-beta, xychart-beta, pie, waterfall, radarChart, heatmap, unitGrid,
                         treemap, funnel / pyramid
  Outputs (--format):
    svg (default), html, png, excalidraw, drafftink, drawio, text, ascii

Quick Examples:
  eleganchart formats                       # List input/output formats & copy-paste starter keys
  eleganchart formats swimlane              # Print starter swimlane source to stdout
  eleganchart formats delta | eleganchart render - --out delta.svg
  eleganchart render arch.d2 --from d2 --preset c4 --format svg --out arch.svg

Render options:
  --from <auto|mermaid|json|dot|d2|puml|excalidraw> Input format override (default: auto)
  --format <svg|html|excalidraw|drafftink|drawio|text|ascii|png> Output format (default: svg, or auto from .drafftink)
  --preset <name>              Built-in preset ({})
  --layout <mode>              Placement mode: flow (default), bands, columns, atlas, organic, or auto
  --edge-style <style>         Edge elbow style: rounded (default), sharp (90deg corners), curved (bezier splines)
  --motion <off|hover|flow>    SVG-only interaction/motion: off (default), hover (CSS path trace), flow (hover + dash flow)
  --target <audience>          Medium: auto, report, slides, doc, print, wide, dark
  --density <mode>             Layout spacing: compact, balanced (default), spacious
  --theme <auto|light|dark>    Color scheme (default: auto, or preset default)
  --profile <name|file.json>   Built-in ({profile_names}) or custom JSON profile
  --compare                    Emit interactive HTML variant picker instead of single SVG/HTML
  --direction <LR|TD>          Layout direction override
  --title <text>               Diagram or HTML title override
  --out <file>                 Write output to file instead of stdout

Formal options (tla / lean):
  --config <file>              TLC config (tla only; default: SPEC.cfg)
  --view <file>                View module (.json or .mjs) for labels & colors (tla)
  --tactics                    Show Lean tactic lines (lean only)
  --out <dir>                  Output folder (must be new or empty)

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
    compare: bool,
    json: bool,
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
        if arg == "--compare" {
            out.compare = true;
            i += 1;
            continue;
        }
        if arg == "--json" {
            out.json = true;
            i += 1;
            continue;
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

fn detect_format(source: &str, _content: &str, explicit: &str) -> Result<&'static str, String> {
    match explicit.trim().to_ascii_lowercase().as_str() {
        "" | "auto" => {}
        "mermaid" | "mmd" => return Ok("mermaid"),
        "json" => return Ok("json"),
        "dot" | "gv" => return Ok("dot"),
        "d2" => return Ok("d2"),
        "puml" | "plantuml" => return Ok("puml"),
        "excalidraw" => return Ok("excalidraw"),
        _ => {
            return Err(format!(
                "Unsupported --from \"{explicit}\". Use auto, mermaid, json, dot, d2, puml, or excalidraw."
            ));
        }
    }
    if source != "-" {
        if let Some(ext) = Path::new(source).extension().and_then(|s| s.to_str()) {
            match ext.to_ascii_lowercase().as_str() {
                "json" => return Ok("json"),
                "mmd" | "mermaid" | "md" => return Ok("mermaid"),
                "dot" | "gv" => return Ok("dot"),
                "d2" => return Ok("d2"),
                "puml" | "plantuml" => return Ok("puml"),
                "excalidraw" => return Ok("excalidraw"),
                _ => {}
            }
        }
    }
    Ok("auto")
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

fn write_bytes_out(bytes: &[u8], out_file: Option<&str>) -> Result<(), String> {
    if let Some(file) = out_file {
        let out_path = Path::new(file);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating directory {}: {e}", parent.display()))?;
            }
        }
        fs::write(out_path, bytes).map_err(|e| format!("Failed writing {file}: {e}"))?;
        eprintln!("Wrote {file}");
    } else {
        let mut stdout = io::stdout().lock();
        stdout
            .write_all(bytes)
            .map_err(|e| format!("Failed writing stdout: {e}"))?;
    }
    Ok(())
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

struct FormatExample {
    name: &'static str,
    from: &'static str,
    family: &'static str,
    description: &'static str,
    command: &'static str,
    source: &'static str,
}

fn builtin_format_examples() -> Vec<FormatExample> {
    vec![
        FormatExample {
            name: "patternmap",
            from: "mermaid",
            family: "concept-atlas",
            description: "Stratified pattern & concept atlas DSL (patternmap)",
            command: "eleganchart formats patternmap | eleganchart render - --preset pattern --layout atlas --out atlas.svg",
            source: "%% title: Concept Atlas — Resilience Patterns\npatternmap LR\n--- Foundations ---\nCircuit Breaker ->|isolates| Downstream Fault\nBulkhead ->|bounds| Thread Exhaustion\n\n--- Composition ---\nCircuit Breaker <->|pairs with| Fallback Cache\nIdempotency Key ->|guards| Retry Backoff\nRetry Backoff -.->|can amplify without| Circuit Breaker\n",
        },
        FormatExample {
            name: "delta",
            from: "mermaid",
            family: "delta",
            description: "Architecture delta DSL with added/removed/changed nodes (deltaDiagram)",
            command: "eleganchart formats delta | eleganchart render - --out delta.svg",
            source: "deltaDiagram LR\n  title Checkout v2 Architecture Delta\n  subgraph Edge\n    gw[API Gateway]\n  end\n  subgraph Core\n    added ledger[Double-Entry Ledger]\n    removed legacy_pay[Monolith Billing]\n    changed auth[Auth Service]\n  end\n  gw --> ledger : gRPC\n  gw -.-> legacy_pay : deprecated\n  ledger --> auth : verify token\n",
        },
        FormatExample {
            name: "delta-diff",
            from: "mermaid",
            family: "delta",
            description: "Flowchart header with %% diff: status directive",
            command: "eleganchart formats delta-diff | eleganchart render - --out delta-diff.svg",
            source: "flowchart TD\n  %% title: Auth Token Migration\n  %% diff: cache=added, session_db=removed, token_svc=changed\n  gw[Gateway] --> token_svc[Token Service]\n  token_svc --> cache[(Redis Cache)]\n  token_svc -.-> session_db[(Legacy Session DB)]\n",
        },
        FormatExample {
            name: "delta-json",
            from: "json",
            family: "delta",
            description: "Typed JSON IR (kind: \"delta\") computing structural before/after diffs",
            command: "eleganchart formats delta-json | eleganchart render - --from json --out delta-json.svg",
            source: "{\n  \"kind\": \"delta\",\n  \"title\": \"Payments Migration Delta\",\n  \"direction\": \"LR\",\n  \"before\": {\n    \"nodes\": [\n      { \"id\": \"gw\", \"label\": \"API Gateway\", \"zone\": \"Edge\" },\n      { \"id\": \"legacy\", \"label\": \"Batch CSV\", \"zone\": \"External\" }\n    ],\n    \"edges\": [\n      { \"from\": \"gw\", \"to\": \"legacy\", \"label\": \"nightly\" }\n    ]\n  },\n  \"after\": {\n    \"nodes\": [\n      { \"id\": \"gw\", \"label\": \"API Gateway\", \"zone\": \"Edge\", \"sublabel\": \"gRPC\" },\n      { \"id\": \"outbox\", \"label\": \"Settlement Outbox\", \"zone\": \"Core\", \"shape\": \"queue\" }\n    ],\n    \"edges\": [\n      { \"from\": \"gw\", \"to\": \"outbox\", \"label\": \"event\" }\n    ]\n  }\n}\n",
        },
        FormatExample {
            name: "swimlane",
            from: "mermaid",
            family: "swimlane",
            description: "Cross-functional swimlane workflow (swimlane LR|TD)",
            command: "eleganchart formats swimlane | eleganchart render - --out swimlane.svg",
            source: "swimlane LR\n  title Order Checkout & Fulfillment\n  lane \"Customer\" #blue {\n    submit((Submit Cart))\n    receipt[View Confirmation]\n  }\n  lane \"Checkout API\" #teal {\n    reserve[Reserve Stock]\n    capture[Capture Payment]\n  }\n  lane \"Fulfillment\" #purple {\n    ship((Dispatched))\n  }\n  submit --> reserve : POST /orders\n  reserve --> capture : stock locked\n  capture --> ship : dispatch label\n  ship --> receipt : webhook\n",
        },
        FormatExample {
            name: "packet",
            from: "mermaid",
            family: "packet",
            description: "Bit-field wire & header diagram (packet-beta)",
            command: "eleganchart formats packet | eleganchart render - --out packet.svg",
            source: "packet-beta\n  title TCP Header (RFC 9293)\n  bits: 32\n  0-15: \"Source Port\"\n  +16: \"Destination Port\"\n  32-63: \"Sequence Number\"\n  64-95: \"Acknowledgment Number\"\n  04: \"Offset\"\n  04: \"Rsrvd\"\n  1: \"CWR\"\n  1: \"ECE\"\n  1: \"URG\"\n  1: \"ACK\"\n  1: \"PSH\"\n  1: \"RST\"\n  1: \"SYN\"\n  1: \"FIN\"\n  16: \"Window Size\"\n",
        },
        FormatExample {
            name: "xychart",
            from: "mermaid",
            family: "xychart",
            description: "Bar & line chart (xychart-beta)",
            command: "eleganchart formats xychart | eleganchart render - --out xychart.svg",
            source: "xychart-beta\n  title \"Quarterly ARR vs Plan ($M)\"\n  x-axis \"Quarter\" [Q1, Q2, Q3, Q4]\n  y-axis \"ARR ($M)\" 0 --> 120\n  bar \"Actual\" [48, 64, 83, 108]\n  line \"Plan\" [45, 60, 78, 100]\n",
        },
        FormatExample {
            name: "pie",
            from: "mermaid",
            family: "pie",
            description: "Proportional pie chart (pie [showData])",
            command: "eleganchart formats pie | eleganchart render - --out pie.svg",
            source: "pie showData\n  title Gateway Traffic Breakdown\n  \"Public REST API\" : 44.2\n  \"Web Dashboard\" : 26.8\n  \"Mobile Apps\" : 17.5\n  \"Webhooks\" : 11.5\n",
        },
        FormatExample {
            name: "mindmap",
            from: "mermaid",
            family: "mindmap",
            description: "Mindmap with graph cross-links (mindmap + --> / <--> / -.->)",
            command: "eleganchart formats mindmap | eleganchart render - --layout organic --out mindmap.svg",
            source: "mindmap\n  root((Core Platform))\n    edge{{Edge Perimeter}}\n      waf(WAF Guard) --> gw\n      gw[API Gateway] <--> auth\n    sec))Trust & Auth((\n      auth[OIDC Token Auth]\n      audit[(Audit Log)]\n    data[Data Plane]\n      pg[(Primary OLTP)] -.->|CDC| ch[(ClickHouse)]\n",
        },
        FormatExample {
            name: "d2",
            from: "d2",
            family: "graph",
            description: "D2 architecture importer (--from d2 or .d2)",
            command: "eleganchart formats d2 | eleganchart render - --from d2 --preset c4 --out arch-d2.svg",
            source: "direction: right\ntitle: Edge Checkout Topology\nclient: Shopper { shape: person }\nedge: Edge Cloud {\n  gw: API Gateway { shape: hexagon; style.fill: blue }\n}\ncore: Core {\n  pay: Payment Service { style.fill: teal }\n  db: Ledger DB { shape: cylinder; style.fill: orange }\n}\nclient -> edge.gw: HTTPS\nedge.gw -> core.pay: gRPC\ncore.pay -> core.db: Commit TX\n",
        },
        FormatExample {
            name: "dot",
            from: "dot",
            family: "graph",
            description: "Graphviz DOT importer (--from dot or .dot/.gv)",
            command: "eleganchart formats dot | eleganchart render - --from dot --out mesh-dot.svg",
            source: "digraph mesh {\n  rankdir=LR;\n  label=\"Service Mesh\";\n  client [label=\"Client\", shape=person, fillcolor=tan];\n  subgraph cluster_api {\n    label=\"API Pods\";\n    gw [label=\"Envoy\", shape=hexagon, fillcolor=blue];\n    orders [label=\"Orders API\", fillcolor=teal];\n  }\n  client -> gw [label=\"HTTPS\"];\n  gw -> orders [label=\"gRPC\"];\n}\n",
        },
        FormatExample {
            name: "puml",
            from: "puml",
            family: "sequence",
            description: "PlantUML sequence & class importer (--from puml or .puml)",
            command: "eleganchart formats puml | eleganchart render - --from puml --out seq-puml.svg",
            source: "@startuml\ntitle Payment Sequence\nautonumber\nactor Buyer as u\nparticipant \"API\" as api\ndatabase \"Ledger\" as db\nu -> api : POST /checkout\nactivate api\napi -> db : INSERT tx\ndb --> api : ok\napi --> u : 200 Confirmed\ndeactivate api\n@enduml\n",
        },
        FormatExample {
            name: "wardley",
            from: "mermaid",
            family: "wardley",
            description: "Wardley value-chain evolution map (wardleyMap / wardley)",
            command: "eleganchart formats wardley | eleganchart render - --out wardley.svg",
            source: "wardleyMap\n  title Cloud Platform Strategy\n  anchor \"End User\" [0.95]\n  component \"Web Portal\" [0.82, 0.60]\n  component \"Auth Engine\" [0.65, 0.35] inertia\n  component Compute [0.30, 0.72]\n  evolve \"Auth Engine\" -> 0.68\n  End User -> Web Portal\n  Web Portal -> Auth Engine\n  Auth Engine -.-> Compute : hosts\n",
        },
        FormatExample {
            name: "eventmodel",
            from: "mermaid",
            family: "eventmodel",
            description: "Event Modeling slices across UI/Command/Event/View/Automation lanes",
            command: "eleganchart formats eventmodel | eleganchart render - --out eventmodel.svg",
            source: "eventModel\n  title Order Checkout Event Model\n  slice \"Place Order\" {\n    ui cart[Cart Screen]\n    cmd place[PlaceOrder]\n    event placed[OrderPlaced]\n    view summary[Order Summary]\n    auto notify[Send Receipt]\n    cart -> place : submit\n    place -> placed : emit\n    placed -> summary : project\n    placed -> notify : trigger\n  }\n",
        },
        FormatExample {
            name: "deployment",
            from: "mermaid",
            family: "deployment",
            description: "Deployment topology with zones, hosts, replicas & ports (deployment)",
            command: "eleganchart formats deployment | eleganchart render - --preset terminal --out deployment.svg",
            source: "deployment LR\n  title Multi-Region Checkout Deployment\n  zone \"AWS VPC\" {\n    host \"Edge Cluster\" {\n      artifact gw \"API Gateway\" [replicas:3] [port:443]\n      api[Core API x2 :8080]\n    }\n    host \"Data Tier\" {\n      pg[(Postgres x2 :5432)]\n    }\n  }\n  gw --> api : gRPC :8080\n  api --> pg : TLS :5432\n",
        },
        FormatExample {
            name: "pert",
            from: "mermaid",
            family: "pert",
            description: "Schedule Network / PERT with exact CPM critical path & float (pert)",
            command: "eleganchart formats pert | eleganchart render - --out pert.svg",
            source: "pert LR\n  title Launch Schedule\n  task A \"API Spec\" 3d\n  task B \"Backend\" 4d after A\n  task C \"Docs\" 2d after A\n  task D \"Launch\" 1d after B, C\n",
        },
        FormatExample {
            name: "blueprint",
            from: "mermaid",
            family: "blueprint",
            description: "Service Blueprint across customer, frontstage, backstage & fail points",
            command: "eleganchart formats blueprint | eleganchart render - --out blueprint.svg",
            source: "serviceBlueprint\n  title Clinic Visit Experience\n  stage \"Check-in\" {\n    evidence \"Lobby Kiosk\"\n    customer c1 \"Scan QR Code\"\n    frontstage f1 \"Greet & Verify ID\"\n    backstage b1 \"Pull Patient Record\"\n    support s1 \"EHR Database\"\n    fail f1\n  }\n  stage \"Consult\" {\n    evidence \"Exam Room\"\n    customer c2 \"Describe Symptoms\"\n    frontstage f2 \"Run Exam\"\n    backstage b2 \"Update Chart\"\n    support s2 \"Lab Gateway\"\n  }\n  c1 -> c2 : walk in\n  f1 -> b1 : lookup\n",
        },
        FormatExample {
            name: "fishbone",
            from: "mermaid",
            family: "fishbone",
            description: "Ishikawa root-cause fishbone spine & ribs (fishbone / ishikawa)",
            command: "eleganchart formats fishbone | eleganchart render - --out fishbone.svg",
            source: "ishikawa\n  title Checkout Latency Investigation\n  effect \"High P99 Latency\"\n  category \"Database\" { \"Lock contention\", \"Missing composite index\" }\n  category \"Network\": Cross-AZ hops, TLS handshake overhead\n  category \"Application\"\n    - N+1 ORM queries\n    - GC pause spikes\n  category \"Infrastructure\" { \"CPU throttling on pods\" }\n",
        },
        FormatExample {
            name: "traceability",
            from: "mermaid",
            family: "traceability",
            description: "Requirement -> Design -> Test traceability with gap detection",
            command: "eleganchart formats traceability | eleganchart render - --out traceability.svg",
            source: "traceability\n  title Auth & Rate-Limit Traceability\n  column \"Requirements\" {\n    REQ-1 \"Rate Limit\"\n    REQ-2 \"Audit Trail\"\n  }\n  column \"Design\" {\n    DES-1 \"Token Bucket\"\n    DES-2 \"Event Sink\"\n  }\n  column \"Tests\" {\n    TST-1 \"Burst E2E\"\n  }\n  REQ-1 -> DES-1\n  REQ-2 -> DES-2\n  DES-1 -> TST-1\n",
        },
        FormatExample {
            name: "matrix",
            from: "mermaid",
            family: "matrix",
            description: "Role-by-component security & RBAC permissions matrix (securityMatrix)",
            command: "eleganchart formats matrix | eleganchart render - --out matrix.svg",
            source: "securityMatrix\n  title Platform RBAC Matrix\n  roles: Viewer, Operator, Security, Admin\n  group \"Edge\"\n  Component \"API Gateway\": R, RW, AUDIT, ADMIN\n  Component \"WAF Rules\": R, -, RW, ADMIN\n  group \"Data\"\n  Component \"Secrets Vault\": DENY, R, AUDIT, RWX\n",
        },
        FormatExample {
            name: "kanban",
            from: "mermaid",
            family: "kanban",
            description: "Kanban & Story Map board with WIP limits & release cut lines",
            command: "eleganchart formats kanban | eleganchart render - --out kanban.svg",
            source: "kanban\n  title Q3 Platform Delivery\n  column \"Todo\" [wip:3] {\n    K-1 \"Schema migration\" [tag:db] [owner:sam]\n    --- Release v1.0 ---\n    K-2 \"Multi-region failover\" [tag:infra] [blocked]\n  }\n  column \"Doing\" [wip:1] {\n    K-3 \"Rate limiter\" [tag:edge] [owner:lin]\n  }\n  column \"Done\" {\n    K-4 \"Canary rollback\" [tag:ops]\n  }\n",
        },
        FormatExample {
            name: "loop",
            from: "mermaid",
            family: "loop",
            description: "Reinforcing flywheel / feedback loop around central hub (loop / flywheel)",
            command: "eleganchart formats loop | eleganchart render - --out loop.svg",
            source: "flywheel\n  title Product Growth Flywheel\n  hub \"Compounding Value\" | \"Self-reinforcing\"\n  1 \"Acquire\" ->|converts| \"Activate\"\n  \"Activate\" ->|delivers| \"Retain\"\n  \"Retain\" ->|refers| \"Acquire\"\n",
        },
        FormatExample {
            name: "waterfall",
            from: "mermaid",
            family: "waterfall",
            description: "Signed waterfall bridge chart (waterfall)",
            command: "eleganchart formats waterfall | eleganchart render - --out waterfall.svg",
            source: "waterfall\n  title Annual Recurring Revenue Bridge\n  unit: \"$M\"\n  start \"Opening ARR\" 120\n  add \"New Logos\" 48\n  + \"Expansion\" 26\n  sub \"Churn\" 18\n  total \"Closing ARR\"\n",
        },
        FormatExample {
            name: "radar",
            from: "mermaid",
            family: "radar",
            description: "Multi-series spider / radar scoring chart (radarChart / radar)",
            command: "eleganchart formats radar | eleganchart render - --out radar.svg",
            source: "radarChart\n  title \"Diagram Engine Benchmark\"\n  axis [\"Latency\", \"Cost\", \"Scale\", \"Safety\", \"DX\"]\n  max: 10\n  series \"eleganchart\" [9, 10, 9, 10, 9]\n  series \"Default Mermaid\" [4, 7, 5, 3, 6]\n",
        },
        FormatExample {
            name: "heatmap",
            from: "mermaid",
            family: "heatmap",
            description: "2D numeric intensity heatmap with auto-contrast labels (heatmap)",
            command: "eleganchart formats heatmap | eleganchart render - --out heatmap.svg",
            source: "heatmap\n  title \"Weekly Error Rate\"\n  x: [Mon, Tue, Wed, Thu, Fri]\n  min: 0\n  max: 100\n  row \"API\" [12, 45, 78, 34, 19]\n  row \"Worker\" [5, 22, 91, 60, 41]\n",
        },
        FormatExample {
            name: "unitgrid",
            from: "mermaid",
            family: "heatmap",
            description: "10x10 100-square waffle unit grid (unitGrid)",
            command: "eleganchart formats unitgrid | eleganchart render - --out unitgrid.svg",
            source: "unitGrid\n  title \"Migration Progress\"\n  total: 100\n  item \"Migrated\" 68\n  item \"Pending\" 24\n  item \"Blocked\" 8\n",
        },
        FormatExample {
            name: "treemap",
            from: "mermaid",
            family: "treemap",
            description: "Squarified proportional treemap with grouped categories (treemap)",
            command: "eleganchart formats treemap | eleganchart render - --out treemap.svg",
            source: "treemap\n  title \"Storage Footprint\"\n  unit: \"TB\"\n  group \"Relational\" { \"Postgres OLTP\" 42, \"Read Replicas\" 18 }\n  \"ClickHouse\" 28\n  \"Object Store\" 12\n",
        },
        FormatExample {
            name: "funnel",
            from: "mermaid",
            family: "treemap",
            description: "Centered conversion funnel & pyramid stages (funnel / pyramid)",
            command: "eleganchart formats funnel | eleganchart render - --out funnel.svg",
            source: "funnel\n  title \"CLI Adoption Funnel\"\n  \"Visited Docs\" 10000\n  \"Opened Workbench\" 4200\n  \"Rendered SVG\" 2850\n  \"Exported\" 1400\n",
        },
    ]
}

fn run_formats(rest: &[String]) -> Result<i32, String> {
    if rest.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "Usage: eleganchart formats [name] [--json]\n\nList supported inputs, diagram families, outputs, and print starter examples.\nPipe an example directly into render:\n  eleganchart formats swimlane | eleganchart render - --out swimlane.svg"
        );
        return Ok(0);
    }

    let json_flag = rest.iter().any(|a| a == "--json");
    let mut name_arg: Option<&str> = None;
    for arg in rest {
        if arg == "--json" {
            continue;
        }
        if arg.starts_with('-') {
            return Err(format!("Unknown option \"{arg}\" for formats."));
        }
        if name_arg.is_none() {
            name_arg = Some(arg.as_str());
        } else {
            return Err(format!("Unexpected positional argument \"{arg}\" for formats."));
        }
    }

    let examples = builtin_format_examples();
    let input_formats = ["auto", "mermaid", "json", "dot", "d2", "puml", "excalidraw"];
    let diagram_families = [
        "graph (flowchart / stateDiagram-v2 / C4 / section / page)",
        "patternmap (concept-atlas)",
        "mindmap",
        "sequence (sequenceDiagram)",
        "er (erDiagram)",
        "class (classDiagram)",
        "timeline",
        "layers (JSON stack)",
        "gantt",
        "sankey (sankey-beta)",
        "quadrant (quadrantChart)",
        "gitgraph (gitGraph)",
        "delta (deltaDiagram / %% diff: / JSON before+after)",
        "swimlane",
        "packet (packet-beta)",
        "xychart (xychart-beta)",
        "pie",
        "wardley (wardleyMap)",
        "eventmodel (eventModel)",
        "deployment",
        "pert (scheduleNetwork)",
        "blueprint (serviceBlueprint)",
        "fishbone (ishikawa)",
        "traceability",
        "matrix (securityMatrix / rbacMatrix)",
        "kanban (storyMap)",
        "loop (flywheel)",
        "waterfall",
        "radar (radarChart)",
        "heatmap",
        "unitgrid (10x10 unitGrid)",
        "treemap (treemap / funnel / pyramid)",
    ];
    let output_formats = [
        "svg",
        "html",
        "png",
        "excalidraw",
        "drafftink",
        "drawio",
        "text",
        "ascii",
    ];

    if let Some(target) = name_arg {
        let Some(ex) = examples.iter().find(|e| e.name.eq_ignore_ascii_case(target)) else {
            let names: Vec<&str> = examples.iter().map(|e| e.name).collect();
            return Err(format!(
                "Unknown format example \"{target}\". Available: {}",
                names.join(", ")
            ));
        };
        if json_flag {
            let payload = serde_json::json!({
                "name": ex.name,
                "from": ex.from,
                "family": ex.family,
                "description": ex.description,
                "command": ex.command,
                "source": ex.source,
            });
            println!(
                "{}",
                serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?
            );
        } else {
            print!("{}", ex.source);
        }
        return Ok(0);
    }

    if json_flag {
        let ex_json: Vec<serde_json::Value> = examples
            .iter()
            .map(|e| {
                serde_json::json!({
                    "name": e.name,
                    "from": e.from,
                    "family": e.family,
                    "description": e.description,
                    "command": e.command,
                    "source": e.source,
                })
            })
            .collect();
        let payload = serde_json::json!({
            "inputFormats": input_formats,
            "diagramFamilies": diagram_families,
            "outputFormats": output_formats,
            "formalSubcommands": ["tla", "lean"],
            "examples": ex_json,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?
        );
    } else {
        println!("Input formats (--from): {}", input_formats.join(", "));
        println!("Output formats (--format): {}", output_formats.join(", "));
        println!("Formal verification subcommands: tla, lean");
        println!("\nDiagram families:");
        for fam in diagram_families {
            println!("  - {fam}");
        }
        println!("\nStarter examples (run `eleganchart formats <name>` to print source):");
        for ex in &examples {
            println!("  {:<12} [--from {:<7}] {}", ex.name, ex.from, ex.description);
        }
        println!("\nPipe directly into render:");
        println!("  eleganchart formats swimlane | eleganchart render - --out swimlane.svg");
        println!("  eleganchart formats delta | eleganchart render - --format drafftink --out delta.drafftink");
    }
    Ok(0)
}

fn run_presets(rest: &[String]) -> Result<i32, String> {
    let json_flag = rest.iter().any(|a| a == "--json");
    let presets = builtin_presets();
    let profiles = builtin_profile_names();
    if json_flag {
        let payload = serde_json::json!({
            "presets": presets,
            "profiles": profiles,
            "densities": ["compact", "balanced", "spacious"],
            "layouts": ["auto", "flow", "bands", "columns", "atlas", "organic"],
            "edgeStyles": ["rounded", "sharp", "curved"],
            "motions": ["off", "hover", "flow"],
            "targets": ["auto", "report", "slides", "doc", "print", "wide", "dark"],
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?
        );
    } else {
        println!("Built-in presets (use with --preset <name>):");
        for p in presets {
            println!(
                "  {:<13} {:<15} {:<6} {:<9} {:<8} {:<8} {:<6}",
                p.name,
                p.profile,
                p.theme.as_str(),
                p.density.as_str(),
                p.layout.as_str(),
                p.edge_style.as_str(),
                p.motion.as_str(),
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

fn parse_any_doc(
    source: &str,
    forced_from: &str,
    from_arg: Option<&str>,
    dir_override: Option<Direction>,
    title_override: Option<&str>,
) -> Result<DiagramDocument, String> {
    let raw = read_input(source)?;
    let explicit_from = if forced_from == "auto" {
        from_arg.unwrap_or("auto")
    } else {
        forced_from
    };
    let fmt = detect_format(source, &raw, explicit_from)?;
    let parse_opts = MermaidParseOptions {
        direction: dir_override,
        title: title_override.map(str::to_string),
    };
    parse_from_format(fmt, &raw, parse_opts)
}

fn parse_direction_override(raw_dir: Option<&str>) -> Result<Option<Direction>, String> {
    match raw_dir {
        Some(raw_d) => match raw_d.to_ascii_uppercase().as_str() {
            "LR" => Ok(Some(Direction::LR)),
            "TD" => Ok(Some(Direction::TD)),
            _ => Err(format!("Unsupported --direction \"{raw_d}\". Use LR or TD.")),
        },
        None => Ok(None),
    }
}

fn run_recommend(rest: &[String]) -> Result<i32, String> {
    let args = parse_render_cli_args(rest)?;
    if args.help {
        println!("{}", usage());
        return Ok(0);
    }
    let source = args.source.ok_or_else(|| {
        "Missing input path (or pass '-' to read stdin). Run with --help for usage.".to_string()
    })?;
    let dir_override = parse_direction_override(args.direction.as_deref())?;
    let doc = parse_any_doc(
        &source,
        "auto",
        args.from.as_deref(),
        dir_override,
        args.title.as_deref(),
    )?;
    let rec_opts = RecommendOptions {
        target: args.target,
        theme: args.theme,
        profile: args.profile,
        density: args.density,
    };
    let rec = doc.recommend_with_options(&rec_opts, None)?;
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&rec).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }
    println!(
        "Target: {:?} | Recommended: {} ({:.0}x{:.0}px)",
        rec.target,
        rec.recommended.label,
        rec.recommended.metrics.width,
        rec.recommended.metrics.height
    );
    println!("Run:    eleganchart render {source} {}", rec.recommended.cli_flags);
    println!("\nCandidates:");
    for c in &rec.candidates {
        let mark = if c.recommended { "*" } else { " " };
        let dims = format!("{:.0}x{:.0}", c.metrics.width, c.metrics.height);
        println!(
            " {mark} {:<24} {:<11} score={:<4} {}",
            c.label, dims, c.score, c.cli_flags
        );
        println!("     Reason: {} | Trade-off: {}", c.reason, c.tradeoff);
    }
    Ok(0)
}

fn run_compare(rest: &[String]) -> Result<i32, String> {
    let args = parse_render_cli_args(rest)?;
    if args.help {
        println!("{}", usage());
        return Ok(0);
    }
    let source = args.source.ok_or_else(|| {
        "Missing input path (or pass '-' to read stdin). Run with --help for usage.".to_string()
    })?;
    let dir_override = parse_direction_override(args.direction.as_deref())?;
    let doc = parse_any_doc(
        &source,
        "auto",
        args.from.as_deref(),
        dir_override,
        args.title.as_deref(),
    )?;
    let rec_opts = RecommendOptions {
        target: args.target.clone(),
        theme: args.theme.clone(),
        profile: args.profile.clone(),
        density: args.density.clone(),
    };
    let html = doc.render_compare_html_with_options(&rec_opts, args.title.as_deref(), None, None)?;
    write_out(&html, args.out.as_deref())?;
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
    let raw_format = match args.format.as_deref() {
        Some(f) => f,
        None => match args.out.as_deref() {
            Some(out_path)
                if Path::new(out_path)
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("drafftink")) =>
            {
                "drafftink"
            }
            _ => "svg",
        },
    };
    let wants_png = raw_format.trim().eq_ignore_ascii_case("png");
    let output_format = if wants_png {
        OutputFormat::Svg
    } else {
        parse_output_format(raw_format)?
    };

    let profile_spec = resolve_cli_profile(args.profile.as_deref())?;
    let render_options = RenderOptions {
        preset: args.preset.clone(),
        layout: args.layout.clone(),
        edge_style: args.edge_style.clone(),
        motion: args.motion.clone(),
        target: args.target.clone(),
        theme: args.theme.clone(),
        profile: profile_spec,
        density: args.density.clone(),
    };
    let resolved = resolve_render_options(Some(&render_options))?;
    let dir_override = parse_direction_override(args.direction.as_deref())?;

    let doc = parse_any_doc(
        &source,
        forced_from,
        args.from.as_deref(),
        dir_override,
        args.title.as_deref(),
    )?;

    if args.compare {
        let rec_opts = RecommendOptions {
            target: args.target,
            theme: args.theme,
            profile: args.profile,
            density: args.density,
        };
        let html = doc.render_compare_html_with_options(
            &rec_opts,
            args.title.as_deref(),
            None,
            Some(&render_options),
        )?;
        write_out(&html, args.out.as_deref())?;
        return Ok(0);
    }

    let mut final_opts = RenderOptions {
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

    let mut cached_svg: Option<String> = None;
    if resolved.layout_auto {
        let rec_opts = RecommendOptions {
            target: args.target,
            theme: None,
            profile: None,
            density: None,
        };
        if let Ok((rec, winner_svg)) = doc.recommend_with_winner_svg(&rec_opts, None) {
            let winner = &rec.recommended;
            final_opts.layout = Some(winner.layout.as_str().to_string());
            if args.edge_style.is_none() {
                final_opts.edge_style = Some(winner.edge_style.as_str().to_string());
            }
            if args.theme.is_none() && args.preset.is_none() {
                final_opts.theme = Some(winner.theme.as_str().to_string());
            }
            if args.density.is_none() && args.preset.is_none() {
                final_opts.density = Some(winner.density.as_str().to_string());
            }
            if args.profile.is_none() && args.preset.is_none() {
                final_opts.profile = Some(ProfileSpec::Name(winner.profile.clone()));
            }
            let can_reuse_svg = output_format == OutputFormat::Svg
                && args.edge_style.is_none()
                && args.theme.is_none()
                && args.preset.is_none()
                && args.density.is_none()
                && args.profile.is_none()
                && resolved.motion == eleganchart_core::MotionMode::Off
                && args.title.as_deref().map(str::trim).is_none_or(str::is_empty);
            if can_reuse_svg {
                cached_svg = winner_svg;
            }
        }
    }

    let output = match cached_svg {
        Some(svg) => svg,
        None => doc.render(output_format, Some(&final_opts), args.title.as_deref())?,
    };
    if wants_png {
        let png_bytes = png::render_svg_to_png(&output, 2.0)?;
        write_bytes_out(&png_bytes, args.out.as_deref())?;
    } else {
        write_out(&output, args.out.as_deref())?;
    }
    Ok(0)
}

fn run_tla(rest: &[String]) -> Result<i32, String> {
    let mut args = TlaCommandArgs::default();
    let mut i = 0;
    while i < rest.len() {
        let arg = &rest[i];
        if arg == "-h" || arg == "--help" {
            println!("{}", usage());
            return Ok(0);
        }
        if let Some(flag_body) = arg.strip_prefix("--") {
            let (flag, inline_val) = match flag_body.split_once('=') {
                Some((k, v)) => (k, Some(v.to_string())),
                None => (flag_body, None),
            };
            let take_val = |i: &mut usize| -> Result<String, String> {
                if let Some(v) = inline_val.clone() {
                    Ok(v)
                } else if *i + 1 < rest.len() {
                    *i += 1;
                    Ok(rest[*i].clone())
                } else {
                    Err(format!("Missing value for flag --{flag}."))
                }
            };
            match flag {
                "config" => args.config = Some(take_val(&mut i)?),
                "view" => args.view = Some(take_val(&mut i)?),
                "preset" => args.preset = Some(take_val(&mut i)?),
                "layout" => args.layout = Some(take_val(&mut i)?),
                "edge-style" => args.edge_style = Some(take_val(&mut i)?),
                "density" => args.density = Some(take_val(&mut i)?),
                "theme" => args.theme = Some(take_val(&mut i)?),
                "profile" => args.profile = Some(take_val(&mut i)?),
                "out" => args.out = Some(take_val(&mut i)?),
                other => return Err(format!("Unknown option \"--{other}\" for tla.")),
            }
            i += 1;
            continue;
        }
        if arg == "-o" {
            if i + 1 >= rest.len() {
                return Err("Missing value for flag -o.".to_string());
            }
            i += 1;
            args.out = Some(rest[i].clone());
            i += 1;
            continue;
        }
        if arg.starts_with('-') {
            return Err(format!("Unknown option \"{arg}\" for tla."));
        }
        if args.spec.is_empty() {
            args.spec = arg.clone();
        } else {
            return Err(format!("Unexpected positional argument \"{arg}\" for tla."));
        }
        i += 1;
    }
    if args.spec.is_empty() {
        return Err("Missing TLA+ spec path (e.g. Spec.tla). Run with --help for usage.".to_string());
    }
    run_tla_command(&args)
}

fn run_lean(rest: &[String]) -> Result<i32, String> {
    let mut args = LeanCommandArgs::default();
    let mut i = 0;
    while i < rest.len() {
        let arg = &rest[i];
        if arg == "-h" || arg == "--help" {
            println!("{}", usage());
            return Ok(0);
        }
        if arg == "--tactics" {
            args.tactics = true;
            i += 1;
            continue;
        }
        if let Some(flag_body) = arg.strip_prefix("--") {
            let (flag, inline_val) = match flag_body.split_once('=') {
                Some((k, v)) => (k, Some(v.to_string())),
                None => (flag_body, None),
            };
            let take_val = |i: &mut usize| -> Result<String, String> {
                if let Some(v) = inline_val.clone() {
                    Ok(v)
                } else if *i + 1 < rest.len() {
                    *i += 1;
                    Ok(rest[*i].clone())
                } else {
                    Err(format!("Missing value for flag --{flag}."))
                }
            };
            match flag {
                "preset" => args.preset = Some(take_val(&mut i)?),
                "layout" => args.layout = Some(take_val(&mut i)?),
                "edge-style" => args.edge_style = Some(take_val(&mut i)?),
                "density" => args.density = Some(take_val(&mut i)?),
                "theme" => args.theme = Some(take_val(&mut i)?),
                "profile" => args.profile = Some(take_val(&mut i)?),
                "out" => args.out = Some(take_val(&mut i)?),
                other => return Err(format!("Unknown option \"--{other}\" for lean.")),
            }
            i += 1;
            continue;
        }
        if arg == "-o" {
            if i + 1 >= rest.len() {
                return Err("Missing value for flag -o.".to_string());
            }
            i += 1;
            args.out = Some(rest[i].clone());
            i += 1;
            continue;
        }
        if arg.starts_with('-') {
            return Err(format!("Unknown option \"{arg}\" for lean."));
        }
        if args.file.is_empty() {
            args.file = arg.clone();
        } else if args.theorem.is_empty() {
            args.theorem = arg.clone();
        } else {
            return Err(format!("Unexpected positional argument \"{arg}\" for lean."));
        }
        i += 1;
    }
    if args.file.is_empty() || args.theorem.is_empty() {
        return Err("Usage: eleganchart lean <File.lean> <THEOREM> [options].".to_string());
    }
    run_lean_command(&args)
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
        "formats" => run_formats(rest),
        "recommend" => run_recommend(rest),
        "compare" => run_compare(rest),
        "tla" => run_tla(rest),
        "lean" => run_lean(rest),
        "render" => run_render("auto", rest),
        "mermaid" => run_render("mermaid", rest),
        "json" => run_render("json", rest),
        _ if cmd.ends_with(".tla") => run_tla(&argv),
        _ if cmd.ends_with(".lean") => run_lean(&argv),
        _ if cmd == "-"
            || cmd.ends_with(".mmd")
            || cmd.ends_with(".mermaid")
            || cmd.ends_with(".json")
            || cmd.ends_with(".dot")
            || cmd.ends_with(".gv")
            || cmd.ends_with(".d2")
            || cmd.ends_with(".puml")
            || cmd.ends_with(".plantuml")
            || cmd.ends_with(".excalidraw") =>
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
