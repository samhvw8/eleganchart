use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::editorial::geometry::{analyze_section_topology, esc_xml};
use crate::editorial::render_editorial_svg;
use crate::editorial::types::{EditorialSection, SectionTopology};
use crate::profiles::{
    builtin_presets, resolve_layout_density, resolve_presentation_target, resolve_render_options,
    resolve_theme_mode, resolve_theme_profile, EdgeStyle, LayoutDensity, LayoutMode,
    PresentationTarget, ProfileSpec, RenderOptions, ThemeMode,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub density: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantMetrics {
    pub width: f64,
    pub height: f64,
    pub aspect_ratio: f64,
    pub area: f64,
    pub width_saved_pct: i64,
    pub target_fit_score: i64,
    pub aspect_score: i64,
    pub compactness_score: i64,
    pub legibility_score: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendedVariant {
    pub id: String,
    pub label: String,
    pub layout: LayoutMode,
    pub edge_style: EdgeStyle,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    pub profile: String,
    pub theme: ThemeMode,
    pub density: LayoutDensity,
    pub metrics: VariantMetrics,
    pub score: i64,
    pub recommended: bool,
    pub reason: String,
    pub tradeoff: String,
    pub cli_flags: String,
}

impl RecommendedVariant {
    pub fn to_render_options(&self) -> RenderOptions {
        RenderOptions {
            layout: Some(self.layout.as_str().to_string()),
            edge_style: Some(self.edge_style.as_str().to_string()),
            profile: Some(ProfileSpec::Name(self.profile.clone())),
            theme: Some(self.theme.as_str().to_string()),
            density: Some(self.density.as_str().to_string()),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RecommendationTopology {
    Graph(SectionTopology),
    NonGraph { count: usize, summary: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationRecommendation {
    pub family: String,
    pub target: PresentationTarget,
    pub topology: RecommendationTopology,
    pub recommended: RecommendedVariant,
    pub candidates: Vec<RecommendedVariant>,
}

struct DraftSpec {
    id: &'static str,
    label: &'static str,
    layout: LayoutMode,
    edge_style: EdgeStyle,
    profile: String,
    theme: ThemeMode,
    density: LayoutDensity,
}

impl DraftSpec {
    fn new(
        id: &'static str,
        label: &'static str,
        layout: LayoutMode,
        edge_style: EdgeStyle,
        profile: impl Into<String>,
        theme: ThemeMode,
        density: LayoutDensity,
    ) -> Self {
        Self { id, label, layout, edge_style, profile: profile.into(), theme, density }
    }
}

struct MeasuredDraft {
    spec: DraftSpec,
    width: f64,
    height: f64,
    aspect_ratio: f64,
    svg: String,
}

fn find_matching_preset(
    layout: LayoutMode,
    edge_style: EdgeStyle,
    profile: &str,
    theme: ThemeMode,
    density: LayoutDensity,
) -> Option<String> {
    for p in builtin_presets() {
        if p.layout == layout
            && p.edge_style == edge_style
            && p.profile == profile
            && p.theme == theme
            && p.density == density
        {
            return Some(p.name.to_string());
        }
    }
    None
}

fn build_cli_flags(
    preset: Option<&str>,
    layout: LayoutMode,
    edge_style: EdgeStyle,
    profile: &str,
    theme: ThemeMode,
    density: LayoutDensity,
) -> String {
    if let Some(name) = preset {
        return format!("--preset {name}");
    }
    format!(
        "--layout {} --edge-style {} --profile {} --theme {} --density {}",
        layout.as_str(),
        edge_style.as_str(),
        profile,
        theme.as_str(),
        density.as_str()
    )
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

fn score_aspect_close_to(ratio: f64, ideal: f64) -> i64 {
    let diff = (ratio.max(0.2) / ideal).log2().abs();
    (32.0 - diff * 18.0).round().max(0.0) as i64
}

fn score_target_fit(
    target: PresentationTarget,
    layout: LayoutMode,
    edge_style: EdgeStyle,
    profile: &str,
    theme: ThemeMode,
    width: f64,
    flow_w: f64,
    aspect_ratio: f64,
    max_zone_depth: usize,
) -> i64 {
    let mut score: i64 = 50;
    let is_flow = layout == LayoutMode::Flow;
    let is_rounded_flow = is_flow && edge_style == EdgeStyle::Rounded;
    let is_bands = layout == LayoutMode::Bands;
    let is_cols = layout == LayoutMode::Columns;
    match target {
        PresentationTarget::Doc => {
            if is_bands { score += if flow_w > 1350.0 { 48 } else { 18 }; }
            if is_flow { score += if flow_w <= 1150.0 { 46 } else if flow_w <= 1450.0 { 22 } else { -15 }; }
            if is_cols { score += if width <= 1300.0 { 24 } else { 4 }; }
            if edge_style == EdgeStyle::Curved { score -= 6; }
        }
        PresentationTarget::Report => {
            if is_bands { score += if flow_w > 1600.0 { 46 } else { 16 }; }
            if is_rounded_flow { score += if flow_w <= 1450.0 { 48 } else { 14 }; }
            if is_cols { score += if width <= 1550.0 { 22 } else { 8 }; }
        }
        PresentationTarget::Slides => {
            if theme == ThemeMode::Dark { score += 22; }
            if is_cols { score += 16; }
            score += score_aspect_close_to(aspect_ratio, 1.78);
            if is_bands && aspect_ratio < 1.0 { score -= 18; }
        }
        PresentationTarget::Print => {
            if profile == "paper-mono" { score += 26; }
            if is_bands { score += if flow_w > 1650.0 { 38 } else { 14 }; }
            if is_rounded_flow { score += if flow_w <= 1650.0 { 36 } else { 8 }; }
            if is_cols { score += if width <= 1500.0 { 18 } else { 2 }; }
        }
        PresentationTarget::Wide => {
            if is_rounded_flow { score += 45; }
            if is_cols { score += 28; }
            if is_bands { score += 6; }
        }
        PresentationTarget::Dark => {
            if theme == ThemeMode::Dark { score += 28; }
            if is_bands { score += if flow_w > 1650.0 { 34 } else { 10 }; }
            if is_rounded_flow { score += if flow_w <= 1650.0 { 32 } else { 12 }; }
            if is_cols { score += 20; }
        }
        PresentationTarget::Auto => {
            if flow_w <= 1450.0 {
                if is_rounded_flow { score += 45; }
                if is_cols { score += 24; }
                if is_bands { score += 18; }
            } else if max_zone_depth >= 2 {
                if is_rounded_flow { score += 44; }
                if is_bands && theme != ThemeMode::Dark { score += 36; }
                if is_cols { score += 26; }
            } else {
                if is_bands && theme != ThemeMode::Dark { score += 46; }
                if is_cols { score += 30; }
                if is_rounded_flow { score += 18; }
            }
            if theme == ThemeMode::Dark { score -= 8; }
        }
    }
    score
}

fn ideal_aspect_for_target(target: PresentationTarget) -> f64 {
    match target {
        PresentationTarget::Slides => 1.78,
        PresentationTarget::Wide => 2.2,
        PresentationTarget::Doc | PresentationTarget::Print => 1.1,
        PresentationTarget::Report | PresentationTarget::Dark | PresentationTarget::Auto => 1.45,
    }
}

fn compute_compactness_score(width: f64, width_saved_pct: i64, target: PresentationTarget) -> i64 {
    let viewport_budget = match target {
        PresentationTarget::Doc => 1200.0,
        PresentationTarget::Print => 1400.0,
        PresentationTarget::Report | PresentationTarget::Dark | PresentationTarget::Auto => 1500.0,
        PresentationTarget::Slides => 1600.0,
        PresentationTarget::Wide => 3200.0,
    };
    let overflow_penalty = ((width - viewport_budget).max(0.0) / 35.0).round() as i64;
    let savings_bonus = (width_saved_pct.max(0) / 3).min(24);
    (60 + savings_bonus - overflow_penalty).clamp(0, 100)
}

fn compute_legibility_score(
    layout: LayoutMode,
    edge_style: EdgeStyle,
    density: LayoutDensity,
    max_zone_depth: usize,
) -> i64 {
    let mut s: i64 = 70;
    if density == LayoutDensity::Balanced {
        s += 10;
    } else if density == LayoutDensity::Spacious {
        s += 14;
    }
    if layout == LayoutMode::Flow && max_zone_depth >= 2 {
        s += 16;
    }
    if edge_style == EdgeStyle::Curved {
        s -= 6;
    } else if edge_style == EdgeStyle::Sharp && matches!(layout, LayoutMode::Bands | LayoutMode::Columns) {
        s += 6;
    }
    s.clamp(0, 100)
}

pub fn recommend_graph_presentation(
    section: &EditorialSection,
    opts: &RecommendOptions,
) -> Result<PresentationRecommendation, String> {
    recommend_graph_presentation_with_svgs(section, opts).map(|(rec, _)| rec)
}

pub fn recommend_graph_presentation_with_svgs(
    section: &EditorialSection,
    opts: &RecommendOptions,
) -> Result<(PresentationRecommendation, Vec<(String, String)>), String> {
    let target = resolve_presentation_target(opts.target.as_deref())?;
    let explicit_theme = match opts.theme.as_deref() {
        Some(raw) => match resolve_theme_mode(Some(raw))? {
            ThemeMode::Auto => None,
            other => Some(other),
        },
        None => None,
    };
    let explicit_profile = match opts.profile.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim().to_string();
            resolve_theme_profile(Some(&ProfileSpec::Name(trimmed.clone())))?;
            Some(trimmed)
        }
        None => None,
    };
    let explicit_density = match opts.density.as_deref() {
        Some(raw) => Some(resolve_layout_density(Some(raw))?),
        None => None,
    };

    let topo = analyze_section_topology(section);
    let dark_target = matches!(target, PresentationTarget::Dark | PresentationTarget::Slides);
    let print_target = target == PresentationTarget::Print;
    let default_density = if topo.node_count >= 8
        || print_target
        || dark_target
        || target == PresentationTarget::Doc
    {
        LayoutDensity::Compact
    } else {
        LayoutDensity::Balanced
    };

    let flow_profile = if print_target {
        "paper-mono"
    } else if target == PresentationTarget::Slides {
        "nord-frost"
    } else if target == PresentationTarget::Dark {
        "c4-classic"
    } else if target == PresentationTarget::Report {
        "editorial-warm"
    } else if topo.zone_count > 0 {
        "c4-classic"
    } else {
        "default"
    };
    let flow_theme = if dark_target {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    let stage_profile = if print_target {
        "paper-mono"
    } else if dark_target {
        "blueprint"
    } else {
        "default"
    };
    let stage_theme = if print_target {
        ThemeMode::Light
    } else if dark_target {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };

    let mut specs = vec![
        DraftSpec::new(
            "flow-rounded",
            "Flow · Rounded",
            LayoutMode::Flow,
            EdgeStyle::Rounded,
            flow_profile,
            flow_theme,
            if target == PresentationTarget::Report && topo.node_count < 14 {
                LayoutDensity::Balanced
            } else {
                default_density
            },
        ),
        DraftSpec::new(
            "bands-sharp",
            if dark_target { "Circuit Bands · Sharp" } else { "Stage Bands · Sharp" },
            LayoutMode::Bands,
            EdgeStyle::Sharp,
            stage_profile,
            stage_theme,
            LayoutDensity::Compact,
        ),
        DraftSpec::new(
            "columns-sharp",
            "Stage Columns · Sharp",
            LayoutMode::Columns,
            EdgeStyle::Sharp,
            if print_target {
                "paper-mono"
            } else if target == PresentationTarget::Slides {
                "nord-frost"
            } else {
                stage_profile
            },
            stage_theme,
            LayoutDensity::Compact,
        ),
    ];
    if topo.node_count <= 12 {
        specs.push(DraftSpec::new(
            "flow-curved",
            "Flow · Curved",
            LayoutMode::Flow,
            EdgeStyle::Curved,
            flow_profile,
            flow_theme,
            LayoutDensity::Compact,
        ));
    }
    if !dark_target && !print_target && topo.node_count >= 10 {
        specs.push(DraftSpec::new(
            "circuit",
            "Circuit Dark · Bands",
            LayoutMode::Bands,
            EdgeStyle::Sharp,
            "blueprint",
            ThemeMode::Dark,
            LayoutDensity::Compact,
        ));
    }

    for spec in &mut specs {
        if let Some(theme) = explicit_theme {
            spec.theme = theme;
        }
        if let Some(ref profile) = explicit_profile {
            spec.profile = profile.clone();
        }
        if let Some(density) = explicit_density {
            spec.density = density;
        }
    }

    let mut seen: BTreeSet<(&'static str, &'static str, String, &'static str, &'static str)> =
        BTreeSet::new();
    let mut measured: Vec<MeasuredDraft> = Vec::with_capacity(specs.len());

    let mut filtered_specs: Vec<DraftSpec> = Vec::with_capacity(specs.len());
    for spec in specs {
        let key = (
            spec.layout.as_str(),
            spec.edge_style.as_str(),
            spec.profile.clone(),
            spec.theme.as_str(),
            spec.density.as_str(),
        );
        if seen.insert(key) {
            filtered_specs.push(spec);
        }
    }

    let make_opts = |spec: &DraftSpec| RenderOptions {
        layout: Some(spec.layout.as_str().to_string()),
        edge_style: Some(spec.edge_style.as_str().to_string()),
        profile: Some(ProfileSpec::Name(spec.profile.clone())),
        theme: Some(spec.theme.as_str().to_string()),
        density: Some(spec.density.as_str().to_string()),
        ..Default::default()
    };

    #[cfg(not(target_arch = "wasm32"))]
    let rendered: Vec<Result<(f64, f64, String), String>> = if filtered_specs.len() > 1 {
        std::thread::scope(|scope| {
            let handles: Vec<_> = filtered_specs
                .iter()
                .map(|spec| {
                    let candidate_opts = make_opts(spec);
                    let id = &section.id;
                    let sec_slice = std::slice::from_ref(section);
                    scope.spawn(move || {
                        let built = render_editorial_svg(sec_slice, id, Some(&candidate_opts))?;
                        Ok((built.width, built.height, built.svg))
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err("Candidate render thread panicked".to_string()))
                })
                .collect()
        })
    } else {
        filtered_specs
            .iter()
            .map(|spec| {
                let candidate_opts = make_opts(spec);
                let built = render_editorial_svg(
                    std::slice::from_ref(section),
                    &section.id,
                    Some(&candidate_opts),
                )?;
                Ok((built.width, built.height, built.svg))
            })
            .collect()
    };

    #[cfg(target_arch = "wasm32")]
    let rendered: Vec<Result<(f64, f64, String), String>> = filtered_specs
        .iter()
        .map(|spec| {
            let candidate_opts = make_opts(spec);
            let built = render_editorial_svg(
                std::slice::from_ref(section),
                &section.id,
                Some(&candidate_opts),
            )?;
            Ok((built.width, built.height, built.svg))
        })
        .collect();

    for (spec, res) in filtered_specs.into_iter().zip(rendered) {
        let (width, height, svg) = res?;
        let aspect_ratio = round2(width / height.max(1.0));
        measured.push(MeasuredDraft {
            spec,
            width,
            height,
            aspect_ratio,
            svg,
        });
    }

    let flow_w = measured[0].width;
    let ideal_aspect = ideal_aspect_for_target(target);
    let mut svgs_by_id: Vec<(String, String)> = Vec::with_capacity(measured.len());

    let mut scored: Vec<RecommendedVariant> = measured
        .into_iter()
        .map(|m| {
            let spec = m.spec;
            svgs_by_id.push((spec.id.to_string(), m.svg));
            let width = m.width;
            let height = m.height;
            let aspect_ratio = m.aspect_ratio;
            let area = width * height;
            let preset = find_matching_preset(
                spec.layout,
                spec.edge_style,
                &spec.profile,
                spec.theme,
                spec.density,
            );
            let cli_flags = build_cli_flags(
                preset.as_deref(),
                spec.layout,
                spec.edge_style,
                &spec.profile,
                spec.theme,
                spec.density,
            );
            let width_saved_pct = (((flow_w - width) / flow_w.max(1.0)) * 100.0).round() as i64;

            let (reason, tradeoff) = if spec.layout == LayoutMode::Flow
                && spec.edge_style == EdgeStyle::Rounded
            {
                let reason = if topo.max_zone_depth >= 2 {
                    format!("nested-c4:{}z/L{}", topo.zone_count, topo.max_zone_depth)
                } else {
                    format!("topological-flow:{width}x{height}")
                };
                let tradeoff = if flow_w > 1800.0 {
                    format!("wide-canvas:{width}px")
                } else {
                    "soft-arcs".to_string()
                };
                (reason, tradeoff)
            } else if spec.layout == LayoutMode::Bands {
                let reason = if width_saved_pct > 0 {
                    format!("compact-width:-{width_saved_pct}%/{width}x{height}")
                } else {
                    format!("compact-bands:{width}x{height}")
                };
                let tradeoff = if topo.max_zone_depth >= 2 {
                    "flattened-zones".to_string()
                } else {
                    format!("tall-vertical:{height}px")
                };
                (reason, tradeoff)
            } else if spec.layout == LayoutMode::Columns {
                let reason = if width_saved_pct > 0 {
                    format!("stage-columns:-{width_saved_pct}%/{width}x{height}")
                } else {
                    format!("stage-columns:{width}x{height}")
                };
                let tradeoff = if topo.max_zone_depth >= 2 {
                    "column-grouped".to_string()
                } else {
                    format!("wider-than-bands:{width}px")
                };
                (reason, tradeoff)
            } else {
                (
                    format!("curved-small:{}n", topo.node_count),
                    "non-orthogonal".to_string(),
                )
            };

            let score = score_target_fit(
                target,
                spec.layout,
                spec.edge_style,
                &spec.profile,
                spec.theme,
                width,
                flow_w,
                aspect_ratio,
                topo.max_zone_depth,
            );

            let aspect_score = score_aspect_close_to(aspect_ratio, ideal_aspect);
            let compactness_score = compute_compactness_score(width, width_saved_pct, target);
            let legibility_score = compute_legibility_score(
                spec.layout,
                spec.edge_style,
                spec.density,
                topo.max_zone_depth,
            );
            let target_fit_score = score;

            RecommendedVariant {
                id: spec.id.to_string(),
                label: spec.label.to_string(),
                layout: spec.layout,
                edge_style: spec.edge_style,
                preset,
                profile: spec.profile,
                theme: spec.theme,
                density: spec.density,
                metrics: VariantMetrics {
                    width,
                    height,
                    aspect_ratio,
                    area,
                    width_saved_pct,
                    target_fit_score,
                    aspect_score,
                    compactness_score,
                    legibility_score,
                },
                score,
                recommended: false,
                reason,
                tradeoff,
                cli_flags,
            }
        })
        .collect();

    scored.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.metrics.area.total_cmp(&b.metrics.area))
    });
    if let Some(first) = scored.first_mut() {
        first.recommended = true;
    }

    let recommended = scored
        .first()
        .cloned()
        .ok_or_else(|| "No layout candidates generated".to_string())?;

    Ok((
        PresentationRecommendation {
            family: "graph".to_string(),
            target,
            topology: RecommendationTopology::Graph(topo),
            recommended,
            candidates: scored,
        },
        svgs_by_id,
    ))
}

pub fn render_recommended_svgs(
    section: &EditorialSection,
    rec: &PresentationRecommendation,
) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::with_capacity(rec.candidates.len());
    for variant in &rec.candidates {
        let opts = variant.to_render_options();
        let built = render_editorial_svg(&[section.clone()], &section.id, Some(&opts))?;
        out.push((variant.id.clone(), built.svg));
    }
    Ok(out)
}

pub fn recommend_non_graph_presentation(
    kind: &str,
    width: f64,
    height: f64,
    opts: &RecommendOptions,
) -> PresentationRecommendation {
    let target = resolve_presentation_target(opts.target.as_deref()).unwrap_or_default();
    let dark_target = matches!(target, PresentationTarget::Dark | PresentationTarget::Slides);
    let print_target = target == PresentationTarget::Print;

    let default_profile = if print_target {
        "paper-mono"
    } else if dark_target {
        if target == PresentationTarget::Slides {
            "nord-frost"
        } else {
            "blueprint"
        }
    } else if target == PresentationTarget::Report {
        "editorial-warm"
    } else {
        "default"
    };
    let profile = opts
        .profile
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_profile)
        .to_string();

    let default_theme = if print_target {
        ThemeMode::Light
    } else if dark_target {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    let theme = match opts
        .theme
        .as_deref()
        .and_then(|t| resolve_theme_mode(Some(t)).ok())
    {
        Some(ThemeMode::Light) => ThemeMode::Light,
        Some(ThemeMode::Dark) => ThemeMode::Dark,
        _ => default_theme,
    };

    let compact_w = width.max(1.0);
    let compact_h = height.max(1.0);
    let balanced_w = (compact_w * 1.12).round();
    let balanced_h = (compact_h * 1.08).round();

    let explicit_density = opts
        .density
        .as_deref()
        .and_then(|d| resolve_layout_density(Some(d)).ok());
    let prefer_compact = match explicit_density {
        Some(LayoutDensity::Compact) => true,
        Some(LayoutDensity::Balanced) | Some(LayoutDensity::Spacious) => false,
        None => {
            matches!(
                target,
                PresentationTarget::Doc | PresentationTarget::Slides | PresentationTarget::Print
            ) || compact_w > 1200.0
                || compact_h > 900.0
        }
    };

    let ideal_aspect = ideal_aspect_for_target(target);
    let make_variant = |suffix: &str,
                        label_prefix: &str,
                        density: LayoutDensity,
                        w: f64,
                        h: f64,
                        width_saved_pct: i64,
                        score: i64,
                        recommended: bool,
                        legibility_score: i64,
                        reason: String,
                        tradeoff: String| {
        let aspect_ratio = round2(w / h);
        RecommendedVariant {
            id: format!("{kind}-{suffix}"),
            label: format!("{label_prefix} ({profile})"),
            layout: LayoutMode::Flow,
            edge_style: EdgeStyle::Rounded,
            preset: find_matching_preset(LayoutMode::Flow, EdgeStyle::Rounded, &profile, theme, density),
            profile: profile.clone(),
            theme,
            density,
            metrics: VariantMetrics {
                width: w,
                height: h,
                aspect_ratio,
                area: w * h,
                width_saved_pct,
                target_fit_score: score,
                aspect_score: score_aspect_close_to(aspect_ratio, ideal_aspect),
                compactness_score: compute_compactness_score(w, if suffix == "compact" { 11 } else { 0 }, target),
                legibility_score,
            },
            score,
            recommended,
            reason,
            tradeoff,
            cli_flags: format!("--profile {profile} --theme {} --density {}", theme.as_str(), density.as_str()),
        }
    };

    let compact_saved = (((balanced_w - compact_w) / balanced_w.max(1.0)) * 100.0).round() as i64;
    let compact = make_variant(
        "compact",
        "Compact",
        LayoutDensity::Compact,
        compact_w,
        compact_h,
        compact_saved,
        if prefer_compact { 92 } else { 76 },
        prefer_compact,
        76,
        format!("compact-fit:{compact_w}x{compact_h}"),
        "tight-padding".to_string(),
    );
    let balanced = make_variant(
        "balanced",
        "Balanced",
        LayoutDensity::Balanced,
        balanced_w,
        balanced_h,
        0,
        if prefer_compact { 78 } else { 92 },
        !prefer_compact,
        88,
        format!("balanced-default:{balanced_w}x{balanced_h}"),
        format!("wider-than-compact:{balanced_w}px"),
    );

    let mut candidates = vec![compact, balanced];
    candidates.sort_by(|a, b| b.score.cmp(&a.score));
    let recommended = candidates[0].clone();

    PresentationRecommendation {
        family: kind.to_string(),
        target,
        topology: RecommendationTopology::NonGraph {
            count: 0,
            summary: format!("{kind} ({}x{}px)", compact_w.round(), compact_h.round()),
        },
        recommended,
        candidates,
    }
}

fn strip_xml_decl(svg: &str) -> &str {
    let trimmed = svg.trim_start();
    if trimmed.starts_with("<?xml") {
        if let Some(end) = trimmed.find("?>") {
            return trimmed[end + 2..].trim_start();
        }
    }
    trimmed
}

fn sanitize_scope_prefix(prefix: &str) -> String {
    let mut out = String::with_capacity(prefix.len());
    for ch in prefix.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "svg".to_string()
    } else {
        out
    }
}

fn is_css_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

fn collect_svg_ids(svg: &str) -> BTreeSet<String> {
    let bytes = svg.as_bytes();
    let mut ids = BTreeSet::new();
    let mut i = 0usize;
    let mut in_tag = false;
    let mut in_style = false;
    let mut quote: Option<u8> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if in_style {
            if svg[i..].starts_with("</style>") {
                in_style = false;
                i += "</style>".len();
            } else {
                i += 1;
            }
            continue;
        }
        if !in_tag {
            if b == b'<' {
                if svg[i..].starts_with("<style") {
                    if let Some(gt) = svg[i..].find('>') {
                        in_style = true;
                        i += gt + 1;
                        continue;
                    }
                }
                in_tag = true;
            }
            i += 1;
            continue;
        }
        if b == b'>' {
            in_tag = false;
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if i > 0
            && bytes[i - 1].is_ascii_whitespace()
            && (svg[i..].starts_with("id=\"") || svg[i..].starts_with("id='"))
        {
            let q = bytes[i + 3];
            let val_start = i + 4;
            if let Some(rel_end) = svg[val_start..].find(q as char) {
                let val = &svg[val_start..val_start + rel_end];
                if !val.is_empty() {
                    ids.insert(val.to_string());
                }
                i = val_start + rel_end + 1;
                continue;
            }
        }
        i += 1;
    }

    ids
}

fn rewrite_style_block(css: &str, id_map: &BTreeMap<String, String>) -> String {
    let bytes = css.as_bytes();
    let mut out = String::with_capacity(css.len() + 64);
    let mut i = 0usize;

    while i < bytes.len() {
        if css[i..].starts_with("url(#") {
            let start = i + 5;
            if let Some(rel_end) = css[start..].find(')') {
                let raw = css[start..start + rel_end].trim();
                let clean = raw.trim_matches(|c| c == '"' || c == '\'');
                if let Some(mapped) = id_map.get(clean) {
                    out.push_str("url(#");
                    out.push_str(mapped);
                    out.push(')');
                    i = start + rel_end + 1;
                    continue;
                }
            }
        }
        if bytes[i] == b'#' {
            let mut end = i + 1;
            while end < bytes.len() && is_css_ident_char(bytes[end]) {
                end += 1;
            }
            if end > i + 1 {
                let ident = &css[i + 1..end];
                if let Some(mapped) = id_map.get(ident) {
                    out.push('#');
                    out.push_str(mapped);
                    i = end;
                    continue;
                }
            }
        }
        if css[i..].starts_with("sc-flow-") || css[i..].starts_with("sc-dash-") {
            let prefix_len = 8;
            let mut end = i + prefix_len;
            while end < bytes.len() && is_css_ident_char(bytes[end]) {
                end += 1;
            }
            let ident = &css[i + prefix_len..end];
            if let Some(mapped) = id_map.get(ident) {
                out.push_str(&css[i..i + prefix_len]);
                out.push_str(mapped);
                i = end;
                continue;
            }
        }
        let ch = css[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

pub fn scope_svg_ids(svg: &str, scope_prefix: &str) -> String {
    let body = strip_xml_decl(svg);
    let ids = collect_svg_ids(body);
    if ids.is_empty() {
        return body.to_string();
    }

    let prefix = sanitize_scope_prefix(scope_prefix);
    let id_map: BTreeMap<String, String> = ids
        .into_iter()
        .map(|id| {
            let scoped = format!("{prefix}-{id}");
            (id, scoped)
        })
        .collect();

    let bytes = body.as_bytes();
    let mut out = String::with_capacity(body.len() + id_map.len() * 16);
    let mut i = 0usize;
    let mut in_tag = false;
    let mut quote: Option<u8> = None;

    while i < bytes.len() {
        if !in_tag {
            if body[i..].starts_with("<style") {
                if let Some(gt) = body[i..].find('>') {
                    out.push_str(&body[i..i + gt + 1]);
                    let css_start = i + gt + 1;
                    if let Some(end_rel) = body[css_start..].find("</style>") {
                        let css = &body[css_start..css_start + end_rel];
                        out.push_str(&rewrite_style_block(css, &id_map));
                        out.push_str("</style>");
                        i = css_start + end_rel + "</style>".len();
                        continue;
                    }
                    i = css_start;
                    continue;
                }
            }
            if bytes[i] == b'<' {
                in_tag = true;
            }
            let ch = body[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }

        if let Some(q) = quote {
            if body[i..].starts_with("url(#") {
                let u_start = i + 5;
                if let Some(rel_end) = body[u_start..].find(')') {
                    let target = body[u_start..u_start + rel_end].trim();
                    if let Some(mapped) = id_map.get(target) {
                        out.push_str("url(#");
                        out.push_str(mapped);
                        out.push(')');
                        i = u_start + rel_end + 1;
                        continue;
                    }
                }
            }
            if bytes[i] == q {
                quote = None;
            }
            let ch = body[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }

        if bytes[i] == b'>' {
            in_tag = false;
            out.push('>');
            i += 1;
            continue;
        }

        if bytes[i] == b'"' || bytes[i] == b'\'' {
            quote = Some(bytes[i]);
            out.push(bytes[i] as char);
            i += 1;
            continue;
        }

        if i > 0 && bytes[i - 1].is_ascii_whitespace() {
            let mut handled = false;
            for (attr, is_hash) in [
                ("id=\"", false),
                ("id='", false),
                ("href=\"#", true),
                ("href='#", true),
                ("xlink:href=\"#", true),
                ("xlink:href='#", true),
            ] {
                if body[i..].starts_with(attr) {
                    let q = attr.as_bytes()[attr.len() - if is_hash { 2 } else { 1 }];
                    let v_start = i + attr.len();
                    if let Some(rel_end) = body[v_start..].find(q as char) {
                        let val = &body[v_start..v_start + rel_end];
                        out.push_str(attr);
                        out.push_str(id_map.get(val).map(String::as_str).unwrap_or(val));
                        out.push(q as char);
                        i = v_start + rel_end + 1;
                        handled = true;
                        break;
                    }
                }
            }
            if handled {
                continue;
            }
            for attr in ["aria-labelledby=\"", "aria-labelledby='"] {
                if body[i..].starts_with(attr) {
                    let q = attr.as_bytes()[attr.len() - 1];
                    let v_start = i + attr.len();
                    if let Some(rel_end) = body[v_start..].find(q as char) {
                        let mapped = body[v_start..v_start + rel_end]
                            .split_whitespace()
                            .map(|tok| id_map.get(tok).map(String::as_str).unwrap_or(tok))
                            .collect::<Vec<_>>()
                            .join(" ");
                        out.push_str(attr);
                        out.push_str(&mapped);
                        out.push(q as char);
                        i = v_start + rel_end + 1;
                        handled = true;
                        break;
                    }
                }
            }
            if handled {
                continue;
            }
        }

        let ch = body[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn topology_pills(rec: &PresentationRecommendation) -> Vec<String> {
    match &rec.topology {
        RecommendationTopology::Graph(t) => {
            let mut pills = vec![
                format!("{} nodes", t.node_count),
                format!("{} edges", t.edge_count),
                format!("{} ranks", t.max_rank + 1),
                format!("{} zones", t.zone_count),
            ];
            if t.back_edge_count > 0 {
                pills.push(format!("{} back-edges", t.back_edge_count));
            }
            pills
        }
        RecommendationTopology::NonGraph { summary, .. } => vec![summary.clone()],
    }
}

pub fn render_compare_html(
    title: &str,
    rec: &PresentationRecommendation,
    svgs: &[(String, String)],
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let resolved = resolve_render_options(options)?;
    if rec.candidates.is_empty() {
        return Err("Cannot render compare HTML with zero candidates.".to_string());
    }

    let svg_map: BTreeMap<&str, &str> = svgs
        .iter()
        .map(|(id, svg)| (id.as_str(), svg.as_str()))
        .collect();

    for c in &rec.candidates {
        if !svg_map.contains_key(c.id.as_str()) {
            return Err(format!(
                "Missing rendered SVG for variant \"{}\".",
                c.id
            ));
        }
    }

    let (initial_preview, initial_preview_label) = match resolved.theme {
        ThemeMode::Light => ("light", "Preview: Light"),
        ThemeMode::Dark => ("dark", "Preview: Dark"),
        ThemeMode::Auto => ("auto", "Preview: Auto"),
    };
    let html_theme_attr = format!(" data-preview-theme=\"{initial_preview}\"");

    let pills_html = topology_pills(rec)
        .into_iter()
        .map(|p| format!("<span class=\"meta-pill\">{}</span>", esc_xml(&p)))
        .collect::<Vec<_>>()
        .join("");
    let first_id = &rec.recommended.id;
    let source_label = "<input>";

    let mut tabs_html = String::new();
    let mut panes_html = String::new();
    let mut grid_cards_html = String::new();

    for (idx, c) in rec.candidates.iter().enumerate() {
        let raw_svg = svg_map[c.id.as_str()];
        let pane_svg = scope_svg_ids(raw_svg, &format!("cmp-{idx}-pane"));
        let grid_svg = scope_svg_ids(raw_svg, &format!("cmp-{idx}-grid"));
        let active = if idx == 0 { " is-active" } else { "" };
        let hidden = if idx == 0 { "" } else { " hidden" };
        let variant_is_dark = match resolved.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::Auto => c.theme == ThemeMode::Dark,
        };
        let dark_cls = if variant_is_dark { " is-dark" } else { "" };
        let star = if c.recommended {
            "<span class=\"rec-badge\">★ Recommended</span>"
        } else {
            ""
        };
        let cmd = format!("eleganchart render {source_label} {} --out diagram.svg", c.cli_flags);
        let theme_str = c.theme.as_str();

        let _ = writeln!(
            tabs_html,
            "        <button type=\"button\" class=\"tab-btn{active}\" data-tab=\"{}\">{star}<span class=\"tab-title\">{}</span><span class=\"tab-score\">Score {}</span><span class=\"tab-dim\">{}&times;{}</span></button>",
            esc_xml(&c.id),
            esc_xml(&c.label),
            c.score,
            c.metrics.width,
            c.metrics.height,
        );

        let _ = writeln!(
            panes_html,
            "      <section class=\"variant-pane\" data-pane=\"{}\"{hidden}>
        <div class=\"decision-bar\">
          <div class=\"decision-copy\">
            <div><strong>Best for:</strong> {}</div>
            <div class=\"tradeoff\"><strong>Trade-off:</strong> {}</div>
            <div class=\"score-row\">
              <span class=\"score-pill\">Score {}</span>
              <span>Aspect {:.2} (score {})</span>
              <span>Compactness {}</span>
              <span>Legibility {}</span>
              <span>{}&times;{}px</span>
            </div>
          </div>
          <div class=\"cmd-box\">
            <code class=\"cli-cmd\">{}</code>
            <button type=\"button\" class=\"btn small copy-btn\" data-cmd=\"{}\">Copy CLI</button>
          </div>
        </div>
        <div class=\"stage-canvas{dark_cls}\" data-fit=\"1\" data-variant-theme=\"{theme_str}\">
          {pane_svg}
        </div>
      </section>",
            esc_xml(&c.id),
            esc_xml(&c.reason),
            esc_xml(&c.tradeoff),
            c.score,
            c.metrics.aspect_ratio,
            c.metrics.aspect_score,
            c.metrics.compactness_score,
            c.metrics.legibility_score,
            c.metrics.width,
            c.metrics.height,
            esc_xml(&cmd),
            esc_xml(&cmd),
        );

        let _ = writeln!(
            grid_cards_html,
            "        <article class=\"grid-card{dark_cls}\" data-pick=\"{}\" data-variant-theme=\"{theme_str}\">
          <div class=\"grid-card-head\">
            <div>{star}<strong>{}</strong></div>
            <div class=\"grid-card-meta\"><span class=\"tab-score\">Score {}</span><span class=\"tab-dim\">{}&times;{}</span></div>
          </div>
          <div class=\"grid-thumb\">{grid_svg}</div>
          <div class=\"grid-card-foot\">
            <p>{}</p>
            <code>{}</code>
          </div>
        </article>",
            esc_xml(&c.id),
            esc_xml(&c.label),
            c.score,
            c.metrics.width,
            c.metrics.height,
            esc_xml(&c.reason),
            esc_xml(&c.cli_flags),
        );
    }

    let first_id_json = serde_json::to_string(first_id).map_err(|e| e.to_string())?;
    let initial_preview_json = serde_json::to_string(initial_preview).map_err(|e| e.to_string())?;

    Ok(format!(
        "<!doctype html>
<html lang=\"en\"{html_theme_attr}>
<head>
  <meta charset=\"utf-8\">
  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">
  <title>{title_esc} — Eleganchart Variant Picker</title>
  <style>
    :root {{ --bg: #f8fafc; --surface: #ffffff; --ink: #0f172a; --muted: #475569; --border: #cbd5e1; --accent: #2563eb; --accent-soft: #dbeafe; --rec-bg: #ecfdf5; --rec-fg: #065f46; --rec-border: #a7f3d0; }}
    html[data-preview-theme=\"dark\"] {{ --bg: #050b14; --surface: #0b1628; --ink: #f8fafc; --muted: #94a3b8; --border: #1e3a5f; --accent: #38bdf8; --accent-soft: #102a4c; --rec-bg: #064e3b; --rec-fg: #a7f3d0; --rec-border: #047857; }}
    * {{ box-sizing: border-box; margin: 0; padding: 0; }}
    body {{ font-family: -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif; background: var(--bg); color: var(--ink); line-height: 1.5; padding: 20px 24px 48px; }}
    .shell {{ max-width: 1440px; margin: 0 auto; display: flex; flex-direction: column; gap: 16px; }}
    .topbar {{ background: var(--surface); border: 1px solid var(--border); border-radius: 12px; padding: 18px 22px; display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 14px; }}
    .eyebrow {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11px; letter-spacing: 0.1em; text-transform: uppercase; color: var(--accent); font-weight: 700; margin-bottom: 4px; }}
    h1 {{ font-size: 20px; font-weight: 700; margin-bottom: 6px; }}
    .meta-row, .actions, .tabs {{ display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }}
    .meta-row {{ gap: 6px; }}
    .meta-pill {{ font-family: ui-monospace, monospace; font-size: 11px; padding: 2px 8px; border-radius: 999px; background: rgba(148, 163, 184, 0.14); border: 1px solid var(--border); color: var(--muted); }}
    .meta-pill.target {{ background: var(--accent-soft); border-color: #93c5fd; color: var(--accent); font-weight: 600; }}
    .btn {{ font: inherit; font-size: 12px; font-weight: 600; padding: 7px 12px; border-radius: 8px; border: 1px solid var(--border); background: var(--surface); color: var(--ink); cursor: pointer; }}
    .btn:hover, .tab-btn:hover {{ border-color: #94a3b8; }}
    .btn:hover {{ opacity: 0.92; }}
    .btn.primary {{ background: var(--accent); border-color: var(--accent); color: #ffffff; }}
    html[data-preview-theme=\"dark\"] .btn.primary {{ color: #050b14; }}
    .btn.small {{ padding: 5px 10px; font-size: 11px; }}
    .tab-btn {{ font: inherit; display: inline-flex; align-items: center; gap: 7px; padding: 8px 12px; border-radius: 10px; border: 1px solid var(--border); background: var(--surface); color: var(--ink); cursor: pointer; font-size: 13px; }}
    .tab-btn.is-active {{ border-color: var(--accent); background: var(--accent-soft); font-weight: 600; }}
    .tab-dim {{ font-family: ui-monospace, monospace; font-size: 11px; color: var(--muted); }}
    .tab-score, .score-pill {{ font-family: ui-monospace, monospace; font-size: 11px; font-weight: 700; padding: 1px 6px; border-radius: 6px; background: rgba(37, 99, 235, 0.12); color: var(--accent); }}
    .rec-badge {{ font-size: 11px; font-weight: 700; padding: 2px 7px; border-radius: 999px; background: var(--rec-bg); color: var(--rec-fg); border: 1px solid var(--rec-border); }}
    .decision-bar {{ background: var(--surface); border: 1px solid var(--border); border-radius: 10px; padding: 12px 16px; margin-bottom: 12px; display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 12px; font-size: 13px; }}
    .tradeoff {{ color: var(--muted); margin-top: 2px; }}
    .score-row {{ display: flex; flex-wrap: wrap; gap: 10px; align-items: center; margin-top: 6px; font-size: 11.5px; color: var(--muted); }}
    .cmd-box {{ display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }}
    .cli-cmd, code {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11.5px; background: rgba(148, 163, 184, 0.14); border: 1px solid var(--border); padding: 4px 8px; border-radius: 6px; color: var(--ink); }}
    .stage-canvas {{ background: #ffffff; border: 1px solid var(--border); border-radius: 12px; padding: 16px; overflow: auto; display: flex; justify-content: center; }}
    .stage-canvas.is-dark {{ background: #08121f; border-color: #1e3a5f; }}
    .stage-canvas[data-fit=\"1\"] svg {{ width: 100%; height: auto; max-width: 100%; min-width: 0 !important; }}
    .stage-canvas[data-fit=\"0\"] svg {{ width: auto; height: auto; min-width: min-content !important; }}
    .grid-wrap {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(460px, 1fr)); gap: 16px; }}
    .grid-card {{ background: #ffffff; border: 1px solid var(--border); border-radius: 12px; overflow: hidden; cursor: pointer; display: flex; flex-direction: column; color: #0f172a; }}
    .grid-card:hover {{ border-color: var(--accent); box-shadow: 0 4px 16px rgba(15, 23, 42, 0.08); }}
    .grid-card.is-dark {{ background: #08121f; border-color: #1e3a5f; color: #f8fafc; }}
    .grid-card-head {{ padding: 10px 14px; border-bottom: 1px solid var(--border); display: flex; justify-content: space-between; align-items: center; font-size: 13px; background: #f8fafc; }}
    .grid-card-meta {{ display: flex; align-items: center; gap: 6px; }}
    .grid-card.is-dark .grid-card-head {{ background: #0f1d32; border-color: #1e3a5f; color: #f8fafc; }}
    .grid-card.is-dark .tab-dim {{ color: #cbd5e1; }}
    .grid-thumb {{ padding: 12px; flex: 1; display: flex; align-items: center; justify-content: center; }}
    .grid-thumb svg {{ width: 100%; height: auto; max-height: 440px; min-width: 0 !important; }}
    .grid-card-foot {{ padding: 10px 14px; border-top: 1px solid var(--border); font-size: 12px; color: #475569; display: flex; flex-direction: column; gap: 6px; }}
    .grid-card.is-dark .grid-card-foot {{ border-color: #1e3a5f; color: #cbd5e1; }}
    .grid-card.is-dark code {{ background: #1e3a5f; border-color: #334155; color: #f8fafc; }}
    [hidden] {{ display: none !important; }}
  </style>
</head>
<body>
  <div class=\"shell\">
    <header class=\"topbar\">
      <div>
        <div class=\"eyebrow\">Eleganchart &middot; Variant Selector</div>
        <h1>{title_esc}</h1>
        <div class=\"meta-row\">
          <span class=\"meta-pill target\">Target: {target_esc}</span>
          {pills_html}
        </div>
      </div>
      <div class=\"actions\">
        <button type=\"button\" class=\"btn\" id=\"themeToggleBtn\">{initial_preview_label}</button>
        <button type=\"button\" class=\"btn\" id=\"zoomBtn\">Fit Width: ON</button>
        <button type=\"button\" class=\"btn primary\" id=\"downloadBtn\">Download Active SVG</button>
      </div>
    </header>

    <nav class=\"tabs\" aria-label=\"Layout &amp; style variants\">
{tabs_html}        <button type=\"button\" class=\"tab-btn\" data-tab=\"__all__\"><span class=\"tab-title\">All Variants Grid</span><span class=\"tab-dim\">{count}</span></button>
    </nav>

    <main>
{panes_html}      <section class=\"variant-pane\" data-pane=\"__all__\" hidden>
        <div class=\"grid-wrap\">
{grid_cards_html}        </div>
      </section>
    </main>
  </div>
  <script>
    (() => {{
      let activeId = {first_id_json};
      let fitWidth = true;
      let previewMode = {initial_preview_json};
      const tabs = [...document.querySelectorAll('[data-tab]')];
      const panes = [...document.querySelectorAll('[data-pane]')];
      const themeToggleBtn = document.getElementById('themeToggleBtn');
      const zoomBtn = document.getElementById('zoomBtn');
      const downloadBtn = document.getElementById('downloadBtn');

      function applyPreviewTheme(mode) {{
        previewMode = mode;
        document.documentElement.setAttribute('data-preview-theme', mode);
        themeToggleBtn.textContent = mode === 'light'
          ? 'Preview: Light'
          : mode === 'dark'
            ? 'Preview: Dark'
            : 'Preview: Auto';
        for (const host of document.querySelectorAll('.stage-canvas, .grid-card')) {{
          const own = host.getAttribute('data-variant-theme') || 'light';
          const effective = mode === 'auto' ? own : mode;
          host.classList.toggle('is-dark', effective === 'dark');
          const svg = host.querySelector('svg');
          if (svg) {{
            svg.setAttribute('data-theme', effective);
          }}
        }}
      }}

      function activate(id) {{
        activeId = id;
        for (const t of tabs) t.classList.toggle('is-active', t.getAttribute('data-tab') === id);
        for (const p of panes) p.hidden = p.getAttribute('data-pane') !== id;
        downloadBtn.disabled = id === '__all__';
      }}

      for (const t of tabs) {{
        t.addEventListener('click', () => activate(t.getAttribute('data-tab')));
      }}
      const hashTab = location.hash ? location.hash.slice(1) : '';
      if (hashTab && document.querySelector('[data-tab=\"' + hashTab + '\"]')) {{
        activate(hashTab);
      }}
      for (const card of document.querySelectorAll('[data-pick]')) {{
        card.addEventListener('click', () => activate(card.getAttribute('data-pick')));
      }}
      themeToggleBtn.addEventListener('click', () => {{
        const next = previewMode === 'auto' ? 'light' : previewMode === 'light' ? 'dark' : 'auto';
        applyPreviewTheme(next);
      }});
      zoomBtn.addEventListener('click', () => {{
        fitWidth = !fitWidth;
        zoomBtn.textContent = fitWidth ? 'Fit Width: ON' : 'Fit Width: OFF (100%)';
        for (const sc of document.querySelectorAll('.stage-canvas')) {{
          sc.setAttribute('data-fit', fitWidth ? '1' : '0');
        }}
      }});
      downloadBtn.addEventListener('click', () => {{
        const pane = document.querySelector('.variant-pane[data-pane=\"' + activeId + '\"]');
        const svg = pane ? pane.querySelector('svg') : null;
        if (!svg) return;
        const xml = '<?xml version=\"1.0\" encoding=\"UTF-8\"?>\\n' + svg.outerHTML;
        const blob = new Blob([xml], {{ type: 'image/svg+xml;charset=utf-8' }});
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = activeId + '.svg';
        document.body.appendChild(a);
        a.click();
        a.remove();
        setTimeout(() => URL.revokeObjectURL(url), 500);
      }});
      for (const btn of document.querySelectorAll('.copy-btn')) {{
        btn.addEventListener('click', async () => {{
          const cmd = btn.getAttribute('data-cmd') || '';
          try {{
            if (navigator.clipboard) {{
              await navigator.clipboard.writeText(cmd);
            }} else {{
              const ta = document.createElement('textarea');
              ta.value = cmd;
              document.body.appendChild(ta);
              ta.select();
              document.execCommand('copy');
              ta.remove();
            }}
            const old = btn.textContent;
            btn.textContent = 'Copied!';
            setTimeout(() => {{ btn.textContent = old; }}, 1200);
          }} catch {{}}
        }});
      }}
      applyPreviewTheme(previewMode);
    }})();
  </script>
</body>
</html>
",
        title_esc = esc_xml(title),
        target_esc = esc_xml(rec.target.as_str()),
        count = rec.candidates.len(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontends::parse_mermaid;

    const MEGA_C4_MMD: &str = include_str!("../../../examples/extreme/c4-fintech-mega.mmd");
    const CHECKOUT_MMD: &str = include_str!("../../../examples/checkout.mmd");

    fn parse_graph(src: &str) -> EditorialSection {
        parse_mermaid(src, None).expect("Failed parsing mermaid fixture")
    }

    fn opts_with_target(target: &str) -> RecommendOptions {
        RecommendOptions {
            target: Some(target.to_string()),
            ..Default::default()
        }
    }

    fn extract_all_attr_values(html: &str, attr: &str) -> Vec<String> {
        let mut out = Vec::new();
        let needle = format!("{attr}=\"");
        let bytes = html.as_bytes();
        let mut cursor = 0usize;
        while let Some(rel) = html[cursor..].find(&needle) {
            let start = cursor + rel;
            let preceded_ok = start == 0 || bytes[start - 1].is_ascii_whitespace();
            let val_start = start + needle.len();
            if let Some(end_rel) = html[val_start..].find('"') {
                if preceded_ok {
                    out.push(html[val_start..val_start + end_rel].to_string());
                }
                cursor = val_start + end_rel + 1;
            } else {
                break;
            }
        }
        out
    }

    fn extract_all_url_refs(html: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut cursor = 0usize;
        while let Some(rel) = html[cursor..].find("url(#") {
            let start = cursor + rel + 5;
            if let Some(end_rel) = html[start..].find(')') {
                out.push(html[start..start + end_rel].to_string());
                cursor = start + end_rel + 1;
            } else {
                break;
            }
        }
        out
    }

    #[test]
    fn recommend_graph_presentation_scores_targets_deterministically() {
        let mega_sec = parse_graph(MEGA_C4_MMD);
        let ck_sec = parse_graph(CHECKOUT_MMD);

        let mega_topo = analyze_section_topology(&mega_sec);
        assert_eq!(mega_topo.node_count, 22);
        assert!(mega_topo.max_zone_depth >= 3);

        // Narrow doc & HTML report prefer bands on ultra-wide multi-stage architectures
        let mega_doc = recommend_graph_presentation(&mega_sec, &opts_with_target("doc")).unwrap();
        assert_eq!(mega_doc.recommended.layout, LayoutMode::Bands);
        assert_eq!(mega_doc.recommended.edge_style, EdgeStyle::Sharp);
        assert!(mega_doc.recommended.metrics.width <= 1400.0);
        assert!(mega_doc.recommended.recommended);
        assert!(mega_doc.recommended.metrics.width_saved_pct > 0);

        let mega_report =
            recommend_graph_presentation(&mega_sec, &opts_with_target("report")).unwrap();
        assert_eq!(mega_report.recommended.layout, LayoutMode::Bands);

        // Auto preserves nested L1/L2/L3 C4 boundaries on nested graphs while listing bands & columns
        let mega_auto =
            recommend_graph_presentation(&mega_sec, &opts_with_target("auto")).unwrap();
        assert_eq!(mega_auto.recommended.layout, LayoutMode::Flow);
        assert!(mega_auto
            .candidates
            .iter()
            .any(|c| c.layout == LayoutMode::Bands));
        assert!(mega_auto
            .candidates
            .iter()
            .any(|c| c.layout == LayoutMode::Columns));
        assert!(mega_auto.candidates.len() >= 4);

        // Print uses monochrome paper-mono
        let mega_print =
            recommend_graph_presentation(&mega_sec, &opts_with_target("print")).unwrap();
        assert_eq!(mega_print.recommended.profile, "paper-mono");
        assert_eq!(mega_print.recommended.theme, ThemeMode::Light);

        // Wide prefers full flow poster
        let mega_wide =
            recommend_graph_presentation(&mega_sec, &opts_with_target("wide")).unwrap();
        assert_eq!(mega_wide.recommended.layout, LayoutMode::Flow);

        // Dark & slides pick dark theme
        let mega_dark =
            recommend_graph_presentation(&mega_sec, &opts_with_target("dark")).unwrap();
        assert_eq!(mega_dark.recommended.theme, ThemeMode::Dark);

        let mega_slides =
            recommend_graph_presentation(&mega_sec, &opts_with_target("slides")).unwrap();
        assert_eq!(mega_slides.recommended.theme, ThemeMode::Dark);
        assert!(mega_slides.recommended.metrics.aspect_score > 0);

        // Compact checkout graph stays in natural flow and offers curved/bands/columns
        let ck_auto = recommend_graph_presentation(&ck_sec, &RecommendOptions::default()).unwrap();
        assert_eq!(ck_auto.recommended.layout, LayoutMode::Flow);
        assert!(ck_auto
            .candidates
            .iter()
            .any(|c| c.layout == LayoutMode::Bands));
        assert!(ck_auto
            .candidates
            .iter()
            .any(|c| c.layout == LayoutMode::Columns));
        assert!(ck_auto
            .candidates
            .iter()
            .any(|c| c.edge_style == EdgeStyle::Curved));
    }

    #[test]
    fn recommend_graph_presentation_respects_overrides_and_rejects_invalid_options() {
        let ck_sec = parse_graph(CHECKOUT_MMD);
        let custom = recommend_graph_presentation(
            &ck_sec,
            &RecommendOptions {
                target: Some("auto".to_string()),
                theme: Some("dark".to_string()),
                profile: Some("nord-frost".to_string()),
                density: Some("spacious".to_string()),
            },
        )
        .unwrap();
        assert!(custom
            .candidates
            .iter()
            .all(|c| c.theme == ThemeMode::Dark
                && c.profile == "nord-frost"
                && c.density == LayoutDensity::Spacious));

        assert!(recommend_graph_presentation(&ck_sec, &opts_with_target("invalid")).is_err());
        assert!(recommend_graph_presentation(
            &ck_sec,
            &RecommendOptions {
                profile: Some("does-not-exist".to_string()),
                ..Default::default()
            },
        )
        .is_err());

        // Serialized JSON omits raw SVG blobs and matches camelCase schema
        let json = serde_json::to_string(&custom).unwrap();
        assert!(!json.contains("<svg"));
        assert!(json.contains("\"cliFlags\""));
        assert!(json.contains("\"widthSavedPct\""));
    }

    #[test]
    fn recommend_non_graph_presentation_covers_targets_and_dimensions() {
        let seq_rec = recommend_non_graph_presentation(
            "sequence",
            960.0,
            640.0,
            &opts_with_target("slides"),
        );
        assert_eq!(seq_rec.family, "sequence");
        assert_eq!(seq_rec.target, PresentationTarget::Slides);
        assert_eq!(seq_rec.recommended.theme, ThemeMode::Dark);
        assert_eq!(seq_rec.recommended.profile, "nord-frost");
        assert_eq!(seq_rec.recommended.density, LayoutDensity::Compact);
        assert_eq!(seq_rec.candidates.len(), 2);

        let er_rec =
            recommend_non_graph_presentation("er", 900.0, 520.0, &opts_with_target("print"));
        assert_eq!(er_rec.family, "er");
        assert_eq!(er_rec.recommended.profile, "paper-mono");
        assert_eq!(er_rec.recommended.theme, ThemeMode::Light);
        assert_eq!(er_rec.recommended.density, LayoutDensity::Compact);

        let tl_rec = recommend_non_graph_presentation(
            "timeline",
            880.0,
            420.0,
            &opts_with_target("report"),
        );
        assert_eq!(tl_rec.recommended.profile, "editorial-warm");
        assert_eq!(tl_rec.recommended.density, LayoutDensity::Balanced);

        let wide_layers = recommend_non_graph_presentation(
            "layers",
            1420.0,
            540.0,
            &RecommendOptions::default(),
        );
        assert_eq!(wide_layers.recommended.density, LayoutDensity::Compact);

        let dark_seq =
            recommend_non_graph_presentation("sequence", 800.0, 500.0, &opts_with_target("dark"));
        assert_eq!(dark_seq.recommended.profile, "blueprint");
        assert_eq!(dark_seq.recommended.theme, ThemeMode::Dark);
    }

    #[test]
    fn render_compare_html_is_offline_interactive_and_scopes_svg_ids() {
        let mega_sec = parse_graph(MEGA_C4_MMD);
        let mega_auto =
            recommend_graph_presentation(&mega_sec, &opts_with_target("auto")).unwrap();
        let svgs = render_recommended_svgs(&mega_sec, &mega_auto).unwrap();
        assert_eq!(svgs.len(), mega_auto.candidates.len());

        let html = render_compare_html("FinTech C4 <Test>", &mega_auto, &svgs, None).unwrap();
        assert!(html.contains("Eleganchart &middot; Variant Selector"));
        assert!(html.contains("FinTech C4 &lt;Test&gt;"));
        assert!(html.contains("All Variants Grid"));
        assert!(html.contains("Download Active SVG"));
        assert!(html.contains("Copy CLI"));
        assert!(html.contains("Fit Width: ON"));
        assert!(html.contains("Preview: Auto"));
        assert!(html.contains("Score "));
        assert!(html.contains("--preset "));
        assert!(!html.contains("https://fonts."));
        assert!(!html.contains("<link "));
        assert!(!html.contains("<script src="));

        // Every id attribute in the entire HTML must be unique (no collisions between variants or grid thumbs)
        let ids = extract_all_attr_values(&html, "id");
        let unique_ids: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
        assert_eq!(
            ids.len(),
            unique_ids.len(),
            "Duplicate SVG/HTML IDs detected in compare HTML"
        );
        assert!(ids.len() >= mega_auto.candidates.len() * 2);

        // Every url(#...) reference must resolve to an existing scoped id
        for ref_id in extract_all_url_refs(&html) {
            assert!(
                unique_ids.contains(ref_id.as_str()),
                "Dangling url(#{ref_id}) reference in compare HTML"
            );
        }

        // Light/dark preview option honored
        let dark_opts = RenderOptions {
            theme: Some("dark".to_string()),
            ..Default::default()
        };
        let dark_html =
            render_compare_html("FinTech Dark", &mega_auto, &svgs, Some(&dark_opts)).unwrap();
        assert!(dark_html.contains("data-preview-theme=\"dark\""));
        assert!(dark_html.contains("Preview: Dark"));

        // Missing SVG for candidate fails cleanly
        assert!(render_compare_html("FinTech", &mega_auto, &[], None).is_err());

        // Invalid render options fail cleanly
        let bad_opts = RenderOptions {
            theme: Some("neon".to_string()),
            ..Default::default()
        };
        assert!(render_compare_html("FinTech", &mega_auto, &svgs, Some(&bad_opts)).is_err());
    }

    #[test]
    fn scope_svg_ids_rewrites_ids_css_and_urls_without_touching_data_id() {
        let sample = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg id=\"ck-0-svg\" aria-labelledby=\"ck-0-svg-title ck-0-svg-desc\"><title id=\"ck-0-svg-title\">T</title><desc id=\"ck-0-svg-desc\">D</desc><defs><style>#ck-0-svg { --a: #fff; } #ck-0-svg .node:hover { opacity: 1; }</style><marker id=\"ck-0-arrow\"></marker></defs><g class=\"node\" data-id=\"ck-0-svg\"><path marker-end=\"url(#ck-0-arrow)\"/></g></svg>";
        let scoped = scope_svg_ids(sample, "cmp-1-pane");
        assert!(!scoped.starts_with("<?xml"));
        assert!(scoped.contains("id=\"cmp-1-pane-ck-0-svg\""));
        assert!(scoped.contains("aria-labelledby=\"cmp-1-pane-ck-0-svg-title cmp-1-pane-ck-0-svg-desc\""));
        assert!(scoped.contains("<title id=\"cmp-1-pane-ck-0-svg-title\">"));
        assert!(scoped.contains("#cmp-1-pane-ck-0-svg { --a: #fff; }"));
        assert!(scoped.contains("<marker id=\"cmp-1-pane-ck-0-arrow\">"));
        assert!(scoped.contains("marker-end=\"url(#cmp-1-pane-ck-0-arrow)\""));
        assert!(scoped.contains("data-id=\"ck-0-svg\""));
    }
}
