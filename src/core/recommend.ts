import {
  analyzeSectionTopology,
  escXml,
  renderEditorialSvg,
  type EditorialSection,
  type SectionTopology,
} from "./editorial-svg.ts";
import { renderErSvg, type ErDiagram } from "./er-svg.ts";
import {
  BUILTIN_PRESETS,
  type EdgeStyle,
  type LayoutDensity,
  type LayoutMode,
  type PresentationTarget,
  type ThemeMode,
} from "./profiles.ts";
import { renderSequenceSvg, type SequenceDiagram } from "./sequence-svg.ts";
import {
  renderLayerStackSvg,
  renderTimelineSvg,
  type LayerStackDiagram,
  type TimelineDiagram,
} from "./timeline-svg.ts";

export type PresentationCandidate = {
  id: string;
  label: string;
  layout: LayoutMode;
  edgeStyle: EdgeStyle;
  preset?: string;
  profile: string;
  theme: ThemeMode;
  density: LayoutDensity;
  width: number;
  height: number;
  aspectRatio: number;
  score: number;
  recommended: boolean;
  reason: string;
  tradeoff: string;
  cliFlags: string;
  svg: string;
};

export type PresentationRecommendation = {
  family: "graph" | "sequence" | "er" | "timeline" | "layers";
  target: PresentationTarget;
  topology:
    | SectionTopology
    | { count: number; summary: string };
  recommended: PresentationCandidate;
  candidates: PresentationCandidate[];
};

function findMatchingPreset(
  layout: LayoutMode,
  edgeStyle: EdgeStyle,
  profile: string,
  theme: ThemeMode,
  density: LayoutDensity,
): string | undefined {
  for (const p of Object.values(BUILTIN_PRESETS)) {
    const pLayout = p.layout ?? "flow";
    const pEdge = p.edgeStyle ?? "rounded";
    if (
      pLayout === layout &&
      pEdge === edgeStyle &&
      p.profile === profile &&
      p.theme === theme &&
      p.density === density
    ) {
      return p.name;
    }
  }
  return undefined;
}

function buildCliFlags(
  preset: string | undefined,
  layout: LayoutMode,
  edgeStyle: EdgeStyle,
  profile: string,
  theme: ThemeMode,
  density: LayoutDensity,
): string {
  if (preset) return `--preset ${preset}`;
  const parts = [
    `--layout ${layout}`,
    `--edge-style ${edgeStyle}`,
    `--profile ${profile}`,
    `--theme ${theme}`,
    `--density ${density}`,
  ];
  return parts.join(" ");
}

function scoreAspectCloseTo(ratio: number, ideal: number): number {
  const diff = Math.abs(Math.log2(Math.max(0.2, ratio) / ideal));
  return Math.max(0, Math.round(32 - diff * 18));
}

