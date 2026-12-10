import { themeProfileSvgCss } from "../profiles.ts";
import type { EditorialLegendItem, EditorialNode, EditorialPhaseColor, EditorialTone, PaletteEntry, ThemeProfile } from "./types.ts";

export const TONES: Record<EditorialTone, PaletteEntry> = {
  default: {
    fill: "var(--sc-tone-default-fill)",
    stroke: "var(--sc-tone-default-stroke)",
    text: "var(--sc-ink)",
    accent: "var(--sc-tone-default-accent)",
    subText: "var(--sc-muted)",
    pillFill: "var(--sc-tone-default-pill)",
    tagStroke: "var(--sc-tone-default-tag)",
    cssClass: "tone-default",
  },
  muted: {
    fill: "var(--sc-tone-muted-fill)",
    stroke: "var(--sc-tone-muted-stroke)",
    text: "var(--sc-ink)",
    accent: "var(--sc-tone-muted-accent)",
    subText: "var(--sc-muted)",
    pillFill: "var(--sc-tone-muted-pill)",
    tagStroke: "var(--sc-tone-muted-tag)",
    cssClass: "tone-muted",
  },
  focal: {
    fill: "var(--sc-tone-focal-fill)",
    stroke: "var(--sc-tone-focal-stroke)",
    text: "var(--sc-tone-focal-text)",
    accent: "var(--sc-tone-focal-stroke)",
    subText: "var(--sc-tone-focal-text)",
    pillFill: "var(--sc-tone-focal-pill)",
    tagStroke: "var(--sc-tone-focal-tag)",
    cssClass: "tone-focal",
  },
  warn: {
    fill: "var(--sc-tone-warn-fill)",
    stroke: "var(--sc-tone-warn-stroke)",
    text: "var(--sc-tone-warn-text)",
    accent: "var(--sc-tone-warn-stroke)",
    subText: "var(--sc-tone-warn-text)",
    pillFill: "var(--sc-tone-warn-pill)",
    tagStroke: "var(--sc-tone-warn-tag)",
    cssClass: "tone-warn",
  },
  link: {
    fill: "var(--sc-tone-link-fill)",
    stroke: "var(--sc-tone-link-stroke)",
    text: "var(--sc-tone-link-text)",
    accent: "var(--sc-tone-link-stroke)",
    subText: "var(--sc-tone-link-text)",
    pillFill: "var(--sc-tone-link-pill)",
    tagStroke: "var(--sc-tone-link-tag)",
    cssClass: "tone-link",
  },
  closed: {
    fill: "var(--sc-tone-closed-fill)",
    stroke: "var(--sc-tone-closed-stroke)",
    text: "var(--sc-tone-closed-text)",
    accent: "var(--sc-tone-closed-stroke)",
    subText: "var(--sc-tone-closed-text)",
    pillFill: "var(--sc-tone-closed-pill)",
    tagStroke: "var(--sc-tone-closed-tag)",
    cssClass: "tone-closed",
  },
};

