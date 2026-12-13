use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use eleganchart_core::{
    parse_json_input, parse_mermaid_any, render_editorial_excalidraw, render_editorial_html,
    render_editorial_svg, Direction, EditorialEdge, EditorialNode, EditorialNodeShape, EditorialPage,
    EditorialPhaseColor, EditorialSection, EditorialTone, DiagramDocument, RenderOptions,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoldenCase {
    case: String,
    file: String,
    options: RenderOptions,
    nodes: usize,
    edges: usize,
    shapes: Vec<String>,
    width: f64,
    height: f64,
    zone_headers: usize,
}

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn render_fixture(file_rel: &str, opts: &RenderOptions) -> (usize, usize, String, f64, f64) {
    let abs = repo_root().join(file_rel);
    let raw = fs::read_to_string(&abs)
        .unwrap_or_else(|e| panic!("Failed reading fixture {}: {e}", abs.display()));

    if file_rel.ends_with(".mmd") {
        let DiagramDocument::Section(section) =
            parse_mermaid_any(&raw, None).expect("Failed parsing mermaid fixture")
        else {
            panic!("Expected graph fixture for {file_rel}");
        };
        let built = render_editorial_svg(&[section.clone()], &section.id, Some(opts))
            .expect("Failed rendering mermaid fixture");
        (section.nodes.len(), section.edges.len(), built.svg, built.width, built.height)
    } else {
        match parse_json_input(&raw).expect("Failed parsing json fixture") {
            DiagramDocument::Section(section) => {
                let built = render_editorial_svg(&[section.clone()], &section.id, Some(opts))
                    .expect("Failed rendering json section");
                (section.nodes.len(), section.edges.len(), built.svg, built.width, built.height)
            }
            DiagramDocument::Page(page) => {
                let n_cnt: usize = page.sections.iter().map(|s| s.nodes.len()).sum();
                let e_cnt: usize = page.sections.iter().map(|s| s.edges.len()).sum();
                let built = render_editorial_svg(&page.sections, "eleganchart", Some(opts))
                    .expect("Failed rendering json page");
                (n_cnt, e_cnt, built.svg, built.width, built.height)
            }
            _ => panic!("Expected graph JSON fixture for {file_rel}"),
        }
    }
}

fn is_two_point_axis_aligned_d(d: &str) -> Option<(f64, f64, f64, f64)> {
    let trimmed = d.trim();
    let rest = trimmed.strip_prefix('M')?.trim_start();
    let l_pos = rest.find('L')?;
    let p1 = rest[..l_pos].trim();
    let p2 = rest[l_pos + 1..].trim();
    if p2.contains(['M', 'L', 'Q', 'C', 'A', 'Z', 'z']) {
        return None;
    }
    let mut it1 = p1.split_whitespace();
    let x1: f64 = it1.next()?.parse().ok()?;
    let y1: f64 = it1.next()?.parse().ok()?;
    if it1.next().is_some() {
        return None;
    }
    let mut it2 = p2.split_whitespace();
    let x2: f64 = it2.next()?.parse().ok()?;
    let y2: f64 = it2.next()?.parse().ok()?;
    if it2.next().is_some() {
        return None;
    }
    if (x1 - x2).abs() < 1e-6 || (y1 - y2).abs() < 1e-6 {
        Some((x1, y1, x2, y2))
    } else {
        None
    }
}

fn extract_edge_stroke_paths(svg: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel) = svg[cursor..].find("<g class=\"edge ") {
        let g_start = cursor + rel;
        let Some(g_end_rel) = svg[g_start..].find("</g>") else {
            break;
        };
        let block = &svg[g_start..g_start + g_end_rel];
        let to_id = block
            .split("data-to=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap_or("")
            .to_string();
        if let Some(stroke_pos) = block.find("class=\"edge-stroke\"") {
            let before_stroke = &block[..stroke_pos];
            if let Some(d_start) = before_stroke.rfind(" d=\"") {
                let val_start = d_start + 4;
                if let Some(d_end) = before_stroke[val_start..].find('"') {
                    let d = before_stroke[val_start..val_start + d_end].to_string();
                    out.push((to_id, d));
                }
            }
        }
        cursor = g_start + g_end_rel + 4;
    }
    out
}

fn parse_f64_attr(tag: &str, name: &str) -> Option<f64> {
    let pat = format!("{name}=\"");
    let start = tag.find(&pat)? + pat.len();
    let end = tag[start..].find('"')?;
    tag[start..start + end].parse().ok()
}

#[derive(Clone, Copy)]
struct BoxRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[derive(Clone, Copy)]
struct SegLine {
    edge_idx: usize,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

fn seg_hits_box(s: SegLine, r: BoxRect, inset: f64) -> bool {
    let rx1 = r.x + inset;
    let rx2 = r.x + r.w - inset;
    let ry1 = r.y + inset;
    let ry2 = r.y + r.h - inset;
    if rx1 >= rx2 || ry1 >= ry2 {
        return false;
    }
    if (s.y1 - s.y2).abs() < 0.5 {
        if s.y1 <= ry1 || s.y1 >= ry2 {
            return false;
        }
        let lo = s.x1.min(s.x2);
        let hi = s.x1.max(s.x2);
        hi > rx1 && lo < rx2
    } else if (s.x1 - s.x2).abs() < 0.5 {
        if s.x1 <= rx1 || s.x1 >= rx2 {
            return false;
        }
        let lo = s.y1.min(s.y2);
        let hi = s.y1.max(s.y2);
        hi > ry1 && lo < ry2
    } else {
        false
    }
}

fn boxes_overlap(a: BoxRect, b: BoxRect, pad: f64) -> bool {
    a.x + pad < b.x + b.w
        && a.x + a.w > b.x + pad
        && a.y + pad < b.y + b.h
        && a.y + a.h > b.y + pad
}

fn audit_svg_geometry(svg: &str) -> (usize, usize, usize, usize, usize, usize) {
    let mut tot_collinear = 0usize;
    let mut tot_piercing = 0usize;
    let mut tot_cross = 0usize;
    let mut tot_pill_pill = 0usize;
    let mut tot_pill_node = 0usize;
    let mut tot_dropped = 0usize;

    let parts: Vec<&str> = svg.split("<svg ").collect();
    let sections: Vec<String> = if parts.len() > 2 {
        parts[2..].iter().map(|p| format!("<svg {p}")).collect()
    } else if parts.len() == 2 {
        vec![format!("<svg {}", parts[1])]
    } else {
        vec![svg.to_string()]
    };

    for sec in sections {
        let mut clip_rects: Vec<BoxRect> = Vec::new();
        let mut cpos = 0usize;
        while let Some(rel) = sec[cpos..].find("<clipPath id=\"") {
            let s = cpos + rel;
            let Some(end_rel) = sec[s..].find("/>") else { break };
            let tag = &sec[s..s + end_rel + 2];
            if tag.contains("clip-") {
                if let (Some(x), Some(y), Some(w), Some(h)) = (
                    parse_f64_attr(tag, "x"),
                    parse_f64_attr(tag, "y"),
                    parse_f64_attr(tag, "width"),
                    parse_f64_attr(tag, "height"),
                ) {
                    clip_rects.push(BoxRect { x, y, w, h });
                }
            }
            cpos = s + end_rel + 2;
        }

        let mut node_ids: Vec<String> = Vec::new();
        let mut npos = 0usize;
        while let Some(rel) = sec[npos..].find("<g class=\"node ") {
            let s = npos + rel;
            let Some(end_rel) = sec[s..].find('>') else { break };
            let tag = &sec[s..s + end_rel + 1];
            if let Some(id_start) = tag.find("data-id=\"") {
                let rest = &tag[id_start + 9..];
                if let Some(id_end) = rest.find('"') {
                    node_ids.push(rest[..id_end].to_string());
                }
            }
            npos = s + end_rel + 1;
        }
        let nodes: Vec<(String, BoxRect)> = node_ids
            .into_iter()
            .enumerate()
            .map(|(i, id)| (id, clip_rects.get(i).copied().unwrap_or(BoxRect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 })))
            .collect();

        let mut pills: Vec<BoxRect> = Vec::new();
        let mut ppos = 0usize;
        while let Some(rel) = sec[ppos..].find("<rect class=\"pill-bg\"") {
            let s = ppos + rel;
            let Some(end_rel) = sec[s..].find("/>") else { break };
            let tag = &sec[s..s + end_rel + 2];
            if let (Some(x), Some(y), Some(w), Some(h)) = (
                parse_f64_attr(tag, "x"),
                parse_f64_attr(tag, "y"),
                parse_f64_attr(tag, "width"),
                parse_f64_attr(tag, "height"),
            ) {
                pills.push(BoxRect { x, y, w, h });
            }
            ppos = s + end_rel + 2;
        }
        for i in 0..pills.len() {
            for j in (i + 1)..pills.len() {
                if boxes_overlap(pills[i], pills[j], 1.0) {
                    tot_pill_pill += 1;
                }
            }
            for (_, nr) in &nodes {
                if nr.w > 0.0 && boxes_overlap(pills[i], *nr, 1.0) {
                    tot_pill_node += 1;
                }
            }
        }

        let mut labeled = 0usize;
        let mut segs: Vec<(String, String, SegLine)> = Vec::new();
        let mut epos = 0usize;
        let mut e_idx = 0usize;
        while let Some(rel) = sec[epos..].find("<g class=\"edge ") {
            let s = epos + rel;
            let Some(end_rel) = sec[s..].find("</g>") else { break };
            let block = &sec[s..s + end_rel];
            if block.contains("<title>") {
                labeled += 1;
            }
            let from_id = block
                .split("data-from=\"")
                .nth(1)
                .and_then(|v| v.split('"').next())
                .unwrap_or("")
                .to_string();
            let to_id = block
                .split("data-to=\"")
                .nth(1)
                .and_then(|v| v.split('"').next())
                .unwrap_or("")
                .to_string();
            if let Some(stroke_pos) = block.find("class=\"edge-stroke\"") {
                let before = &block[..stroke_pos];
                if let Some(ds) = before.rfind(" d=\"") {
                    let vs = ds + 4;
                    if let Some(de) = before[vs..].find('"') {
                        let d = &before[vs..vs + de];
                        let toks: Vec<&str> = d.split_whitespace().collect();
                        let mut ti = 0usize;
                        let mut cx = 0.0_f64;
                        let mut cy = 0.0_f64;
                        while ti < toks.len() {
                            let cmd = toks[ti];
                            ti += 1;
                            match cmd {
                                "M" => {
                                    if ti + 1 < toks.len() {
                                        cx = toks[ti].parse().unwrap_or(cx);
                                        cy = toks[ti + 1].parse().unwrap_or(cy);
                                        ti += 2;
                                    }
                                }
                                "L" => {
                                    if ti + 1 < toks.len() {
                                        let nx: f64 = toks[ti].parse().unwrap_or(cx);
                                        let ny: f64 = toks[ti + 1].parse().unwrap_or(cy);
                                        ti += 2;
                                        if (nx - cx).hypot(ny - cy) > 4.0 {
                                            segs.push((
                                                from_id.clone(),
                                                to_id.clone(),
                                                SegLine { edge_idx: e_idx, x1: cx, y1: cy, x2: nx, y2: ny },
                                            ));
                                        }
                                        cx = nx;
                                        cy = ny;
                                    }
                                }
                                "Q" => {
                                    if ti + 3 < toks.len() {
                                        cx = toks[ti + 2].parse().unwrap_or(cx);
                                        cy = toks[ti + 3].parse().unwrap_or(cy);
                                        ti += 4;
                                    }
                                }
                                "C" => {
                                    if ti + 5 < toks.len() {
                                        cx = toks[ti + 4].parse().unwrap_or(cx);
                                        cy = toks[ti + 5].parse().unwrap_or(cy);
                                        ti += 6;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            e_idx += 1;
            epos = s + end_rel + 4;
        }
        tot_dropped += labeled.saturating_sub(pills.len());

        for (fid, tid, s) in &segs {
            for (nid, nr) in &nodes {
                if nr.w > 0.0 && nid != fid && nid != tid && seg_hits_box(*s, *nr, 3.0) {
                    tot_piercing += 1;
                }
            }
        }
        for i in 0..segs.len() {
            let a = segs[i].2;
            let a_h = (a.y1 - a.y2).abs() < 0.5;
            let a_v = (a.x1 - a.x2).abs() < 0.5;
            for j in (i + 1)..segs.len() {
                let b = segs[j].2;
                if a.edge_idx == b.edge_idx {
                    continue;
                }
                let b_h = (b.y1 - b.y2).abs() < 0.5;
                let b_v = (b.x1 - b.x2).abs() < 0.5;
                if a_h && b_h && (a.y1 - b.y1).abs() < 2.0 {
                    let lo = a.x1.min(a.x2).max(b.x1.min(b.x2));
                    let hi = a.x1.max(a.x2).min(b.x1.max(b.x2));
                    if hi - lo > 6.0 {
                        tot_collinear += 1;
                    }
                } else if a_v && b_v && (a.x1 - b.x1).abs() < 2.0 {
                    let lo = a.y1.min(a.y2).max(b.y1.min(b.y2));
                    let hi = a.y1.max(a.y2).min(b.y1.max(b.y2));
                    if hi - lo > 6.0 {
                        tot_collinear += 1;
                    }
                } else if a_h && b_v {
                    if b.x1 > a.x1.min(a.x2) + 2.0
                        && b.x1 < a.x1.max(a.x2) - 2.0
                        && a.y1 > b.y1.min(b.y2) + 2.0
                        && a.y1 < b.y1.max(b.y2) - 2.0
                    {
                        tot_cross += 1;
                    }
                } else if a_v && b_h {
                    if a.x1 > b.x1.min(b.x2) + 2.0
                        && a.x1 < b.x1.max(b.x2) - 2.0
                        && b.y1 > a.y1.min(a.y2) + 2.0
                        && b.y1 < a.y1.max(a.y2) - 2.0
                    {
                        tot_cross += 1;
                    }
                }
            }
        }
    }

    (tot_collinear, tot_piercing, tot_cross, tot_pill_pill, tot_pill_node, tot_dropped)
}

#[test]
fn golden_manifest_parity() {
    let manifest_raw = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden_manifest.json"),
    )
    .expect("Failed reading golden_manifest.json");
    let cases: Vec<GoldenCase> =
        serde_json::from_str(&manifest_raw).expect("Failed parsing golden_manifest.json");
    assert_eq!(cases.len(), 12);

    let mut golden_crossings_total = 0usize;
    for tc in &cases {
        let (node_cnt, edge_cnt, svg, width, height) = render_fixture(&tc.file, &tc.options);
        assert_eq!(
            node_cnt,
            tc.nodes,
            "node count mismatch on {}",
            tc.case
        );
        assert_eq!(
            edge_cnt,
            tc.edges,
            "edge count mismatch on {}",
            tc.case
        );
        assert!(
            width > 0.0
                && width <= tc.width + 80.0
                && height > 0.0
                && height <= tc.height + 80.0,
            "dimension out of bounds on {}: got {}x{}, baseline {}x{}",
            tc.case,
            width,
            height,
            tc.width,
            tc.height
        );

        let (collinear, piercing, cross, pp, pn, dropped) = audit_svg_geometry(&svg);
        assert_eq!(collinear, 0, "{} has collinear overlaps", tc.case);
        assert_eq!(piercing, 0, "{} has node piercings", tc.case);
        assert_eq!(pp, 0, "{} has pill-pill overlaps", tc.case);
        assert_eq!(pn, 0, "{} has pill-node overlaps", tc.case);
        assert_eq!(dropped, 0, "{} dropped labels", tc.case);
        golden_crossings_total += cross;

        assert!(svg.starts_with("<?xml version=\"1.0\""));
        assert!(svg.contains("</svg>"));
        assert!(!svg.contains("NaN") && !svg.contains("Infinity"));
        assert!(
            !svg.contains("var(--sc-text)"),
            "{} must never emit undefined var(--sc-text)",
            tc.case
        );

        let zh_count = svg.matches("<g class=\"zone-header\"").count();
        assert_eq!(
            zh_count, tc.zone_headers,
            "zone header count mismatch on {}",
            tc.case
        );
        if zh_count > 0 {
            let parts: Vec<&str> = svg.split("<svg ").collect();
            let blocks: Vec<&str> = if parts.len() > 2 {
                parts[2..].to_vec()
            } else {
                parts[1..].to_vec()
            };
            for (bi, blk) in blocks.iter().enumerate() {
                if let (Some(last_edge_pos), Some(first_zh_pos)) = (
                    blk.rfind("<g class=\"edge "),
                    blk.find("<g class=\"zone-header\""),
                ) {
                    assert!(
                        first_zh_pos > last_edge_pos,
                        "{} section {bi}: zone-header must be emitted after edges for opaque z-order",
                        tc.case
                    );
                }
            }
        }

        for shape in &tc.shapes {
            let needle = format!("data-shape=\"{shape}\"");
            assert!(
                svg.contains(&needle),
                "{} missing expected shape {}",
                tc.case,
                shape
            );
        }
    }
    assert!(
        golden_crossings_total <= 45,
        "Expected golden crossings <= 45 (baseline 137, round-1 53), got {golden_crossings_total}"
    );
}

#[test]
fn checkout_bands_and_columns_alignment_invariants() {
    let bands_opts = RenderOptions {
        layout: Some("bands".to_string()),
        edge_style: Some("sharp".to_string()),
        density: Some("compact".to_string()),
        theme: Some("light".to_string()),
        ..Default::default()
    };
    let (_, _, bands_svg, w, h) = render_fixture("examples/checkout.mmd", &bands_opts);
    assert_eq!((w, h), (560.0, 810.0));
    let bands_paths = extract_edge_stroke_paths(&bands_svg);
    let straight_count = bands_paths
        .iter()
        .filter(|(_, d)| is_two_point_axis_aligned_d(d).is_some())
        .count();
    assert!(
        straight_count >= 5,
        "Expected >= 5 straight snapped arrows on checkout bands+sharp, got {straight_count}"
    );

    let cols_opts = RenderOptions {
        layout: Some("columns".to_string()),
        edge_style: Some("sharp".to_string()),
        density: Some("compact".to_string()),
        theme: Some("light".to_string()),
        ..Default::default()
    };
    let (_, _, cols_svg, cw, ch) = render_fixture("examples/checkout.mmd", &cols_opts);
    assert_eq!((cw, ch), (1264.0, 404.0));
    let cols_paths = extract_edge_stroke_paths(&cols_svg);
    let locked_edge = cols_paths
        .iter()
        .find(|(to_id, _)| to_id == "settled")
        .expect("Missing edge to settled");
    let (_, y1, _, y2) = is_two_point_axis_aligned_d(&locked_edge.1)
        .expect("Expected straight 2-point horizontal Qualify & settle arrow in columns+sharp");
    assert!(
        (y1 - y2).abs() < 1e-6,
        "Expected horizontal Qualify & settle arrow (y1={y1}, y2={y2})"
    );
}

#[test]
fn excalidraw_export_invariants() {
    let cases = [
        (
            "examples/checkout.mmd",
            RenderOptions {
                preset: Some("c4".into()),
                ..Default::default()
            },
            6usize,
            8usize,
        ),
        (
            "examples/extreme/c4-fintech-mega.mmd",
            RenderOptions {
                preset: Some("spec-columns".into()),
                ..Default::default()
            },
            22usize,
            28usize,
        ),
        (
            "examples/service.json",
            RenderOptions {
                preset: Some("formal".into()),
                ..Default::default()
            },
            5usize,
            6usize,
        ),
    ];

    for (rel_path, opts, expected_nodes, min_edges) in cases {
        let raw = fs::read_to_string(repo_root().join(rel_path)).unwrap();
        let sections = if rel_path.ends_with(".json") {
            match parse_json_input(&raw).unwrap() {
                DiagramDocument::Section(s) => vec![s],
                DiagramDocument::Page(p) => p.sections,
                _ => panic!("Expected graph JSON fixture for {rel_path}"),
            }
        } else {
            let DiagramDocument::Section(s) = parse_mermaid_any(&raw, None).unwrap() else {
                panic!("Expected graph mermaid fixture for {rel_path}");
            };
            vec![s]
        };

        let out1 = render_editorial_excalidraw(&sections, "test", Some(&opts)).unwrap();
        let out2 = render_editorial_excalidraw(&sections, "test", Some(&opts)).unwrap();
        assert_eq!(out1, out2, "{rel_path}: excalidraw output must be deterministic");
        assert!(!out1.contains("NaN") && !out1.contains("Infinity"));
        assert!(!out1.contains("var(--"), "{rel_path}: unresolved CSS var in Excalidraw JSON");

        let v: serde_json::Value = serde_json::from_str(&out1).unwrap();
        assert_eq!(v["type"], "excalidraw");
        assert_eq!(v["version"], 2);
        let elems = v["elements"].as_array().unwrap();
        let ids: BTreeSet<&str> = elems
            .iter()
            .filter_map(|e| e["id"].as_str())
            .collect();
        assert_eq!(ids.len(), elems.len(), "{rel_path}: duplicate Excalidraw element IDs");

        let actual_nodes: usize = sections.iter().map(|s| s.nodes.len()).sum();
        assert_eq!(actual_nodes, expected_nodes, "{rel_path}: expected section nodes");

        let node_count = elems
            .iter()
            .filter(|e| {
                e["id"]
                    .as_str()
                    .is_some_and(|id| id.contains("-node-") && !id.contains("-node-txt-"))
            })
            .count();
        assert_eq!(node_count, actual_nodes, "{rel_path}: nodes={node_count}");

        let arrow_count = elems
            .iter()
            .filter(|e| e["id"].as_str().is_some_and(|id| id.contains("-edge-")))
            .count();
        assert!(arrow_count >= min_edges, "{rel_path}: arrows={arrow_count}");

        for e in elems {
            if let Some(cid) = e["containerId"].as_str() {
                assert!(ids.contains(cid), "{rel_path}: missing containerId {cid}");
            }
            if let Some(sb) = e["startBinding"]["elementId"].as_str() {
                assert!(ids.contains(sb), "{rel_path}: missing startBinding {sb}");
            }
            if let Some(eb) = e["endBinding"]["elementId"].as_str() {
                assert!(ids.contains(eb), "{rel_path}: missing endBinding {eb}");
            }
        }
    }
}

#[test]
fn svg_motion_live_preset_and_svg_only_invariants() {
    let raw = fs::read_to_string(repo_root().join("examples/checkout.mmd")).unwrap();
    let DiagramDocument::Section(section) = parse_mermaid_any(&raw, None).unwrap() else {
        panic!("Expected graph");
    };

    let off_svg = render_editorial_svg(
        &[section.clone()],
        "checkout",
        Some(&RenderOptions {
            preset: Some("c4".into()),
            ..Default::default()
        }),
    )
    .unwrap()
    .svg;
    assert!(!off_svg.contains(":has("));
    assert!(!off_svg.contains("@keyframes"));

    let hover_svg = render_editorial_svg(
        &[section.clone()],
        "checkout",
        Some(&RenderOptions {
            motion: Some("hover".into()),
            ..Default::default()
        }),
    )
    .unwrap()
    .svg;
    assert!(hover_svg.contains(":has("));
    assert!(hover_svg.contains("prefers-reduced-motion: no-preference"));
    assert!(hover_svg.contains("@keyframes sc-flow-"));
    assert!(!hover_svg.contains(".edge.edge-long path.edge-stroke { stroke-dasharray: 9 5;"));
    assert!(!hover_svg.contains("<script"));

    let live_svg = render_editorial_svg(
        &[section.clone()],
        "checkout",
        Some(&RenderOptions {
            preset: Some("live".into()),
            ..Default::default()
        }),
    )
    .unwrap()
    .svg;
    assert!(live_svg.contains(":has("));
    assert!(live_svg.contains("@keyframes sc-flow-"));
    assert!(live_svg.contains("sc-dash-"));
    assert!(!live_svg.contains("<script"));

    // Motion stays SVG-only: HTML shell and Excalidraw suppress CSS motion rules even under --preset live
    let page = EditorialPage {
        title: "Checkout".into(),
        eyebrow: "TEST".into(),
        subtitle: String::new(),
        metrics: Vec::new(),
        sections: vec![section.clone()],
        cards_heading: None,
        cards_meta: None,
        cards: None,
        ledger_heading: None,
        ledger_meta: None,
        ledger: None,
        notes_heading: None,
        notes: None,
        transitions_heading: None,
        footer_left: String::new(),
        footer_right: String::new(),
    };
    let html_out = render_editorial_html(
        &page,
        Some(&RenderOptions {
            preset: Some("live".into()),
            ..Default::default()
        }),
    )
    .unwrap();
    assert!(!html_out.contains("@keyframes sc-flow-"));
    assert!(!html_out.contains("svg:has(.node:hover"));

    let exc_out = render_editorial_excalidraw(
        &[section],
        "checkout",
        Some(&RenderOptions {
            preset: Some("live".into()),
            ..Default::default()
        }),
    )
    .unwrap();
    assert!(!exc_out.contains("@keyframes"));
}

struct XorShift64(u64);

impl XorShift64 {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn gen_range(&mut self, n: usize) -> usize {
        (self.next_u64() as usize) % n
    }
}

#[test]
fn property_fuzz_40_seeded_graphs() {
    let shapes = [
        EditorialNodeShape::Box,
        EditorialNodeShape::Person,
        EditorialNodeShape::Database,
        EditorialNodeShape::Queue,
        EditorialNodeShape::Diamond,
        EditorialNodeShape::Hexagon,
        EditorialNodeShape::Subroutine,
        EditorialNodeShape::Circle,
        EditorialNodeShape::External,
    ];
    let phases = [
        EditorialPhaseColor::Blue,
        EditorialPhaseColor::Teal,
        EditorialPhaseColor::Tan,
        EditorialPhaseColor::Purple,
        EditorialPhaseColor::Yellow,
        EditorialPhaseColor::Orange,
        EditorialPhaseColor::Pink,
    ];
    let tones = [
        EditorialTone::Default,
        EditorialTone::Muted,
        EditorialTone::Focal,
        EditorialTone::Warn,
        EditorialTone::Link,
        EditorialTone::Closed,
    ];
    let layouts = ["flow", "bands", "columns"];
    let edge_styles = ["rounded", "sharp", "curved"];
    let densities = ["compact", "balanced", "spacious"];
    let themes = ["auto", "light", "dark"];

    for seed in 1u64..=40u64 {
        let mut rng = XorShift64(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5_5A5A_1234_5678);
        let node_count = 3 + rng.gen_range(20);
        let dir = if rng.gen_range(2) == 0 {
            Direction::LR
        } else {
            Direction::TD
        };

        let use_zones = rng.gen_range(3) != 0;
        let zone_pool = [
            "L1 Edge / WAF",
            "L1 Edge / API",
            "L2 Core / Compute",
            "L2 Core / Storage / Primary",
            "L2 Core / Storage / Cache",
            "L3 External",
        ];

        let mut nodes = Vec::with_capacity(node_count);
        for i in 0..node_count {
            let zone = if use_zones && rng.gen_range(5) != 0 {
                Some(zone_pool[i % zone_pool.len()].to_string())
            } else {
                None
            };
            nodes.push(EditorialNode {
                id: format!("n{i}"),
                label: if rng.gen_range(4) == 0 {
                    format!("Service Component Node {i} Alpha")
                } else {
                    format!("Node {i}")
                },
                sublabel: if rng.gen_range(2) == 0 {
                    Some(format!("Layer {}", (i % 3) + 1))
                } else {
                    None
                },
                shape: Some(shapes[rng.gen_range(shapes.len())]),
                tone: Some(tones[rng.gen_range(tones.len())]),
                phase_color: Some(phases[rng.gen_range(phases.len())]),
                start: Some(i == 0),
                end: Some(i == node_count - 1),
                zone,
                ..Default::default()
            });
        }

        let target_edges = node_count + rng.gen_range(node_count * 2);
        let mut seen_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut edges = Vec::new();
        // Ensure connected backbone
        for i in 0..(node_count - 1) {
            seen_pairs.insert((i, i + 1));
            edges.push(EditorialEdge {
                from: format!("n{i}"),
                to: format!("n{}", i + 1),
                label: Some(format!("step_{i}")),
                ..Default::default()
            });
        }
        // Add random forward, back, and self-loop edges
        for _ in 0..target_edges {
            let u = rng.gen_range(node_count);
            let v = rng.gen_range(node_count);
            if !seen_pairs.insert((u, v)) && rng.gen_range(4) != 0 {
                continue;
            }
            edges.push(EditorialEdge {
                from: format!("n{u}"),
                to: format!("n{v}"),
                label: if rng.gen_range(4) == 0 {
                    None
                } else {
                    Some(format!("ev_{u}_{v}"))
                },
                dashed: Some(u > v),
                thick: Some(rng.gen_range(5) == 0),
                ..Default::default()
            });
        }

        let sec = EditorialSection {
            id: format!("fuzz_{seed}"),
            title: Some(format!("Fuzz {seed}")),
            subtitle: None,
            direction: dir,
            diagram_kind: None,
            nodes,
            edges,
            legend: Vec::new(),
        };

        let opts = RenderOptions {
            layout: Some(layouts[(seed as usize) % layouts.len()].to_string()),
            edge_style: Some(edge_styles[(seed as usize) % edge_styles.len()].to_string()),
            density: Some(densities[(seed as usize) % densities.len()].to_string()),
            theme: Some(themes[(seed as usize) % themes.len()].to_string()),
            ..Default::default()
        };

        let built = render_editorial_svg(&[sec], "fuzz", Some(&opts))
            .unwrap_or_else(|e| panic!("Fuzz seed {seed} failed: {e}"));
        assert!(built.width.is_finite() && built.width > 0.0);
        assert!(built.height.is_finite() && built.height > 0.0);
        assert!(built.svg.starts_with("<?xml version=\"1.0\""));
        assert!(built.svg.contains("</svg>"));
        assert!(!built.svg.contains("NaN") && !built.svg.contains("Infinity"));
        assert!(!built.svg.contains("var(--sc-text)"));

        if let (Some(last_edge), Some(first_zh)) = (
            built.svg.rfind("<g class=\"edge "),
            built.svg.find("<g class=\"zone-header\""),
        ) {
            assert!(
                first_zh > last_edge,
                "Fuzz seed {seed}: zone-header rendered before edges"
            );
        }

        let (collinear, piercing, _, pp, pn, dropped) = audit_svg_geometry(&built.svg);
        assert_eq!(collinear, 0, "Fuzz seed {seed}: collinear overlaps = {collinear}");
        assert_eq!(piercing, 0, "Fuzz seed {seed}: node piercings = {piercing}");
        assert_eq!(pp, 0, "Fuzz seed {seed}: pill-pill overlaps = {pp}");
        assert_eq!(pn, 0, "Fuzz seed {seed}: pill-node overlaps = {pn}");
        assert_eq!(dropped, 0, "Fuzz seed {seed}: dropped labels = {dropped}");
    }
}

#[test]
fn mindmap_and_patternmap_graph_invariants() {
    // 1. Official Mermaid mindmap + YAML frontmatter + graph cross-links
    let mm_fm = "---\nconfig:\n  mindmap:\n    colorBy: depth\n---\nmindmap\n  root((Central))\n    Branch A --> TargetX\n      Child 1\n    Branch B\n      TargetX[Shared Target] <--> Child 1\n";
    let DiagramDocument::Section(sec_fm) = parse_mermaid_any(mm_fm, None).unwrap() else {
        panic!("Expected graph");
    };
    assert!(sec_fm.nodes.len() >= 5);
    assert!(sec_fm.edges.iter().any(|e| e.bidirectional == Some(true)));

    let mm_raw = fs::read_to_string(repo_root().join("examples/mindmap-architecture.mmd")).unwrap();
    let DiagramDocument::Section(mm_sec) = parse_mermaid_any(&mm_raw, None).unwrap() else {
        panic!("Expected graph");
    };
    let mm_svg = render_editorial_svg(
        &[mm_sec.clone()],
        "mm",
        Some(&RenderOptions {
            preset: Some("live".into()),
            ..Default::default()
        }),
    )
    .unwrap()
    .svg;
    assert!(mm_svg.contains("marker-start=\"url(#mm-0-arrow-start"));
    assert!(mm_svg.contains("@keyframes sc-flow-"));
    let (col, pierce, _, pp, pn, drop) = audit_svg_geometry(&mm_svg);
    assert_eq!((col, pierce, pp, pn, drop), (0, 0, 0, 0, 0));

    // 2. Alexander pattern semi-lattice (Concept Atlas + Organic Ink)
    assert_eq!(eleganchart_core::builtin_presets().len(), 15);
    let alex_raw = fs::read_to_string(repo_root().join("examples/pattern-alexander.mmd")).unwrap();
    let DiagramDocument::Section(alex_sec) = parse_mermaid_any(&alex_raw, None).unwrap() else {
        panic!("Expected graph");
    };
    assert_eq!(alex_sec.nodes.len(), 18);
    assert!(alex_sec.nodes.iter().any(|n| n.id == "p119" && n.label == "Arcade"));
    assert!(alex_sec.nodes.iter().any(|n| n.id == "p48" && n.label == "Housing in Between"));
    assert!(alex_sec.edges.iter().any(|e| e.bidirectional == Some(true)));

    // Mindmap default renders Concept Atlas and resolves forward labels
    assert!(mm_sec.nodes.iter().any(|n| n.id == "gw" && n.label == "API Gateway"));
    assert!(mm_sec.nodes.iter().any(|n| n.id == "auth" && n.label == "OIDC Token Auth"));
    let mm_atlas = render_editorial_svg(&[mm_sec.clone()], "mma", None).unwrap();
    assert!(mm_atlas.svg.contains("clipPath"));
    assert!(!mm_atlas.svg.contains("LEGEND"));
    let mm_ink = render_editorial_svg(
        &[mm_sec],
        "mmi",
        Some(&RenderOptions {
            preset: Some("pattern-ink".into()),
            ..Default::default()
        }),
    )
    .unwrap();
    assert!(!mm_ink.svg.contains("clipPath"));

    for preset_name in ["pattern", "pattern-ink"] {
        let opts = RenderOptions {
            preset: Some(preset_name.into()),
            ..Default::default()
        };
        let built = render_editorial_svg(&[alex_sec.clone()], "alex", Some(&opts)).unwrap();
        assert!(built.svg.contains("-arr-start-"), "Missing bidirectional marker for {preset_name}");
        assert!(!built.svg.contains("NaN") && !built.svg.contains("Infinity"));
        if preset_name == "pattern" {
            assert!(built.svg.contains("ISOLATED / BOUNDARY PEERS"));
            assert!(built.svg.contains("Pattern #119"));
        }

        let fin = eleganchart_core::editorial::atlas_layout::layout_atlas_section(
            &alex_sec,
            0,
            "alex",
            eleganchart_core::editorial::banded_layout::SectionLayoutOptions {
                theme: eleganchart_core::ThemeMode::Light,
                profile: None,
                density: eleganchart_core::LayoutDensity::Compact,
                layout: if preset_name == "pattern" {
                    eleganchart_core::LayoutMode::Atlas
                } else {
                    eleganchart_core::LayoutMode::Organic
                },
                layout_explicit: true,
                edge_style: eleganchart_core::EdgeStyle::Curved,
                motion: eleganchart_core::MotionMode::Off,
            },
            if preset_name == "pattern" {
                eleganchart_core::editorial::atlas_layout::AtlasStyle::Atlas
            } else {
                eleganchart_core::editorial::atlas_layout::AtlasStyle::OrganicInk
            },
        );
        for (i, a) in fin.all_nodes.iter().enumerate() {
            assert!(
                a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= fin.svg_w && a.y + a.h <= fin.svg_h,
                "Out of bounds node {} in alex/{preset_name}",
                a.raw.label
            );
            for b in &fin.all_nodes[i + 1..] {
                let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                assert!(
                    ox <= 0.0 || oy <= 0.0,
                    "Overlap between {} and {} in alex/{preset_name}",
                    a.raw.label,
                    b.raw.label
                );
            }
        }
    }

    let alex_exc = render_editorial_excalidraw(
        &[alex_sec],
        "alex",
        Some(&RenderOptions {
            preset: Some("pattern".into()),
            ..Default::default()
        }),
    )
    .unwrap();
    let exc_v: serde_json::Value = serde_json::from_str(&alex_exc).unwrap();
    assert!(exc_v["elements"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["startArrowhead"] == "arrow" && e["endArrowhead"] == "arrow"));

    // 3. Stratified web pattern language (Verify apostrophe fix preserves 46 distinct nodes)
    let web_raw = fs::read_to_string(repo_root().join("examples/pattern-web-strata.mmd")).unwrap();
    let DiagramDocument::Section(web_sec) = parse_mermaid_any(&web_raw, None).unwrap() else {
        panic!("Expected graph");
    };
    assert_eq!(web_sec.nodes.len(), 46);
    assert!(web_sec.nodes.iter().any(|n| n.label == "What's new"));
    assert!(web_sec.nodes.iter().any(|n| n.label == "Sitemap"));
    assert!(web_sec.nodes.iter().any(|n| n.label == "Identify"));
    let ranks = eleganchart_core::editorial::geometry::assign_ranks(
        &web_sec.nodes,
        &web_sec.edges,
        web_sec.direction,
    );
    assert!(ranks["selling_products"] < ranks["e_commerce"]);
    assert!(ranks["e_commerce"] < ranks["shopping"]);
    assert!(ranks["shopping"] < ranks["wizard"]);
    assert!(ranks["wizard"] < ranks["action_buttons"]);
    for preset_name in ["pattern", "pattern-ink"] {
        let built = render_editorial_svg(
            &[web_sec.clone()],
            "webpat",
            Some(&RenderOptions {
                preset: Some(preset_name.into()),
                ..Default::default()
            }),
        )
        .unwrap();
        assert!(!built.svg.contains("NaN") && !built.svg.contains("Infinity"));
        let fin = eleganchart_core::editorial::atlas_layout::layout_atlas_section(
            &web_sec,
            0,
            "webpat",
            eleganchart_core::editorial::banded_layout::SectionLayoutOptions {
                theme: eleganchart_core::ThemeMode::Light,
                profile: None,
                density: eleganchart_core::LayoutDensity::Compact,
                layout: if preset_name == "pattern" {
                    eleganchart_core::LayoutMode::Atlas
                } else {
                    eleganchart_core::LayoutMode::Organic
                },
                layout_explicit: true,
                edge_style: eleganchart_core::EdgeStyle::Curved,
                motion: eleganchart_core::MotionMode::Off,
            },
            if preset_name == "pattern" {
                eleganchart_core::editorial::atlas_layout::AtlasStyle::Atlas
            } else {
                eleganchart_core::editorial::atlas_layout::AtlasStyle::OrganicInk
            },
        );
        for (i, a) in fin.all_nodes.iter().enumerate() {
            assert!(
                a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= fin.svg_w && a.y + a.h <= fin.svg_h,
                "Out of bounds node {} in web/{preset_name}: ({}, {}) w={} in {}x{}",
                a.raw.label,
                a.x,
                a.y,
                a.w,
                fin.svg_w,
                fin.svg_h
            );
            for b in &fin.all_nodes[i + 1..] {
                let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                assert!(
                    ox <= 0.0 || oy <= 0.0,
                    "Overlap between {} and {} in web/{preset_name}",
                    a.raw.label,
                    b.raw.label
                );
            }
        }
    }

    // 4. Flowchart `<-->` and `&` fan-out with `&` preserved inside node labels
    let flow_txt = "flowchart LR\n  A[Client & Edge] & B --> C[API & Core] <--> D[Store]\n";
    let DiagramDocument::Section(flow_sec) = parse_mermaid_any(flow_txt, None).unwrap() else {
        panic!("Expected graph");
    };
    assert_eq!(flow_sec.nodes.len(), 4);
    assert_eq!(flow_sec.edges.len(), 3);
    assert_eq!(flow_sec.edges[2].bidirectional, Some(true));
}