export function recommendGraphPresentation(
  section: EditorialSection,
  target: PresentationTarget = "auto",
  _sourceLabel?: string,
): PresentationRecommendation {
  const topo = analyzeSectionTopology(section);
  const darkTarget = target === "dark" || target === "slides";
  const printTarget = target === "print";
  const defaultDensity: LayoutDensity =
    topo.nodeCount >= 8 || printTarget || darkTarget || target === "doc" ? "compact" : "balanced";
  const flowProfile = printTarget
    ? "paper-mono"
    : target === "slides"
      ? "nord-frost"
      : target === "dark"
        ? "c4-classic"
        : target === "report"
          ? "editorial-warm"
          : topo.zoneCount > 0
            ? "c4-classic"
            : "default";
  const flowTheme: ThemeMode = darkTarget ? "dark" : "light";
  const stageProfile = printTarget ? "paper-mono" : darkTarget ? "blueprint" : "default";
  const stageTheme: ThemeMode = printTarget ? "light" : darkTarget ? "dark" : "light";

  type DraftSpec = {
    id: string;
    label: string;
    layout: LayoutMode;
    edgeStyle: EdgeStyle;
    profile: string;
    theme: ThemeMode;
    density: LayoutDensity;
  };

  const specs: DraftSpec[] = [
    {
      id: "flow-rounded",
      label: "Flow · Rounded",
      layout: "flow",
      edgeStyle: "rounded",
      profile: flowProfile,
      theme: flowTheme,
      density: target === "report" && topo.nodeCount < 14 ? "balanced" : defaultDensity,
    },
    {
      id: "bands-sharp",
      label: darkTarget ? "Circuit Bands · Sharp" : "Stage Bands · Sharp",
      layout: "bands",
      edgeStyle: "sharp",
      profile: stageProfile,
      theme: stageTheme,
      density: "compact",
    },
    {
      id: "columns-sharp",
      label: "Stage Columns · Sharp",
      layout: "columns",
      edgeStyle: "sharp",
      profile: printTarget ? "paper-mono" : target === "slides" ? "nord-frost" : stageProfile,
      theme: stageTheme,
      density: "compact",
    },
  ];

  if (topo.nodeCount <= 12) {
    specs.push({
      id: "flow-curved",
      label: "Flow · Curved",
      layout: "flow",
      edgeStyle: "curved",
      profile: flowProfile,
      theme: flowTheme,
      density: "compact",
    });
  }

  if (!darkTarget && !printTarget && topo.nodeCount >= 10) {
    specs.push({
      id: "circuit",
      label: "Circuit Dark · Bands",
      layout: "bands",
      edgeStyle: "sharp",
      profile: "blueprint",
      theme: "dark",
      density: "compact",
    });
  }

  const seen = new Set<string>();
  const rendered: Array<{
    spec: DraftSpec;
    svg: string;
    width: number;
    height: number;
    aspectRatio: number;
  }> = [];

  for (const spec of specs) {
    const key = `${spec.layout}|${spec.edgeStyle}|${spec.profile}|${spec.theme}|${spec.density}`;
    if (seen.has(key)) continue;
    seen.add(key);
    const out = renderEditorialSvg([section], spec.id, {
      layout: spec.layout,
      edgeStyle: spec.edgeStyle,
      profile: spec.profile,
      theme: spec.theme,
      density: spec.density,
    });
    rendered.push({
      spec,
      svg: out.svg,
      width: out.width,
      height: out.height,
      aspectRatio: Number((out.width / Math.max(1, out.height)).toFixed(2)),
    });
  }

  const flowBaseline = rendered[0];
  const flowW = flowBaseline.width;

  const scored: PresentationCandidate[] = rendered.map(({ spec, svg, width, height, aspectRatio }) => {
    const preset = findMatchingPreset(
      spec.layout,
      spec.edgeStyle,
      spec.profile,
      spec.theme,
      spec.density,
    );
    const cliFlags = buildCliFlags(
      preset,
      spec.layout,
      spec.edgeStyle,
      spec.profile,
      spec.theme,
      spec.density,
    );
    const widthSavedPct = Math.round(((flowW - width) / Math.max(1, flowW)) * 100);
    let score = 50;
    let reason = "";
    let tradeoff = "";

    if (spec.layout === "flow" && spec.edgeStyle === "rounded") {
      reason =
        topo.maxZoneDepth >= 2
          ? `Preserves all ${topo.zoneCount} nested C4 boundary envelopes (L1-L${topo.maxZoneDepth}) in left-to-right Sugiyama order.`
          : `Natural topological flow (${width}x${height}px) with clean back-edge highways and opposing 0-bend ports.`;
      tradeoff =
        flowW > 1800
          ? `Wide canvas (${width}px) requires horizontal scroll in docs or narrow viewports.`
          : "Uses soft 10px arcs rather than crisp 90-degree corridor turns.";
    } else if (spec.layout === "bands") {
      const saveStr = widthSavedPct > 0 ? `${widthSavedPct}% narrower than flow (` : "Compact stacked stage width (";
      reason = `${saveStr}${width}x${height}px) with horizontal inter-band corridors and 90-degree elbows.`;
      tradeoff =
        topo.maxZoneDepth >= 2
          ? "Flattens deep L1/L2/L3 nested containers into sequential stage bands."
          : `Increases vertical height (${height}px) on multi-stage pipelines.`;
    } else if (spec.layout === "columns") {
      const saveStr =
        widthSavedPct > 0
          ? `${widthSavedPct}% narrower width (${width}x${height}px)`
          : `${width}x${height}px landscape frame`;
      reason = `Uniform-height side-by-side stage columns in ${saveStr} with crisp vertical corridor channels.`;
      tradeoff =
        topo.maxZoneDepth >= 2
          ? "Groups into column stages instead of nested L1/L2/L3 envelopes; widest after flow."
          : `Wider horizontal footprint (${width}px) than stacked bands.`;
    } else {
      reason = `Smooth spline S-curves and generous highway arcs across ${topo.nodeCount} nodes.`;
      tradeoff = "Avoids strict 90-degree grid corridors; less architectural than sharp/rounded.";
    }

    if (target === "doc") {
      if (spec.layout === "bands") score += flowW > 1350 ? 48 : 18;
      if (spec.layout === "flow") score += flowW <= 1150 ? 46 : flowW <= 1450 ? 22 : -15;
      if (spec.layout === "columns") score += width <= 1300 ? 24 : 4;
      if (spec.edgeStyle === "curved") score -= 6;
    } else if (target === "report") {
      if (spec.layout === "bands") score += flowW > 1600 ? 46 : 16;
      if (spec.layout === "flow" && spec.edgeStyle === "rounded") {
        score += flowW <= 1450 ? 48 : 14;
      }
      if (spec.layout === "columns") score += width <= 1550 ? 22 : 8;
    } else if (target === "slides") {
      if (spec.theme === "dark") score += 22;
      if (spec.layout === "columns") score += 16;
      score += scoreAspectCloseTo(aspectRatio, 1.78);
      if (spec.layout === "bands" && aspectRatio < 1) score -= 18;
    } else if (target === "print") {
      if (spec.profile === "paper-mono") score += 26;
      if (spec.layout === "bands") score += flowW > 1650 ? 38 : 14;
      if (spec.layout === "flow" && spec.edgeStyle === "rounded") score += flowW <= 1650 ? 36 : 8;
      if (spec.layout === "columns") score += width <= 1500 ? 18 : 2;
    } else if (target === "wide") {
      if (spec.layout === "flow" && spec.edgeStyle === "rounded") score += 45;
      if (spec.layout === "columns") score += 28;
      if (spec.layout === "bands") score += 6;
    } else if (target === "dark") {
      if (spec.theme === "dark") score += 28;
      if (spec.layout === "bands") score += flowW > 1650 ? 34 : 10;
      if (spec.layout === "flow" && spec.edgeStyle === "rounded") score += flowW <= 1650 ? 32 : 12;
      if (spec.layout === "columns") score += 20;
    } else {
      // auto target: balance page readability with nested C4 preservation
      if (flowW <= 1450) {
        if (spec.layout === "flow" && spec.edgeStyle === "rounded") score += 45;
        if (spec.layout === "columns") score += 24;
        if (spec.layout === "bands") score += 18;
      } else if (topo.maxZoneDepth >= 2) {
        if (spec.layout === "flow" && spec.edgeStyle === "rounded") score += 44;
        if (spec.layout === "bands" && spec.theme !== "dark") score += 36;
        if (spec.layout === "columns") score += 26;
      } else {
        if (spec.layout === "bands" && spec.theme !== "dark") score += 46;
        if (spec.layout === "columns") score += 30;
        if (spec.layout === "flow" && spec.edgeStyle === "rounded") score += 18;
      }
      if (spec.theme === "dark") score -= 8;
    }

    return {
      id: spec.id,
      label: spec.label,
      layout: spec.layout,
      edgeStyle: spec.edgeStyle,
      preset,
      profile: spec.profile,
      theme: spec.theme,
      density: spec.density,
      width,
      height,
      aspectRatio,
      score,
      recommended: false,
      reason,
      tradeoff,
      cliFlags,
      svg,
    };
  });

  scored.sort((a, b) => b.score - a.score || a.width * a.height - b.width * b.height);
  if (scored.length) scored[0].recommended = true;

  return {
    family: "graph",
    target,
    topology: topo,
    recommended: scored[0],
    candidates: scored,
  };
}