export const PHASE_PALETTE: Record<EditorialPhaseColor, PaletteEntry> = {
  tan: {
    fill: "var(--sc-phase-tan-fill)",
    stroke: "var(--sc-phase-tan-stroke)",
    text: "var(--sc-ink)",
    accent: "var(--sc-phase-tan-stroke)",
    subText: "var(--sc-phase-tan-sub)",
    pillFill: "var(--sc-phase-tan-pill)",
    tagStroke: "var(--sc-phase-tan-tag)",
    cssClass: "phase-tan",
  },
  blue: {
    fill: "var(--sc-phase-blue-fill)",
    stroke: "var(--sc-phase-blue-stroke)",
    text: "var(--sc-ink)",
    accent: "var(--sc-phase-blue-stroke)",
    subText: "var(--sc-phase-blue-sub)",
    pillFill: "var(--sc-phase-blue-pill)",
    tagStroke: "var(--sc-phase-blue-tag)",
    cssClass: "phase-blue",
  },
  teal: {
    fill: "var(--sc-phase-teal-fill)",
    stroke: "var(--sc-phase-teal-stroke)",
    text: "var(--sc-ink)",
    accent: "var(--sc-phase-teal-stroke)",
    subText: "var(--sc-phase-teal-sub)",
    pillFill: "var(--sc-phase-teal-pill)",
    tagStroke: "var(--sc-phase-teal-tag)",
    cssClass: "phase-teal",
  },
  purple: {
    fill: "var(--sc-phase-purple-fill)",
    stroke: "var(--sc-phase-purple-stroke)",
    text: "var(--sc-ink)",
    accent: "var(--sc-phase-purple-stroke)",
    subText: "var(--sc-phase-purple-sub)",
    pillFill: "var(--sc-phase-purple-pill)",
    tagStroke: "var(--sc-phase-purple-tag)",
    cssClass: "phase-purple",
  },
  yellow: {
    fill: "var(--sc-phase-yellow-fill)",
    stroke: "var(--sc-phase-yellow-stroke)",
    text: "var(--sc-ink)",
    accent: "var(--sc-phase-yellow-stroke)",
    subText: "var(--sc-phase-yellow-sub)",
    pillFill: "var(--sc-phase-yellow-pill)",
    tagStroke: "var(--sc-phase-yellow-tag)",
    cssClass: "phase-yellow",
  },
  orange: {
    fill: "var(--sc-phase-orange-fill)",
    stroke: "var(--sc-phase-orange-stroke)",
    text: "var(--sc-ink)",
    accent: "var(--sc-phase-orange-stroke)",
    subText: "var(--sc-phase-orange-sub)",
    pillFill: "var(--sc-phase-orange-pill)",
    tagStroke: "var(--sc-phase-orange-tag)",
    cssClass: "phase-orange",
  },
  pink: {
    fill: "var(--sc-phase-pink-fill)",
    stroke: "var(--sc-phase-pink-stroke)",
    text: "var(--sc-ink)",
    accent: "var(--sc-phase-pink-stroke)",
    subText: "var(--sc-phase-pink-sub)",
    pillFill: "var(--sc-phase-pink-pill)",
    tagStroke: "var(--sc-phase-pink-tag)",
    cssClass: "phase-pink",
  },
};

