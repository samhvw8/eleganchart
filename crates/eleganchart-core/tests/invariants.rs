use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use eleganchart_core::{
    parse_json_input, parse_mermaid_any, render_editorial_svg, Direction, EditorialEdge,
    EditorialNode, EditorialNodeShape, EditorialPhaseColor, EditorialSection, EditorialTone,
    ParsedJsonInput, ParsedMermaidDiagram, RenderOptions,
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
        let ParsedMermaidDiagram::Graph(section) =
            parse_mermaid_any(&raw, None).expect("Failed parsing mermaid fixture");
        let built = render_editorial_svg(&[section.clone()], &section.id, Some(opts))
            .expect("Failed rendering mermaid fixture");
        (section.nodes.len(), section.edges.len(), built.svg, built.width, built.height)
    } else {
        match parse_json_input(&raw).expect("Failed parsing json fixture") {
            ParsedJsonInput::Section(section) => {
                let built = render_editorial_svg(&[section.clone()], &section.id, Some(opts))
                    .expect("Failed rendering json section");
                (section.nodes.len(), section.edges.len(), built.svg, built.width, built.height)
            }
            ParsedJsonInput::Page(page) => {
                let n_cnt: usize = page.sections.iter().map(|s| s.nodes.len()).sum();
                let e_cnt: usize = page.sections.iter().map(|s| s.edges.len()).sum();
                let built = render_editorial_svg(&page.sections, "eleganchart", Some(opts))
                    .expect("Failed rendering json page");
                (n_cnt, e_cnt, built.svg, built.width, built.height)
            }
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

#[test]
fn golden_manifest_parity() {
    let manifest_raw = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden_manifest.json"),
    )
    .expect("Failed reading golden_manifest.json");
    let cases: Vec<GoldenCase> =
        serde_json::from_str(&manifest_raw).expect("Failed parsing golden_manifest.json");
    assert_eq!(cases.len(), 12);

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
            (width - tc.width).abs() < 1e-6 && (height - tc.height).abs() < 1e-6,
            "dimension mismatch on {}: got {}x{}, expected {}x{}",
            tc.case,
            width,
            height,
            tc.width,
            tc.height
        );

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
    assert_eq!((cw, ch), (1264.0, 420.0));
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
    }
}