export function recommendNonGraphPresentation(
  kind: "sequence" | "er" | "timeline" | "layers",
  diagram: SequenceDiagram | ErDiagram | TimelineDiagram | LayerStackDiagram,
  target: PresentationTarget = "auto",
): PresentationRecommendation {
  const darkTarget = target === "dark" || target === "slides";
  const printTarget = target === "print";
  const profile = printTarget
    ? "paper-mono"
    : darkTarget
      ? target === "slides"
        ? "nord-frost"
        : "blueprint"
      : target === "report"
        ? "editorial-warm"
        : "default";
  const theme: ThemeMode = printTarget ? "light" : darkTarget ? "dark" : "light";

  const renderByDensity = (density: LayoutDensity) => {
    const opts = { profile, theme, density };
    if (kind === "sequence") return renderSequenceSvg(diagram as SequenceDiagram, "seq", opts);
    if (kind === "er") return renderErSvg(diagram as ErDiagram, "er", opts);
    if (kind === "timeline") return renderTimelineSvg(diagram as TimelineDiagram, "tl", opts);
    return renderLayerStackSvg(diagram as LayerStackDiagram, "lay", opts);
  };

  const compactOut = renderByDensity("compact");
  const balancedOut = renderByDensity("balanced");
  const count =
    kind === "sequence"
      ? (diagram as SequenceDiagram).events.length
      : kind === "er"
        ? (diagram as ErDiagram).entities.length
        : kind === "timeline"
          ? (diagram as TimelineDiagram).sections.length
          : (diagram as LayerStackDiagram).layers.length;

  const preferCompact =
    target === "doc" || target === "slides" || target === "print" || compactOut.width > 1200 || count >= 8;

  const candidates: PresentationCandidate[] = [
    {
      id: `${kind}-compact`,
      label: `Compact (${profile})`,
      layout: "flow",
      edgeStyle: "rounded",
      preset: findMatchingPreset("flow", "rounded", profile, theme, "compact"),
      profile,
      theme,
      density: "compact",
      width: compactOut.width,
      height: compactOut.height,
      aspectRatio: Number((compactOut.width / Math.max(1, compactOut.height)).toFixed(2)),
      score: preferCompact ? 92 : 76,
      recommended: preferCompact,
      reason: `Tighter spacing (${compactOut.width}x${compactOut.height}px) fits narrow viewports and slides.`,
      tradeoff: "Slightly tighter padding around labels and cards.",
      cliFlags: `--profile ${profile} --theme ${theme} --density compact`,
      svg: compactOut.svg,
    },
    {
      id: `${kind}-balanced`,
      label: `Balanced (${profile})`,
      layout: "flow",
      edgeStyle: "rounded",
      preset: findMatchingPreset("flow", "rounded", profile, theme, "balanced"),
      profile,
      theme,
      density: "balanced",
      width: balancedOut.width,
      height: balancedOut.height,
      aspectRatio: Number((balancedOut.width / Math.max(1, balancedOut.height)).toFixed(2)),
      score: preferCompact ? 78 : 92,
      recommended: !preferCompact,
      reason: `Generous breathing room (${balancedOut.width}x${balancedOut.height}px) for editorial reading.`,
      tradeoff: `Slightly wider (${balancedOut.width}px) than compact mode.`,
      cliFlags: `--profile ${profile} --theme ${theme} --density balanced`,
      svg: balancedOut.svg,
    },
  ].sort((a, b) => b.score - a.score);

  return {
    family: kind,
    target,
    topology: { count, summary: `${kind} (${count} primary items)` },
    recommended: candidates[0],
    candidates,
  };
}