export function svgThemeStyle(rootId: string, profile?: ThemeProfile): string {
  const lightVars = `
    --sc-paper: #f8fafc;
    --sc-paper-border: #e2e8f0;
    --sc-grid: #cbd5e1;
    --sc-ink: #0f172a;
    --sc-muted: #475569;
    --sc-soft: #64748b;
    --sc-edge: #64748b;
    --sc-edge-back: #94a3b8;
    --sc-arrow: #475569;
    --sc-arrow-back: #64748b;
    --sc-bus-0: #2563eb;
    --sc-bus-1: #0d9488;
    --sc-bus-2: #7c3aed;
    --sc-bus-3: #c2410c;
    --sc-bus-4: #be185d;
    --sc-bus-5: #047857;
    --sc-pill-bg: #ffffff;
    --sc-pill-zone-bg: #f1f5f9;
    --sc-pill-border: #cbd5e1;
    --sc-pill-text: #334155;
    --sc-start: #0f172a;
    --sc-start-ring: rgba(15,23,42,0.08);
    --sc-zone-fill: rgba(241,245,249,0.78);
    --sc-zone-stroke: rgba(100,116,139,0.28);
    --sc-tag-bg: rgba(255,255,255,0.78);
    --sc-badge-fill: #fee2e2;
    --sc-badge-stroke: #dc2626;
    --sc-badge-text: #b91c1c;
    --sc-badge-neutral-fill: rgba(15,23,42,0.06);
    --sc-shadow: rgba(15,23,42,0.06);
    --sc-tone-default-fill: #ffffff;
    --sc-tone-default-stroke: #475569;
    --sc-tone-default-accent: #64748b;
    --sc-tone-default-pill: #f1f5f9;
    --sc-tone-default-tag: rgba(51,65,85,0.32);
    --sc-tone-muted-fill: #f8fafc;
    --sc-tone-muted-stroke: #64748b;
    --sc-tone-muted-accent: #94a3b8;
    --sc-tone-muted-pill: #f1f5f9;
    --sc-tone-muted-tag: rgba(71,85,105,0.35);
    --sc-tone-focal-fill: #fef2f2;
    --sc-tone-focal-stroke: #dc2626;
    --sc-tone-focal-text: #b91c1c;
    --sc-tone-focal-pill: #fee2e2;
    --sc-tone-focal-tag: rgba(220,38,38,0.45);
    --sc-tone-warn-fill: #fffbeb;
    --sc-tone-warn-stroke: #d97706;
    --sc-tone-warn-text: #b45309;
    --sc-tone-warn-pill: #fef3c7;
    --sc-tone-warn-tag: rgba(217,119,6,0.45);
    --sc-tone-link-fill: #eff6ff;
    --sc-tone-link-stroke: #2563eb;
    --sc-tone-link-text: #1d4ed8;
    --sc-tone-link-pill: #dbeafe;
    --sc-tone-link-tag: rgba(37,99,235,0.45);
    --sc-tone-closed-fill: #ecfdf5;
    --sc-tone-closed-stroke: #059669;
    --sc-tone-closed-text: #047857;
    --sc-tone-closed-pill: #d1fae5;
    --sc-tone-closed-tag: rgba(5,150,105,0.45);
    --sc-phase-tan-fill: #fdfaf5;
    --sc-phase-tan-stroke: #b08968;
    --sc-phase-tan-sub: #8b5e3c;
    --sc-phase-tan-pill: #f5ebe0;
    --sc-phase-tan-tag: rgba(176,137,104,0.48);
    --sc-phase-blue-fill: #f3f8ff;
    --sc-phase-blue-stroke: #3b82f6;
    --sc-phase-blue-sub: #1d4ed8;
    --sc-phase-blue-pill: #dbeafe;
    --sc-phase-blue-tag: rgba(59,130,246,0.45);
    --sc-phase-teal-fill: #f0fdf9;
    --sc-phase-teal-stroke: #0f766e;
    --sc-phase-teal-sub: #0f766e;
    --sc-phase-teal-pill: #ccfbf1;
    --sc-phase-teal-tag: rgba(15,118,110,0.45);
    --sc-phase-purple-fill: #f7f5ff;
    --sc-phase-purple-stroke: #7c3aed;
    --sc-phase-purple-sub: #6d28d9;
    --sc-phase-purple-pill: #ede9fe;
    --sc-phase-purple-tag: rgba(124,58,237,0.45);
    --sc-phase-yellow-fill: #fefce8;
    --sc-phase-yellow-stroke: #ca8a04;
    --sc-phase-yellow-sub: #854d0e;
    --sc-phase-yellow-pill: #fef9c3;
    --sc-phase-yellow-tag: rgba(202,138,4,0.45);
    --sc-phase-orange-fill: #fff7ed;
    --sc-phase-orange-stroke: #ea580c;
    --sc-phase-orange-sub: #c2410c;
    --sc-phase-orange-pill: #ffedd5;
    --sc-phase-orange-tag: rgba(234,88,12,0.45);
    --sc-phase-pink-fill: #fdf2f8;
    --sc-phase-pink-stroke: #db2777;
    --sc-phase-pink-sub: #be185d;
    --sc-phase-pink-pill: #fce7f3;
    --sc-phase-pink-tag: rgba(219,39,119,0.45);`;

  const darkVars = `
    --sc-paper: #0f172a;
    --sc-paper-border: #334155;
    --sc-grid: #334155;
    --sc-ink: #f1f5f9;
    --sc-muted: #94a3b8;
    --sc-soft: #94a3b8;
    --sc-edge: #94a3b8;
    --sc-edge-back: #7c8ba1;
    --sc-arrow: #cbd5e1;
    --sc-arrow-back: #94a3b8;
    --sc-bus-0: #60a5fa;
    --sc-bus-1: #2dd4bf;
    --sc-bus-2: #a78bfa;
    --sc-bus-3: #fb923c;
    --sc-bus-4: #f472b6;
    --sc-bus-5: #34d399;
    --sc-pill-bg: #1e293b;
    --sc-pill-zone-bg: #1e293b;
    --sc-pill-border: #475569;
    --sc-pill-text: #e2e8f0;
    --sc-start: #f8fafc;
    --sc-start-ring: rgba(248,250,252,0.16);
    --sc-zone-fill: rgba(30,41,59,0.72);
    --sc-zone-stroke: rgba(148,163,184,0.32);
    --sc-tag-bg: rgba(15,23,42,0.72);
    --sc-badge-fill: #450a0a;
    --sc-badge-stroke: #f87171;
    --sc-badge-text: #fecaca;
    --sc-badge-neutral-fill: rgba(248,250,252,0.1);
    --sc-shadow: rgba(0,0,0,0.42);
    --sc-tone-default-fill: #1e293b;
    --sc-tone-default-stroke: #64748b;
    --sc-tone-default-accent: #94a3b8;
    --sc-tone-default-pill: #334155;
    --sc-tone-default-tag: rgba(148,163,184,0.45);
    --sc-tone-muted-fill: #1e293b;
    --sc-tone-muted-stroke: #64748b;
    --sc-tone-muted-accent: #64748b;
    --sc-tone-muted-pill: #334155;
    --sc-tone-muted-tag: rgba(148,163,184,0.4);
    --sc-tone-focal-fill: #351419;
    --sc-tone-focal-stroke: #f87171;
    --sc-tone-focal-text: #fecaca;
    --sc-tone-focal-pill: #450a0a;
    --sc-tone-focal-tag: rgba(248,113,113,0.5);
    --sc-tone-warn-fill: #2d1f0d;
    --sc-tone-warn-stroke: #fbbf24;
    --sc-tone-warn-text: #fde68a;
    --sc-tone-warn-pill: #451a03;
    --sc-tone-warn-tag: rgba(251,191,36,0.5);
    --sc-tone-link-fill: #172554;
    --sc-tone-link-stroke: #60a5fa;
    --sc-tone-link-text: #bfdbfe;
    --sc-tone-link-pill: #1e3a8a;
    --sc-tone-link-tag: rgba(96,165,250,0.5);
    --sc-tone-closed-fill: #0d2b22;
    --sc-tone-closed-stroke: #34d399;
    --sc-tone-closed-text: #a7f3d0;
    --sc-tone-closed-pill: #064e3b;
    --sc-tone-closed-tag: rgba(52,211,153,0.5);
    --sc-phase-tan-fill: #27201a;
    --sc-phase-tan-stroke: #d4a373;
    --sc-phase-tan-sub: #e6ccb2;
    --sc-phase-tan-pill: #3b2f24;
    --sc-phase-tan-tag: rgba(212,163,115,0.45);
    --sc-phase-blue-fill: #172542;
    --sc-phase-blue-stroke: #60a5fa;
    --sc-phase-blue-sub: #93c5fd;
    --sc-phase-blue-pill: #1e3a5f;
    --sc-phase-blue-tag: rgba(96,165,250,0.45);
    --sc-phase-teal-fill: #102a27;
    --sc-phase-teal-stroke: #2dd4bf;
    --sc-phase-teal-sub: #5eead4;
    --sc-phase-teal-pill: #134e4a;
    --sc-phase-teal-tag: rgba(45,212,191,0.45);
    --sc-phase-purple-fill: #23193d;
    --sc-phase-purple-stroke: #a78bfa;
    --sc-phase-purple-sub: #c4b5fd;
    --sc-phase-purple-pill: #3b2667;
    --sc-phase-purple-tag: rgba(167,139,250,0.45);
    --sc-phase-yellow-fill: #2b240c;
    --sc-phase-yellow-stroke: #facc15;
    --sc-phase-yellow-sub: #fde047;
    --sc-phase-yellow-pill: #423710;
    --sc-phase-yellow-tag: rgba(250,204,21,0.45);
    --sc-phase-orange-fill: #2f1a0d;
    --sc-phase-orange-stroke: #fb923c;
    --sc-phase-orange-sub: #fdba74;
    --sc-phase-orange-pill: #4a2610;
    --sc-phase-orange-tag: rgba(251,146,60,0.45);
    --sc-phase-pink-fill: #301627;
    --sc-phase-pink-stroke: #f472b6;
    --sc-phase-pink-sub: #f9a8d4;
    --sc-phase-pink-pill: #4c1d3d;
    --sc-phase-pink-tag: rgba(244,114,182,0.45);`;

  const profileCss = themeProfileSvgCss(rootId, profile);
  const hoverCss = `#${rootId} .edge, #${rootId} .edge-label { cursor: pointer; }\n#${rootId} .edge:hover path.edge-stroke { stroke-width: 2.8px; }`;
  return `#${rootId} {${lightVars}\n}\n@media (prefers-color-scheme: dark) {\n  #${rootId} {${darkVars}\n  }\n}\n#${rootId}[data-theme="light"] {${lightVars}\n}\n#${rootId}[data-theme="dark"] {${darkVars}\n}\n${hoverCss}${profileCss ? `\n${profileCss}` : ""}`;
}

export function resolveNodePalette(node: EditorialNode): PaletteEntry {
  if (
    node.tone === "focal" ||
    node.tone === "warn" ||
    node.tone === "link" ||
    node.tone === "closed"
  ) {
    return TONES[node.tone];
  }
  if (node.phaseColor) return PHASE_PALETTE[node.phaseColor];
  return TONES[node.tone ?? "default"];
}

export function resolveLegendPalette(item: EditorialLegendItem): PaletteEntry {
  if (
    item.tone === "focal" ||
    item.tone === "warn" ||
    item.tone === "link" ||
    item.tone === "closed"
  ) {
    return TONES[item.tone];
  }
  if (item.phaseColor) return PHASE_PALETTE[item.phaseColor];
  return TONES[item.tone];
}