function topologyPills(rec: PresentationRecommendation): string[] {
  if ("nodeCount" in rec.topology) {
    const t = rec.topology;
    return [
      `${t.nodeCount} nodes`,
      `${t.edgeCount} edges`,
      `${t.maxRank + 1} ranks`,
      `${t.zoneCount} zones`,
      ...(t.backEdgeCount ? [`${t.backEdgeCount} back-edges`] : []),
    ];
  }
  return [rec.topology.summary];
}

function stripXmlDecl(svg: string): string {
  return svg.replace(/^<\?xml[^>]*\?>\s*/i, "");
}

export function renderCompareHtml(
  rec: PresentationRecommendation,
  title: string,
  sourceLabel = "<input>",
): string {
  const pills = topologyPills(rec)
    .map((p) => `<span class="meta-pill">${escXml(p)}</span>`)
    .join("");
  const firstId = rec.recommended.id;

  const tabsHtml = rec.candidates
    .map((c, idx) => {
      const active = idx === 0 ? " is-active" : "";
      const star = c.recommended ? `<span class="rec-badge">★ Recommended</span>` : "";
      return `<button type="button" class="tab-btn${active}" data-tab="${escXml(c.id)}">${star}<span class="tab-title">${escXml(c.label)}</span><span class="tab-dim">${c.width}&times;${c.height}</span></button>`;
    })
    .join("\n        ");

  const panesHtml = rec.candidates
    .map((c, idx) => {
      const hidden = idx === 0 ? "" : " hidden";
      const darkCls = c.theme === "dark" ? " is-dark" : "";
      const cmd = `eleganchart render ${sourceLabel} ${c.cliFlags} --out diagram.svg`;
      return `<section class="variant-pane" data-pane="${escXml(c.id)}"${hidden}>
        <div class="decision-bar">
          <div class="decision-copy">
            <div><strong>Best for:</strong> ${escXml(c.reason)}</div>
            <div class="tradeoff"><strong>Trade-off:</strong> ${escXml(c.tradeoff)}</div>
          </div>
          <div class="cmd-box">
            <code class="cli-cmd">${escXml(cmd)}</code>
            <button type="button" class="btn small copy-btn" data-cmd="${escXml(cmd)}">Copy CLI</button>
          </div>
        </div>
        <div class="stage-canvas${darkCls}" data-fit="1">
          ${stripXmlDecl(c.svg)}
        </div>
      </section>`;
    })
    .join("\n      ");

  const gridCardsHtml = rec.candidates
    .map((c) => {
      const darkCls = c.theme === "dark" ? " is-dark" : "";
      const star = c.recommended ? `<span class="rec-badge">★ Recommended</span>` : "";
      return `<article class="grid-card${darkCls}" data-pick="${escXml(c.id)}">
        <div class="grid-card-head">
          <div>${star}<strong>${escXml(c.label)}</strong></div>
          <span class="tab-dim">${c.width}&times;${c.height}</span>
        </div>
        <div class="grid-thumb">${stripXmlDecl(c.svg)}</div>
        <div class="grid-card-foot">
          <p>${escXml(c.reason)}</p>
          <code>${escXml(c.cliFlags)}</code>
        </div>
      </article>`;
    })
    .join("\n        ");

  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>${escXml(title)} — Eleganchart Variant Picker</title>
  <style>
    :root {
      --bg: #f8fafc;
      --surface: #ffffff;
      --ink: #0f172a;
      --muted: #475569;
      --border: #cbd5e1;
      --accent: #2563eb;
      --accent-soft: #dbeafe;
      --rec-bg: #ecfdf5;
      --rec-fg: #065f46;
      --rec-border: #a7f3d0;
    }
    * { box-sizing: border-box; margin: 0; padding: 0; }
    body {
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      background: var(--bg);
      color: var(--ink);
      line-height: 1.5;
      padding: 20px 24px 48px;
    }
    .shell { max-width: 1440px; margin: 0 auto; display: flex; flex-direction: column; gap: 16px; }
    .topbar {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 12px;
      padding: 18px 22px;
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: center;
      gap: 14px;
    }
    .eyebrow {
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 11px;
      letter-spacing: 0.1em;
      text-transform: uppercase;
      color: var(--accent);
      font-weight: 700;
      margin-bottom: 4px;
    }
    h1 { font-size: 20px; font-weight: 700; margin-bottom: 6px; }
    .meta-row { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
    .meta-pill {
      font-family: ui-monospace, monospace;
      font-size: 11px;
      padding: 2px 8px;
      border-radius: 999px;
      background: #f1f5f9;
      border: 1px solid var(--border);
      color: var(--muted);
    }
    .meta-pill.target { background: var(--accent-soft); border-color: #93c5fd; color: #1e40af; font-weight: 600; }
    .actions { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
    .btn {
      font: inherit;
      font-size: 12px;
      font-weight: 600;
      padding: 7px 12px;
      border-radius: 8px;
      border: 1px solid var(--border);
      background: var(--surface);
      color: var(--ink);
      cursor: pointer;
    }
    .btn:hover { border-color: #94a3b8; background: #f8fafc; }
    .btn.primary { background: var(--accent); border-color: var(--accent); color: #ffffff; }
    .btn.primary:hover { background: #1d4ed8; }
    .btn.small { padding: 5px 10px; font-size: 11px; }
    .tabs {
      display: flex;
      flex-wrap: wrap;
      gap: 8px;
      align-items: center;
    }
    .tab-btn {
      font: inherit;
      display: inline-flex;
      align-items: center;
      gap: 7px;
      padding: 8px 12px;
      border-radius: 10px;
      border: 1px solid var(--border);
      background: var(--surface);
      color: var(--ink);
      cursor: pointer;
      font-size: 13px;
    }
    .tab-btn:hover { border-color: #94a3b8; }
    .tab-btn.is-active {
      border-color: var(--accent);
      background: var(--accent-soft);
      color: #1e3a8a;
      font-weight: 600;
    }
    .tab-dim { font-family: ui-monospace, monospace; font-size: 11px; color: var(--muted); }
    .rec-badge {
      font-size: 11px;
      font-weight: 700;
      padding: 2px 7px;
      border-radius: 999px;
      background: var(--rec-bg);
      color: var(--rec-fg);
      border: 1px solid var(--rec-border);
    }
    .decision-bar {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 12px 16px;
      margin-bottom: 12px;
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: center;
      gap: 12px;
      font-size: 13px;
    }
    .tradeoff { color: var(--muted); margin-top: 2px; }
    .cmd-box { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
    .cli-cmd, code {
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 11.5px;
      background: #f1f5f9;
      border: 1px solid var(--border);
      padding: 4px 8px;
      border-radius: 6px;
      color: #0f172a;
    }
    .stage-canvas {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 12px;
      padding: 16px;
      overflow: auto;
      display: flex;
      justify-content: center;
    }
    .stage-canvas.is-dark { background: #08121f; border-color: #1e3a5f; }
    .stage-canvas[data-fit="1"] svg { width: 100%; height: auto; max-width: 100%; min-width: 0 !important; }
    .stage-canvas[data-fit="0"] svg { width: auto; height: auto; min-width: min-content !important; }
    .grid-wrap {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(460px, 1fr));
      gap: 16px;
    }
    .grid-card {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 12px;
      overflow: hidden;
      cursor: pointer;
      display: flex;
      flex-direction: column;
    }
    .grid-card:hover { border-color: var(--accent); box-shadow: 0 4px 16px rgba(15, 23, 42, 0.08); }
    .grid-card.is-dark { background: #08121f; border-color: #1e3a5f; color: #f8fafc; }
    .grid-card-head {
      padding: 10px 14px;
      border-bottom: 1px solid var(--border);
      display: flex;
      justify-content: space-between;
      align-items: center;
      font-size: 13px;
      background: #f8fafc;
    }
    .grid-card.is-dark .grid-card-head { background: #0f1d32; border-color: #1e3a5f; color: #f8fafc; }
    .grid-card.is-dark .tab-dim { color: #cbd5e1; }
    .grid-thumb { padding: 12px; flex: 1; display: flex; align-items: center; justify-content: center; }
    .grid-thumb svg { width: 100%; height: auto; max-height: 440px; min-width: 0 !important; }
    .grid-card-foot {
      padding: 10px 14px;
      border-top: 1px solid var(--border);
      font-size: 12px;
      color: var(--muted);
      display: flex;
      flex-direction: column;
      gap: 6px;
    }
    .grid-card.is-dark .grid-card-foot { border-color: #1e3a5f; color: #cbd5e1; }
    .grid-card.is-dark code { background: #1e3a5f; border-color: #334155; color: #f8fafc; }
    [hidden] { display: none !important; }
  </style>
</head>
<body>
  <div class="shell">
    <header class="topbar">
      <div>
        <div class="eyebrow">Eleganchart &middot; Variant Selector</div>
        <h1>${escXml(title)}</h1>
        <div class="meta-row">
          <span class="meta-pill target">Target: ${escXml(rec.target)}</span>
          ${pills}
        </div>
      </div>
      <div class="actions">
        <button type="button" class="btn" id="zoomBtn">Fit Width: ON</button>
        <button type="button" class="btn primary" id="downloadBtn">Download Active SVG</button>
      </div>
    </header>

    <nav class="tabs" aria-label="Layout &amp; style variants">
      ${tabsHtml}
      <button type="button" class="tab-btn" data-tab="__all__"><span class="tab-title">All Variants Grid</span><span class="tab-dim">${rec.candidates.length}</span></button>
    </nav>

    <main>
      ${panesHtml}
      <section class="variant-pane" data-pane="__all__" hidden>
        <div class="grid-wrap">
          ${gridCardsHtml}
        </div>
      </section>
    </main>
  </div>
  <script>
    (() => {
      let activeId = ${JSON.stringify(firstId)};
      let fitWidth = true;
      const tabs = [...document.querySelectorAll('[data-tab]')];
      const panes = [...document.querySelectorAll('[data-pane]')];
      const zoomBtn = document.getElementById('zoomBtn');
      const downloadBtn = document.getElementById('downloadBtn');

      function activate(id) {
        activeId = id;
        for (const t of tabs) t.classList.toggle('is-active', t.getAttribute('data-tab') === id);
        for (const p of panes) p.hidden = p.getAttribute('data-pane') !== id;
        downloadBtn.disabled = id === '__all__';
      }

      for (const t of tabs) {
        t.addEventListener('click', () => activate(t.getAttribute('data-tab')));
      }
      const hashTab = location.hash ? location.hash.slice(1) : '';
      if (hashTab && document.querySelector('[data-tab="' + hashTab + '"]')) {
        activate(hashTab);
      }
      for (const card of document.querySelectorAll('[data-pick]')) {
        card.addEventListener('click', () => activate(card.getAttribute('data-pick')));
      }
      zoomBtn.addEventListener('click', () => {
        fitWidth = !fitWidth;
        zoomBtn.textContent = fitWidth ? 'Fit Width: ON' : 'Fit Width: OFF (100%)';
        for (const sc of document.querySelectorAll('.stage-canvas')) {
          sc.setAttribute('data-fit', fitWidth ? '1' : '0');
        }
      });
      downloadBtn.addEventListener('click', () => {
        const pane = document.querySelector('.variant-pane[data-pane="' + activeId + '"]');
        const svg = pane ? pane.querySelector('svg') : null;
        if (!svg) return;
        const xml = '<?xml version="1.0" encoding="UTF-8"?>\\n' + svg.outerHTML;
        const blob = new Blob([xml], { type: 'image/svg+xml;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = activeId + '.svg';
        document.body.appendChild(a);
        a.click();
        a.remove();
        setTimeout(() => URL.revokeObjectURL(url), 500);
      });
      for (const btn of document.querySelectorAll('.copy-btn')) {
        btn.addEventListener('click', async () => {
          const cmd = btn.getAttribute('data-cmd') || '';
          try {
            if (navigator.clipboard) {
              await navigator.clipboard.writeText(cmd);
            } else {
              const ta = document.createElement('textarea');
              ta.value = cmd;
              document.body.appendChild(ta);
              ta.select();
              document.execCommand('copy');
              ta.remove();
            }
            const old = btn.textContent;
            btn.textContent = 'Copied!';
            setTimeout(() => { btn.textContent = old; }, 1200);
          } catch {}
        });
      }
    })();
  </script>
</body>
</html>
`;
}
