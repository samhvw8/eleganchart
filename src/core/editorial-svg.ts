import {
  type EdgeStyle,
  type LayoutDensity,
  type LayoutMode,
  type RenderOptions,
  type ThemeProfile,
  resolveRenderOptions,
  themeProfileHtmlCss,
  themeProfileSvgCss,
} from "./profiles.ts";

export type { EdgeStyle, LayoutMode, RenderOptions, ThemeProfile, ThemeTokens, ThemeMode } from "./profiles.ts";

export type EditorialTone = "default" | "muted" | "focal" | "warn" | "link" | "closed";

export type EditorialPhaseColor =
  | "blue"
  | "teal"
  | "tan"
  | "purple"
  | "yellow"
  | "orange"
  | "pink";

export type EditorialNodeShape =
  | "box"
  | "person"
  | "database"
  | "queue"
  | "diamond"
  | "hexagon"
  | "subroutine"
  | "circle"
  | "external";

export type EditorialNode = {
  id: string;
  label: string;
  sublabel?: string;
  sublabelLines?: string[];
  tag?: string;
  badges?: string[];
  shape?: EditorialNodeShape;
  tone?: EditorialTone;
  phaseColor?: EditorialPhaseColor;
  dashed?: boolean;
  dotted?: boolean;
  start?: boolean;
  end?: boolean;
  zone?: string;
  rules?: string[];
  detail?: string;
};

export type EditorialEdge = {
  id?: string;
  from: string;
  to: string;
  label?: string;
  badges?: string[];
  tone?: EditorialTone;
  dashed?: boolean;
  dotted?: boolean;
  thick?: boolean;
  rules?: string[];
};

export type EditorialLegendItem = {
  label: string;
  tone: EditorialTone;
  kind?: "swatch" | "start" | "end" | "edge";
  phaseColor?: EditorialPhaseColor;
  dashed?: boolean;
  dotted?: boolean;
  thick?: boolean;
};

export type EditorialSection = {
  id: string;
  title?: string;
  subtitle?: string;
  direction: "LR" | "TD";
  nodes: EditorialNode[];
  edges: EditorialEdge[];
  legend: EditorialLegendItem[];
};

export type EditorialMetric = {
  label: string;
  value: string;
  note?: string;
  focal?: boolean;
};

export type EditorialCard = {
  id?: string;
  title: string;
  tone?: EditorialTone;
  summary: string;
  steps?: string[];
  note?: string;
  ruleName?: string;
};

export type EditorialLedgerEntry = {
  index: string;
  title: string;
  tone?: EditorialTone;
  kind?: string;
  statement?: string;
  given?: string[];
  uses?: string[];
  tactics?: string[];
  note?: string;
};

export type EditorialPage = {
  title: string;
  eyebrow: string;
  subtitle: string;
  metrics: EditorialMetric[];
  sections: EditorialSection[];
  cardsHeading?: string;
  cardsMeta?: string;
  cards?: EditorialCard[];
  ledgerHeading?: string;
  ledgerMeta?: string;
  ledger?: EditorialLedgerEntry[];
  notesHeading?: string;
  notes?: string[];
  transitionsHeading?: string;
  footerLeft: string;
  footerRight: string;
};

type Rect = { x: number; y: number; w: number; h: number };
type Seg = { x1: number; y1: number; x2: number; y2: number };
type Side = "left" | "right" | "top" | "bottom";

type LayoutNode = EditorialNode & {
  titleLines: string[];
  subLines: string[];
  rank: number;
  order: number;
  x: number;
  y: number;
  w: number;
  h: number;
  cx: number;
  cy: number;
};

type EdgeKind =
  | "self"
  | "sameRankAdjacent"
  | "sameRankNonAdjacent"
  | "adjacent"
  | "bus";

type ClassEdge = {
  idx: number;
  edge: EditorialEdge;
  u: LayoutNode;
  v: LayoutNode;
  kind: EdgeKind;
  shortLabel?: string;
  labelText?: string;
  pillLines?: string[];
  badgeList: string[];
  pillW: number;
  pillH: number;
  busSide?: Side;
  busTrack?: number;
  busAxisCoord?: number;
  busDirectFrom?: boolean;
  busDirectTo?: boolean;
  busColorIdx?: number;
  isLongEdge?: boolean;
  longDir?: "right" | "left" | "down" | "up";
  lEdgeMode?: "exit-cross" | "enter-cross";
  lCrossSide?: Side;
  minR: number;
  maxR: number;
  gutterIdx?: number;
  sameRankOffset?: number;
  pairOrder?: number;
};

type EdgeRoute = {
  ce: ClassEdge;
  edge: EditorialEdge;
  shortLabel?: string;
  labelText?: string;
  pillLines?: string[];
  badgeList: string[];
  pts: { x: number; y: number }[];
  pathD: string;
  segments: Seg[];
  labelBox?: {
    x: number;
    y: number;
    w: number;
    h: number;
    tx: number;
    ty: number;
    bg: string;
    insideZone: boolean;
    tick?: { x1: number; y1: number; x2: number; y2: number };
  };
};

type PaletteEntry = {
  fill: string;
  stroke: string;
  text: string;
  accent: string;
  subText: string;
  pillFill: string;
  tagStroke: string;
  cssClass: string;
};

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

export const FONT_SANS = "'Inter', 'Geist', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif";
export const FONT_MONO = "'JetBrains Mono', 'Geist Mono', ui-monospace, Menlo, monospace";

export const ceil4 = (n: number) => Math.ceil(n / 4) * 4;
export const round4 = (n: number) => Math.round(n / 4) * 4;

export function escXml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function charAdvance(ch: string, mono: boolean): number {
  const cp = ch.codePointAt(0) ?? 0;
  if (
    cp >= 0x1100 &&
    (cp <= 0x11ff ||
      (cp >= 0x2e80 && cp <= 0x9fff) ||
      (cp >= 0xac00 && cp <= 0xd7af) ||
      (cp >= 0xf900 && cp <= 0xfaff) ||
      cp >= 0x1f300)
  ) {
    return 1.0;
  }
  if (mono) return 0.62;
  if ("ilIjtfr.,:;!|'\" ".includes(ch)) return 0.36;
  if ("mwMWGOQ@#%&".includes(ch)) return 0.78;
  return 0.56;
}

export function textWidth(text: string, fontSize: number, mono: boolean, letterSpacingEm = 0): number {
  let em = 0;
  let chars = 0;
  for (const ch of text) {
    em += charAdvance(ch, mono);
    chars++;
  }
  return em * fontSize + Math.max(0, chars - 1) * letterSpacingEm * fontSize;
}

export function wrapText(text: string, maxChars: number, maxLines: number): string[] {
  const clean = text.replace(/\s+/g, " ").trim();
  if (!clean) return [""];
  const words = clean.split(" ");
  const lines: string[] = [];
  let cur = "";
  for (let i = 0; i < words.length; i++) {
    const w = words[i];
    const next = cur ? `${cur} ${w}` : w;
    if (next.length <= maxChars || !cur) {
      cur = next;
    } else {
      lines.push(cur);
      cur = w;
      if (lines.length === maxLines - 1) {
        const rest = words.slice(i).join(" ");
        cur = rest.length > maxChars ? `${rest.slice(0, Math.max(4, maxChars - 1))}…` : rest;
        break;
      }
    }
  }
  if (cur) lines.push(cur);
  if (lines.length > maxLines) {
    lines.length = maxLines;
    const last = lines[maxLines - 1];
    if (last.length > maxChars) lines[maxLines - 1] = `${last.slice(0, maxChars - 1)}…`;
  }
  return lines;
}

function formatEdgeParts(
  raw: string | undefined,
  badges?: string[],
  wrapCols?: number,
): { shortLabel?: string; labelText?: string; pillLines?: string[]; badgeList: string[]; pillW: number; pillH: number } {
  const clean = (raw ?? "").replace(/\s+/g, " ").trim();
  const badgeList = badges?.length ? [...badges] : [];
  if (!clean && !badgeList.length) {
    return { badgeList: [], pillW: 0, pillH: 22 };
  }
  const maxBody = badgeList.length ? 26 : 30;
  const labelText = clean
    ? clean.length > maxBody
      ? `${clean.slice(0, maxBody - 1)}…`
      : clean
    : badgeList.length
      ? "Step"
      : undefined;
  const shortLabel = badgeList.length
    ? `${badgeList.join(",")} · ${labelText}`
    : labelText;
  if (wrapCols && wrapCols > 0 && !badgeList.length && labelText && labelText.length > wrapCols) {
    const prepped = labelText.replace(/\s*\/\s*/g, "/ ");
    const longestWord = Math.max(...prepped.split(/\s+/).map((w) => w.length));
    let safeCols = Math.max(wrapCols, Math.min(20, longestWord));
    let wrapped = wrapText(prepped, safeCols, 2).map((l) => l.replace(/\/\s+$/, "/").trim());
    while (
      safeCols < prepped.length &&
      wrapped.length === 2 &&
      wrapped[1].endsWith("…") &&
      !labelText.endsWith("…")
    ) {
      safeCols += 2;
      wrapped = wrapText(prepped, safeCols, 2).map((l) => l.replace(/\/\s+$/, "/").trim());
    }
    if (wrapped.length > 1) {
      const maxLineW = Math.max(...wrapped.map((l) => textWidth(l, 10, false, 0)));
      const pillW = Math.max(40, ceil4(16 + maxLineW));
      return { shortLabel, labelText, pillLines: wrapped, badgeList, pillW, pillH: 30 };
    }
  }
  const chipWidths = badgeList.map((b) =>
    Math.max(20, ceil4(textWidth(b, 7.5, true, 0.06) + 9)),
  );
  const chipsW =
    chipWidths.reduce((s, bw) => s + bw, 0) + Math.max(0, chipWidths.length - 1) * 3;
  const textW = labelText ? textWidth(labelText, 10.5, false, 0) : 0;
  const pillW = Math.max(
    40,
    ceil4(16 + chipsW + (chipsW && textW ? 6 : 0) + textW),
  );
  return { shortLabel, labelText, badgeList, pillW, pillH: 22 };
}

export function rectsOverlap(a: Rect, b: Rect, pad = 0): boolean {
  return (
    a.x < b.x + b.w + pad &&
    a.x + a.w + pad > b.x &&
    a.y < b.y + b.h + pad &&
    a.y + a.h + pad > b.y
  );
}

export function segIntersectsRect(s: Seg, r: Rect, pad = 2): boolean {
  const minX = Math.min(s.x1, s.x2);
  const maxX = Math.max(s.x1, s.x2);
  const minY = Math.min(s.y1, s.y2);
  const maxY = Math.max(s.y1, s.y2);
  return (
    maxX > r.x - pad &&
    minX < r.x + r.w + pad &&
    maxY > r.y - pad &&
    minY < r.y + r.h + pad
  );
}

export function orthoPath(points: { x: number; y: number }[], radius = 10): string {
  const pts: { x: number; y: number }[] = [];
  for (const p of points) {
    const prev = pts.at(-1);
    if (prev && prev.x === p.x && prev.y === p.y) continue;
    if (pts.length >= 2) {
      const a = pts[pts.length - 2];
      const b = pts[pts.length - 1];
      if ((a.x === b.x && b.x === p.x) || (a.y === b.y && b.y === p.y)) {
        pts[pts.length - 1] = p;
        continue;
      }
    }
    pts.push(p);
  }
  if (pts.length < 2) return "";
  if (pts.length === 2) return `M ${pts[0].x} ${pts[0].y} L ${pts[1].x} ${pts[1].y}`;

  const d: string[] = [`M ${pts[0].x} ${pts[0].y}`];
  for (let i = 1; i < pts.length - 1; i++) {
    const prev = pts[i - 1];
    const cur = pts[i];
    const next = pts[i + 1];
    const dx1 = cur.x - prev.x;
    const dy1 = cur.y - prev.y;
    const dx2 = next.x - cur.x;
    const dy2 = next.y - cur.y;
    const len1 = Math.hypot(dx1, dy1);
    const len2 = Math.hypot(dx2, dy2);
    const r = Math.min(radius, Math.floor(len1 / 2), Math.floor(len2 / 2));
    if (r < 2) {
      d.push(`L ${cur.x} ${cur.y}`);
      continue;
    }
    const sx1 = Math.sign(dx1);
    const sy1 = Math.sign(dy1);
    const sx2 = Math.sign(dx2);
    const sy2 = Math.sign(dy2);
    const p1x = cur.x - sx1 * r;
    const p1y = cur.y - sy1 * r;
    const p2x = cur.x + sx2 * r;
    const p2y = cur.y + sy2 * r;
    d.push(`L ${p1x} ${p1y} Q ${cur.x} ${cur.y} ${p2x} ${p2y}`);
  }
  const last = pts[pts.length - 1];
  d.push(`L ${last.x} ${last.y}`);
  return d.join(" ");
}

/** Format an orthogonal polyline path according to the chosen edge elbow style. */
export function formatEdgePath(
  points: { x: number; y: number }[],
  style: EdgeStyle = "rounded",
  radius = 10,
): string {
  if (style === "sharp") {
    return orthoPath(points, 0);
  }
  if (style !== "curved") {
    return orthoPath(points, radius);
  }
  const pts: { x: number; y: number }[] = [];
  for (const p of points) {
    const prev = pts.at(-1);
    if (prev && prev.x === p.x && prev.y === p.y) continue;
    if (pts.length >= 2) {
      const a = pts[pts.length - 2];
      const b = pts[pts.length - 1];
      if ((a.x === b.x && b.x === p.x) || (a.y === b.y && b.y === p.y)) {
        pts[pts.length - 1] = p;
        continue;
      }
    }
    pts.push(p);
  }
  if (pts.length < 2) return "";
  if (pts.length === 2) return `M ${pts[0].x} ${pts[0].y} L ${pts[1].x} ${pts[1].y}`;
  if (pts.length === 3) {
    return `M ${pts[0].x} ${pts[0].y} Q ${pts[1].x} ${pts[1].y} ${pts[2].x} ${pts[2].y}`;
  }
  if (pts.length === 4) {
    const [p0, p1, p2, p3] = pts;
    const isHorizZ = p0.y === p1.y && p1.x === p2.x && p2.y === p3.y;
    const isVertZ = p0.x === p1.x && p1.y === p2.y && p2.x === p3.x;
    if (isHorizZ && Math.sign(p1.x - p0.x) * Math.sign(p3.x - p2.x) >= 0) {
      const midX = round4((p1.x + p2.x) / 2);
      return `M ${p0.x} ${p0.y} C ${midX} ${p0.y} ${midX} ${p3.y} ${p3.x} ${p3.y}`;
    }
    if (isVertZ && Math.sign(p1.y - p0.y) * Math.sign(p3.y - p2.y) >= 0) {
      const midY = round4((p1.y + p2.y) / 2);
      return `M ${p0.x} ${p0.y} C ${p0.x} ${midY} ${p3.x} ${midY} ${p3.x} ${p3.y}`;
    }
  }
  return orthoPath(pts, Math.max(16, radius + 8));
}

function segmentsOf(points: { x: number; y: number }[]): Seg[] {
  const out: Seg[] = [];
  for (let i = 0; i < points.length - 1; i++) {
    const a = points[i];
    const b = points[i + 1];
    if (a.x !== b.x || a.y !== b.y) out.push({ x1: a.x, y1: a.y, x2: b.x, y2: b.y });
  }
  return out;
}

/** Merge duplicate same-direction edges with identical style (prismantis #647/#656). */
function mergeParallelEdges(edges: EditorialEdge[]): EditorialEdge[] {
  const groups = new Map<string, EditorialEdge>();
  const labelsByKey = new Map<string, string[]>();
  const ordered: string[] = [];

  for (const e of edges) {
    const key = [
      e.from,
      e.to,
      e.tone ?? "muted",
      e.dotted ? "1" : "0",
      e.dashed ? "1" : "0",
      e.thick ? "1" : "0",
    ].join("\0");

    const existing = groups.get(key);
    const lbl = (e.label ?? "").replace(/\s+/g, " ").trim();
    if (!existing) {
      ordered.push(key);
      groups.set(key, {
        ...e,
        badges: e.badges ? [...e.badges] : undefined,
        rules: e.rules ? [...e.rules] : undefined,
      });
      labelsByKey.set(key, lbl ? [lbl] : []);
    } else {
      const list = labelsByKey.get(key)!;
      if (lbl && !list.includes(lbl)) list.push(lbl);
      if (e.badges?.length) {
        const merged = new Set([...(existing.badges ?? []), ...e.badges]);
        existing.badges = [...merged].sort((a, b) => Number(a.slice(1)) - Number(b.slice(1)));
      }
      if (e.rules?.length) {
        existing.rules = [...new Set([...(existing.rules ?? []), ...e.rules])];
      }
    }
  }

  return ordered.map((k) => {
    const e = groups.get(k)!;
    const labels = labelsByKey.get(k)!;
    if (labels.length) e.label = labels.join(" / ");
    return e;
  });
}

/**
 * Sugiyama cycle-breaking (DFS feedback-arc removal) + longest-path DAG layering.
 * Keeps forward chains uncollapsed and sinks pushed cleanly to the terminal rank.
 */
function assignRanks(
  nodes: EditorialNode[],
  edges: EditorialEdge[],
  direction: "LR" | "TD",
): Map<string, number> {
  const rank = new Map<string, number>();
  if (!nodes.length) return rank;

  const nodeIdx = new Map<string, number>();
  const adj = new Map<string, string[]>();
  const indeg = new Map<string, number>();
  const outdeg = new Map<string, number>();

  nodes.forEach((n, i) => {
    nodeIdx.set(n.id, i);
    adj.set(n.id, []);
    indeg.set(n.id, 0);
    outdeg.set(n.id, 0);
  });

  for (const e of edges) {
    if (e.from === e.to || !adj.has(e.from) || !adj.has(e.to)) continue;
    adj.get(e.from)!.push(e.to);
    indeg.set(e.to, (indeg.get(e.to) ?? 0) + 1);
    outdeg.set(e.from, (outdeg.get(e.from) ?? 0) + 1);
  }

  const isSink = (id: string) => (outdeg.get(id) ?? 0) === 0;
  const feedsSink = new Set<string>();
  for (const [u, vs] of adj) {
    if (vs.some((v) => isSink(v))) feedsSink.add(u);
  }

  const roots = nodes.filter((n) => n.start).map((n) => n.id);
  const zeroIn = nodes.filter((n) => (indeg.get(n.id) ?? 0) === 0).map((n) => n.id);
  const rootSet = new Set<string>(roots.length ? roots : zeroIn.length ? zeroIn : [nodes[0].id]);

  // DFS to classify back-edges. From start/root nodes, explore non-sink-feeding paths
  // before sink-feeding hubs so pre-settlement steps stay in intermediate ranks;
  // from inner nodes, prefer higher out-degree hubs before leaves/dead-ends.
  const state = new Map<string, 0 | 1 | 2>();
  for (const n of nodes) state.set(n.id, 0);
  const backEdges = new Set<string>();

  const dfs = (u: string) => {
    state.set(u, 1);
    const fromRoot = rootSet.has(u);
    const neighbors = [...(adj.get(u) ?? [])].sort((a, b) => {
      const sa = isSink(a) ? 2 : fromRoot && feedsSink.has(a) ? 1 : 0;
      const sb = isSink(b) ? 2 : fromRoot && feedsSink.has(b) ? 1 : 0;
      if (sa !== sb) return sa - sb;
      if (!fromRoot) {
        const oa = outdeg.get(a) ?? 0;
        const ob = outdeg.get(b) ?? 0;
        if (oa !== ob) return ob - oa;
      }
      return (nodeIdx.get(a) ?? 0) - (nodeIdx.get(b) ?? 0);
    });

    for (const v of neighbors) {
      const st = state.get(v) ?? 0;
      if (st === 1) {
        backEdges.add(`${u}->${v}`);
      } else if (st === 0) {
        dfs(v);
      }
    }
    state.set(u, 2);
  };

  for (const r of rootSet) {
    if (state.get(r) === 0) dfs(r);
  }
  for (const n of nodes) {
    if (state.get(n.id) === 0) dfs(n.id);
  }

  // Build DAG forward adjacency (skipping self-loops and back-edges)
  const dagAdj = new Map<string, string[]>();
  const dagIndeg = new Map<string, number>();
  for (const n of nodes) {
    dagAdj.set(n.id, []);
    dagIndeg.set(n.id, 0);
  }
  const seenFwd = new Set<string>();
  for (const e of edges) {
    if (e.from === e.to || !dagAdj.has(e.from) || !dagAdj.has(e.to)) continue;
    const key = `${e.from}->${e.to}`;
    if (backEdges.has(key) || seenFwd.has(key)) continue;
    seenFwd.add(key);
    dagAdj.get(e.from)!.push(e.to);
    dagIndeg.set(e.to, (dagIndeg.get(e.to) ?? 0) + 1);
  }

  // Kahn topological longest-path layering
  const queue: string[] = [];
  for (const n of nodes) {
    if ((dagIndeg.get(n.id) ?? 0) === 0) {
      rank.set(n.id, 0);
      queue.push(n.id);
    }
  }
  for (let i = 0; i < queue.length; i++) {
    const u = queue[i];
    const ru = rank.get(u) ?? 0;
    for (const v of dagAdj.get(u) ?? []) {
      rank.set(v, Math.max(rank.get(v) ?? 0, ru + 1));
      const nextIn = (dagIndeg.get(v) ?? 1) - 1;
      dagIndeg.set(v, nextIn);
      if (nextIn === 0) queue.push(v);
    }
  }

  for (const n of nodes) {
    if (!rank.has(n.id)) rank.set(n.id, 0);
  }

  // In TD mode, push pure zero-outdegree leaf nodes at least 1 rank below their predecessors
  if (direction === "TD") {
    for (const n of nodes) {
      if (!rank.has(n.id)) rank.set(n.id, 0);
    }
  }
  return rank;
}

/** Crossing minimization: 6 alternating barycenter sweeps + adjacent-pair local sifting. */
function orderRanks(
  byRank: LayoutNode[][],
  edges: EditorialEdge[],
  zoneOrder: Map<string, number>,
): void {
  const maxRank = byRank.length - 1;
  const nodeById = new Map<string, LayoutNode>();
  const incident = new Map<string, string[]>();
  const outDeg = new Map<string, number>();

  for (const list of byRank) {
    for (const n of list) {
      nodeById.set(n.id, n);
      incident.set(n.id, []);
      outDeg.set(n.id, 0);
    }
  }
  for (const e of edges) {
    if (e.from === e.to || !nodeById.has(e.from) || !nodeById.has(e.to)) continue;
    incident.get(e.from)!.push(e.to);
    incident.get(e.to)!.push(e.from);
    outDeg.set(e.from, (outDeg.get(e.from) ?? 0) + 1);
  }

  const syncOrder = () => {
    for (const list of byRank) {
      list.forEach((n, i) => {
        n.order = i;
      });
    }
  };

  for (const list of byRank) {
    list.sort((a, b) => {
      const za = zoneOrder.get(a.zone ?? "") ?? 0;
      const zb = zoneOrder.get(b.zone ?? "") ?? 0;
      if (za !== zb) return za - zb;
      const sa = a.start ? 0 : 1;
      const sb = b.start ? 0 : 1;
      if (sa !== sb) return sa - sb;
      // Keep terminal sinks grouped together above continuing/loopback nodes on tie-breaks
      const sinkA = (outDeg.get(a.id) ?? 0) === 0 ? 0 : 1;
      const sinkB = (outDeg.get(b.id) ?? 0) === 0 ? 0 : 1;
      if (sinkA !== sinkB) return sinkA - sinkB;
      return (a.phaseColor ?? "").localeCompare(b.phaseColor ?? "");
    });
  }
  syncOrder();

  const barycenter = (n: LayoutNode, targetRank: number | "all") => {
    const peers = (incident.get(n.id) ?? []).filter((pid) => {
      const p = nodeById.get(pid);
      if (!p) return false;
      if (targetRank === "all") return p.rank !== n.rank;
      return p.rank === targetRank;
    });
    if (!peers.length) return n.order;
    return peers.reduce((s, pid) => s + nodeById.get(pid)!.order, 0) / peers.length;
  };

  for (let pass = 0; pass < 6; pass++) {
    if (pass % 2 === 0) {
      for (let r = 1; r <= maxRank; r++) {
        byRank[r].sort((a, b) => {
          const za = zoneOrder.get(a.zone ?? "") ?? 0;
          const zb = zoneOrder.get(b.zone ?? "") ?? 0;
          if (za !== zb) return za - zb;
          return barycenter(a, r - 1) - barycenter(b, r - 1) || a.order - b.order;
        });
        byRank[r].forEach((n, i) => {
          n.order = i;
        });
      }
    } else {
      for (let r = maxRank - 1; r >= 0; r--) {
        byRank[r].sort((a, b) => {
          const za = zoneOrder.get(a.zone ?? "") ?? 0;
          const zb = zoneOrder.get(b.zone ?? "") ?? 0;
          if (za !== zb) return za - zb;
          return barycenter(a, r + 1) - barycenter(b, r + 1) || a.order - b.order;
        });
        byRank[r].forEach((n, i) => {
          n.order = i;
        });
      }
    }
  }

  // Count crossings involving two nodes in the same rank against adjacent & nearby ranks
  const pairCrossings = (a: LayoutNode, b: LayoutNode): number => {
    let cross = 0;
    const aPeers = (incident.get(a.id) ?? [])
      .map((id) => nodeById.get(id)!)
      .filter((p) => p && p.rank !== a.rank);
    const bPeers = (incident.get(b.id) ?? [])
      .map((id) => nodeById.get(id)!)
      .filter((p) => p && p.rank !== b.rank);
    for (const pa of aPeers) {
      for (const pb of bPeers) {
        const sameSide = (pa.rank < a.rank && pb.rank < b.rank) || (pa.rank > a.rank && pb.rank > b.rank);
        if (!sameSide) continue;
        if (pa.order > pb.order) cross++;
      }
    }
    return cross;
  };

  for (let pass = 0; pass < 4; pass++) {
    let improved = false;
    for (const list of byRank) {
      for (let i = 0; i < list.length - 1; i++) {
        const a = list[i];
        const b = list[i + 1];
        if ((a.zone ?? "") !== (b.zone ?? "")) continue;
        if (pairCrossings(b, a) < pairCrossings(a, b)) {
          list[i] = b;
          list[i + 1] = a;
          b.order = i;
          a.order = i + 1;
          improved = true;
        }
      }
    }
    if (!improved) break;
  }
  syncOrder();
}

function resolveNodePalette(node: EditorialNode): PaletteEntry {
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

function resolveLegendPalette(item: EditorialLegendItem): PaletteEntry {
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

function nodeSize(
  n: EditorialNode,
  dir: "LR" | "TD",
  portsLeftRight: number,
  portsTopBottom: number,
  hasPhasePill: boolean,
  density: LayoutDensity = "balanced",
): { w: number; h: number; titleLines: string[]; subLines: string[] } {
  const titleWrap =
    density === "compact" ? (dir === "LR" ? 20 : 24) : density === "spacious" ? (dir === "LR" ? 26 : 30) : dir === "LR" ? 24 : 28;
  const subWrap = density === "compact" ? 24 : density === "spacious" ? 30 : 28;
  const subMultiWrap = density === "compact" ? (dir === "LR" ? 24 : 22) : dir === "LR" ? 28 : 26;
  const titleLines = wrapText(n.label, titleWrap, 3);
  let subLines: string[] = [];
  if (n.sublabelLines?.length) {
    for (const rawSub of n.sublabelLines) {
      for (const wl of wrapText(rawSub, subMultiWrap, 2)) {
        if (subLines.length < 4) subLines.push(wl);
      }
    }
  } else if (n.sublabel) {
    subLines = wrapText(n.sublabel, subWrap, 3);
  }

  const maxTitleW = Math.max(...titleLines.map((l) => textWidth(l, 13, false, 0)));
  const maxSubW = subLines.length
    ? Math.max(...subLines.map((l) => textWidth(l, 10, false, 0))) + (hasPhasePill ? 20 : 0)
    : 0;
  const tagW = n.tag ? ceil4(textWidth(n.tag, 7.5, true, 0.08) + 12) : 0;
  const badgeWidths = (n.badges ?? []).map((b) =>
    Math.max(22, ceil4(textWidth(b, 7.5, true, 0.06) + 10)),
  );
  const totalBadgesW =
    badgeWidths.reduce((s, bw) => s + bw, 0) + Math.max(0, badgeWidths.length - 1) * 4;
  const shape = n.shape ?? "box";
  const hasTopPersonIcon = shape === "person";
  const hasHeaderStrip = Boolean(n.tag || badgeWidths.length || hasTopPersonIcon);
  const headerW =
    (hasTopPersonIcon ? 22 : 0) +
    (tagW ? tagW + 10 : 0) +
    (totalBadgesW ? totalBadgesW + 10 : 0) +
    12;
  const endPad = n.end ? 22 : shape === "external" ? 16 : 0;

  const minNodeW = density === "compact" ? 128 : density === "spacious" ? 164 : 148;
  const titlePadX = density === "compact" ? 26 : density === "spacious" ? 42 : 36;
  const subPadX = density === "compact" ? 24 : density === "spacious" ? 38 : 32;
  const basePadY = density === "compact" ? 18 : density === "spacious" ? 28 : 24;
  const minNodeH = density === "compact" ? 48 : density === "spacious" ? 64 : 56;

  const titleSideNeed = n.end ? Math.max(titlePadX + endPad, 58) : titlePadX + endPad;
  let w = ceil4(Math.max(minNodeW, maxTitleW + titleSideNeed, maxSubW + subPadX, headerW + endPad));
  let h = ceil4(
    basePadY +
      titleLines.length * 17 +
      (subLines.length ? subLines.length * 14 + (hasPhasePill ? 10 : 4) : 0) +
      (hasHeaderStrip ? 20 : 0),
  );
  h = Math.max(minNodeH, h);

  if (shape === "database") {
    w = Math.max(w, density === "compact" ? 136 : 156);
    h = ceil4(h + (density === "compact" ? 12 : 16));
  } else if (shape === "queue") {
    w = ceil4(w + (density === "compact" ? 18 : 22));
  } else if (shape === "diamond") {
    w = ceil4(Math.max(w + (density === "compact" ? 42 : 52), density === "compact" ? 160 : 184));
    h = ceil4(Math.max(h + (density === "compact" ? 20 : 26), density === "compact" ? 76 : 86));
  } else if (shape === "hexagon") {
    w = ceil4(w + (density === "compact" ? 22 : 28));
  } else if (shape === "subroutine") {
    w = ceil4(w + (density === "compact" ? 20 : 24));
  } else if (shape === "circle") {
    w = ceil4(w + (density === "compact" ? 12 : 16));
  } else if (shape === "person") {
    h = ceil4(h + 6);
  }

  if (dir === "LR") {
    const portGap = portsLeftRight >= 2 ? (density === "compact" ? 20 : 24) : 14;
    h = Math.max(h, ceil4(28 + Math.max(0, portsLeftRight - 1) * portGap));
  } else {
    const portGap = portsTopBottom >= 2 ? (density === "compact" ? 20 : 24) : 18;
    w = Math.max(w, ceil4(36 + Math.max(0, portsTopBottom - 1) * portGap));
  }

  return { w, h, titleLines, subLines };
}

function computeZoneOrder(nodes: EditorialNode[]): {
  zonePartsOf: (z?: string) => string[];
  zoneOrder: Map<string, number>;
  maxZoneDepth: number;
} {
  const zonePartsOf = (z?: string): string[] =>
    z ? z.split(" / ").map((s) => s.trim()).filter(Boolean) : [];
  type ZoneTreeNode = { children: Map<string, ZoneTreeNode>; fullPath?: string };
  const zoneTreeRoot: ZoneTreeNode = { children: new Map() };
  let maxZoneDepth = 0;
  for (const n of nodes) {
    const parts = zonePartsOf(n.zone);
    if (!parts.length) continue;
    maxZoneDepth = Math.max(maxZoneDepth, parts.length);
    let cur = zoneTreeRoot;
    for (const part of parts) {
      let next = cur.children.get(part);
      if (!next) {
        next = { children: new Map() };
        cur.children.set(part, next);
      }
      cur = next;
    }
    cur.fullPath = parts.join(" / ");
  }
  const zoneOrder = new Map<string, number>();
  const walkZoneTree = (node: ZoneTreeNode) => {
    if (node.fullPath && !zoneOrder.has(node.fullPath)) {
      zoneOrder.set(node.fullPath, zoneOrder.size);
    }
    for (const child of node.children.values()) walkZoneTree(child);
  };
  walkZoneTree(zoneTreeRoot);
  zoneOrder.set("", zoneOrder.size);
  return { zonePartsOf, zoneOrder, maxZoneDepth };
}

export type SectionTopology = {
  nodeCount: number;
  edgeCount: number;
  maxRank: number;
  zoneCount: number;
  maxZoneDepth: number;
  backEdgeCount: number;
};

/** Inspect structural metrics of a graph section for presentation mode selection. */
export function analyzeSectionTopology(section: EditorialSection): SectionTopology {
  const merged = mergeParallelEdges(section.edges);
  const ranks = assignRanks(section.nodes, merged, section.direction);
  const { zoneOrder, maxZoneDepth } = computeZoneOrder(section.nodes);
  const maxRank = section.nodes.length ? Math.max(0, ...[...ranks.values()]) : 0;
  let backEdgeCount = 0;
  for (const e of merged) {
    if (e.from === e.to) continue;
    if ((ranks.get(e.to) ?? 0) < (ranks.get(e.from) ?? 0)) backEdgeCount++;
  }
  return {
    nodeCount: section.nodes.length,
    edgeCount: section.edges.length,
    maxRank,
    zoneCount: Math.max(0, zoneOrder.size - 1),
    maxZoneDepth,
    backEdgeCount,
  };
}

function buildSectionSvg(
  section: EditorialSection,
  sectionIndex: number,
  slugPrefix: string,
  options?: {
    theme?: "auto" | "light" | "dark";
    profile?: ThemeProfile;
    density?: LayoutDensity;
    layout?: LayoutMode;
    edgeStyle?: EdgeStyle;
  },
): { svg: string; width: number; height: number } {
  if (options?.layout === "bands" || options?.layout === "columns") {
    return buildBandedSectionSvg(section, sectionIndex, slugPrefix, options);
  }
  const density: LayoutDensity = options?.density ?? "balanced";
  const edgeStyle: EdgeStyle = options?.edgeStyle ?? "rounded";
  const dir = section.direction;
  const mergedEdges = mergeParallelEdges(section.edges);
  const ranks = assignRanks(section.nodes, mergedEdges, dir);

  const nodeMap = new Map<string, LayoutNode>();
  const leftPortsCount = new Map<string, number>();
  const rightPortsCount = new Map<string, number>();
  const topPortsCount = new Map<string, number>();
  const bottomPortsCount = new Map<string, number>();
  const bumpSide = (m: Map<string, number>, id: string) => m.set(id, (m.get(id) ?? 0) + 1);

  for (const n of section.nodes) {
    if (n.start) {
      bumpSide(dir === "LR" ? leftPortsCount : topPortsCount, n.id);
    }
  }
  for (const e of mergedEdges) {
    if (e.from === e.to) continue;
    const rf = ranks.get(e.from) ?? 0;
    const rt = ranks.get(e.to) ?? 0;
    if (rf === rt) {
      if (dir === "LR") {
        bumpSide(bottomPortsCount, e.from);
        bumpSide(topPortsCount, e.to);
      } else {
        bumpSide(rightPortsCount, e.from);
        bumpSide(leftPortsCount, e.to);
      }
      continue;
    }
    const fwd = rt > rf;
    if (dir === "LR") {
      bumpSide(fwd ? rightPortsCount : leftPortsCount, e.from);
      bumpSide(fwd ? leftPortsCount : rightPortsCount, e.to);
    } else {
      bumpSide(fwd ? bottomPortsCount : topPortsCount, e.from);
      bumpSide(fwd ? topPortsCount : bottomPortsCount, e.to);
    }
  }

  for (const n of section.nodes) {
    const lrMax = Math.max(leftPortsCount.get(n.id) ?? 0, rightPortsCount.get(n.id) ?? 0);
    const tbMax = Math.max(topPortsCount.get(n.id) ?? 0, bottomPortsCount.get(n.id) ?? 0);
    const isHealthyPhase =
      Boolean(n.phaseColor) &&
      (n.tone === undefined || n.tone === "default" || n.tone === "muted");
    const sized = nodeSize(n, dir, lrMax, tbMax, isHealthyPhase, density);
    nodeMap.set(n.id, {
      ...n,
      titleLines: sized.titleLines,
      subLines: sized.subLines,
      rank: ranks.get(n.id) ?? 0,
      order: 0,
      x: 0,
      y: 0,
      w: sized.w,
      h: sized.h,
      cx: 0,
      cy: 0,
    });
  }

  const maxRank = Math.max(0, ...[...nodeMap.values()].map((n) => n.rank));
  const byRank: LayoutNode[][] = Array.from({ length: maxRank + 1 }, () => []);
  for (const n of nodeMap.values()) byRank[n.rank].push(n);

  const zonePartsOf = (z?: string): string[] =>
    z ? z.split(" / ").map((s) => s.trim()).filter(Boolean) : [];

  // Build hierarchical tree-DFS order so nested C4 boundaries stay contiguous across every rank
  type ZoneTreeNode = { children: Map<string, ZoneTreeNode>; fullPath?: string };
  const zoneTreeRoot: ZoneTreeNode = { children: new Map() };
  const distinctZonedPaths = new Set<string>();
  let maxZoneDepth = 0;
  for (const n of section.nodes) {
    const parts = zonePartsOf(n.zone);
    if (!parts.length) continue;
    distinctZonedPaths.add(parts.join(" / "));
    maxZoneDepth = Math.max(maxZoneDepth, parts.length);
    let cur = zoneTreeRoot;
    for (let pi = 0; pi < parts.length; pi++) {
      const part = parts[pi];
      let next = cur.children.get(part);
      if (!next) {
        next = { children: new Map() };
        cur.children.set(part, next);
      }
      cur = next;
    }
    cur.fullPath = parts.join(" / ");
  }

  const zoneOrder = new Map<string, number>();
  const walkZoneTree = (node: ZoneTreeNode) => {
    if (node.fullPath && !zoneOrder.has(node.fullPath)) {
      zoneOrder.set(node.fullPath, zoneOrder.size);
    }
    for (const child of node.children.values()) {
      walkZoneTree(child);
    }
  };
  walkZoneTree(zoneTreeRoot);
  zoneOrder.set("", zoneOrder.size);

  // Normalize stored n.zone strings identically to " / "-joined paths
  for (const n of nodeMap.values()) {
    const parts = zonePartsOf(n.zone);
    n.zone = parts.length ? parts.join(" / ") : undefined;
  }

  orderRanks(byRank, mergedEdges, zoneOrder);

  // Pair reciprocal edges (u->v and v->u) so they travel in clean parallel tracks
  const pairIndexMap = new Map<string, number>();
  for (const e of mergedEdges) {
    if (e.from === e.to) continue;
    const rev = mergedEdges.find((other) => other.from === e.to && other.to === e.from);
    if (rev) {
      const pairKey = [e.from, e.to].sort().join("\0");
      if (!pairIndexMap.has(pairKey)) pairIndexMap.set(pairKey, pairIndexMap.size);
    }
  }

  // Classify every merged edge
  const classEdges: ClassEdge[] = [];
  for (let idx = 0; idx < mergedEdges.length; idx++) {
    const edge = mergedEdges[idx];
    const u = nodeMap.get(edge.from);
    const v = nodeMap.get(edge.to);
    if (!u || !v) continue;

    const parts = formatEdgeParts(edge.label, edge.badges);

    let kind: EdgeKind;
    if (u.id === v.id) {
      kind = "self";
    } else if (u.rank === v.rank) {
      kind = Math.abs(u.order - v.order) === 1 ? "sameRankAdjacent" : "sameRankNonAdjacent";
    } else if (Math.abs(v.rank - u.rank) === 1) {
      kind = "adjacent";
    } else {
      kind = "bus";
    }

    const pairOrder = u.id < v.id ? 0 : 1;
    classEdges.push({
      idx,
      edge,
      u,
      v,
      kind,
      shortLabel: parts.shortLabel,
      labelText: parts.labelText,
      badgeList: parts.badgeList,
      pillW: parts.pillW,
      pillH: parts.pillH,
      minR: Math.min(u.rank, v.rank),
      maxR: Math.max(u.rank, v.rank),
      pairOrder,
    });
  }

  // Phase 1: Cross-axis placement (y/cy in LR, x/cx in TD) so actual vertical/horizontal coordinates
  // inform bus-side assignment, direct vertical bus exits, 1-bend L-edge port selection, and gutter sizes.
  const hasZones = [...nodeMap.values()].some((n) => n.zone);
  const useBandZones = hasZones && (distinctZonedPaths.size >= 2 || maxZoneDepth >= 2);
  const zonePadX = density === "compact" ? 10 : density === "spacious" ? 22 : 18;
  const zonePadTop = density === "compact" ? 28 : density === "spacious" ? 40 : 34;
  const zonePadBottom = density === "compact" ? 10 : density === "spacious" ? 22 : 18;
  const zoneWallGap = density === "compact" ? 8 : density === "spacious" ? 24 : 16;

  // Compute exact rank span of every zone prefix for per-gutter wall sizing & 2D interval packing
  const prefixRankSpan = new Map<string, { minR: number; maxR: number; parts: string[] }>();
  if (useBandZones) {
    for (const n of nodeMap.values()) {
      const parts = zonePartsOf(n.zone);
      for (let d = 1; d <= parts.length; d++) {
        const pk = parts.slice(0, d).join(" / ");
        const cur = prefixRankSpan.get(pk);
        if (!cur) {
          prefixRankSpan.set(pk, { minR: n.rank, maxR: n.rank, parts: parts.slice(0, d) });
        } else {
          cur.minR = Math.min(cur.minR, n.rank);
          cur.maxR = Math.max(cur.maxR, n.rank);
        }
      }
    }
  }

  const hasDirectSameAdj = (a: LayoutNode, b: LayoutNode) =>
    classEdges.some(
      (ce) =>
        ce.kind === "sameRankAdjacent" &&
        ((ce.u.id === a.id && ce.v.id === b.id) || (ce.u.id === b.id && ce.v.id === a.id)),
    );

  const selfLoopCount = classEdges.filter((ce) => ce.kind === "self").length;
  const selfLoopNodesSet = new Set(classEdges.filter((ce) => ce.kind === "self").map((ce) => ce.u.id));

  const lrSameEdgeGap = density === "compact" ? 50 : density === "spacious" ? 76 : 68;
  const lrNodeGap = density === "compact" ? 24 : density === "spacious" ? 50 : 40;
  const lrZonedSameEdgeGap = density === "compact" ? 46 : density === "spacious" ? 68 : 58;
  const lrZonedNodeGap = density === "compact" ? 20 : density === "spacious" ? 40 : 32;
  const lrZoneSep = density === "compact" ? 16 : density === "spacious" ? 34 : 28;
  const tdSameEdgeGap = density === "compact" ? 100 : density === "spacious" ? 156 : 140;
  const tdNodeGap = density === "compact" ? 24 : density === "spacious" ? 50 : 40;
  const tdZonedSameEdgeGap = density === "compact" ? 92 : density === "spacious" ? 136 : 120;
  const tdZonedNodeGap = density === "compact" ? 20 : density === "spacious" ? 44 : 34;
  const tdZoneSep = density === "compact" ? 18 : density === "spacious" ? 40 : 32;
  const trackGapLR = density === "compact" ? 10 : density === "spacious" ? 24 : 16;
  const trackGapTD = density === "compact" ? 14 : density === "spacious" ? 26 : 18;

  if (useBandZones) {
    const isRankInsideZones = (r: number) =>
      [...prefixRankSpan.values()].some((sp) => sp.minR <= r && r <= sp.maxR);

    const memberSpanLR = (members: LayoutNode[], sameGap: number, normalGap: number) => {
      let sum = 0;
      for (let i = 0; i < members.length; i++) {
        const selfGap = selfLoopNodesSet.has(members[i].id) ? 64 : 0;
        if (i > 0) sum += Math.max(hasDirectSameAdj(members[i - 1], members[i]) ? sameGap : normalGap, selfGap);
        else if (selfGap) sum += 56;
        sum += members[i].h;
      }
      return sum;
    };

    const placeMembersCrossLR = (members: LayoutNode[], topY: number, sameGap: number, normalGap: number) => {
      let y = topY;
      for (let i = 0; i < members.length; i++) {
        const selfGap = selfLoopNodesSet.has(members[i].id) ? 64 : 0;
        if (i > 0) y += Math.max(hasDirectSameAdj(members[i - 1], members[i]) ? sameGap : normalGap, selfGap);
        else if (selfGap) y += 56;
        const n = members[i];
        n.y = y;
        n.cy = n.y + round4(n.h / 2);
        y += n.h;
      }
    };

    const memberSpanTD = (members: LayoutNode[], sameGap: number, normalGap: number) => {
      let sum = 0;
      for (let i = 0; i < members.length; i++) {
        if (i > 0) sum += hasDirectSameAdj(members[i - 1], members[i]) ? sameGap : normalGap;
        sum += members[i].w;
      }
      return sum;
    };

    const placeMembersCrossTD = (members: LayoutNode[], leftX: number, sameGap: number, normalGap: number) => {
      let x = leftX;
      for (let i = 0; i < members.length; i++) {
        if (i > 0) x += hasDirectSameAdj(members[i - 1], members[i]) ? sameGap : normalGap;
        const n = members[i];
        n.x = x;
        n.cx = n.x + round4(n.w / 2);
        x += n.w;
      }
    };

    type ZonePackTrack = { lastMaxR: number; items: ZonePackItem[]; size: number };
    type ZonePackItem =
      | {
          kind: "zone";
          fullPath: string;
          minR: number;
          maxR: number;
          orderKey: number;
          tracks: ZonePackTrack[];
          leafMembersByRank?: Map<number, LayoutNode[]>;
          leafSpan?: number;
          outerSize: number;
          trackPos: number;
          trackSize: number;
        }
      | {
          kind: "direct";
          rank: number;
          members: LayoutNode[];
          minR: number;
          maxR: number;
          orderKey: number;
          outerSize: number;
          trackPos: number;
          trackSize: number;
        };

    const packIntoTracks = (items: ZonePackItem[], gap: number): { tracks: ZonePackTrack[]; innerSize: number } => {
      const sorted = [...items].sort((a, b) => a.minR - b.minR || a.maxR - b.maxR || a.orderKey - b.orderKey);
      const tracks: ZonePackTrack[] = [];
      for (const it of sorted) {
        let chosen = tracks.find((t) => it.minR > t.lastMaxR);
        if (!chosen) {
          chosen = { lastMaxR: -1, items: [], size: 0 };
          tracks.push(chosen);
        }
        chosen.items.push(it);
        chosen.lastMaxR = Math.max(chosen.lastMaxR, it.maxR);
        chosen.size = Math.max(chosen.size, it.outerSize);
      }
      const innerSize = tracks.reduce((s, t) => s + t.size, 0) + Math.max(0, tracks.length - 1) * gap;
      return { tracks, innerSize };
    };

    const axisAxisDir = dir === "LR";
    const trackGap = axisAxisDir ? trackGapLR : trackGapTD;
    const padStart = axisAxisDir ? zonePadTop : zonePadX;
    const padEnd = axisAxisDir ? zonePadBottom : zonePadX;

    const buildZonePackNode = (pk: string): ZonePackItem => {
      const depth = zonePartsOf(pk).length;
      const childPrefixes = [...prefixRankSpan.entries()]
        .filter(([, sp]) => sp.parts.length === depth + 1 && sp.parts.slice(0, depth).join(" / ") === pk)
        .map(([ck]) => ck);
      const span = prefixRankSpan.get(pk)!;

      if (!childPrefixes.length) {
        const leafMembersByRank = new Map<number, LayoutNode[]>();
        let leafSpan = axisAxisDir ? 48 : 132;
        for (let r = span.minR; r <= span.maxR; r++) {
          const members = byRank[r].filter((n) => n.zone === pk);
          if (!members.length) continue;
          leafMembersByRank.set(r, members);
          const s = axisAxisDir
            ? memberSpanLR(members, lrZonedSameEdgeGap, lrZonedNodeGap)
            : memberSpanTD(members, tdZonedSameEdgeGap, tdZonedNodeGap);
          leafSpan = Math.max(leafSpan, s);
        }
        return {
          kind: "zone",
          fullPath: pk,
          minR: span.minR,
          maxR: span.maxR,
          orderKey: zoneOrder.get(pk) ?? 0,
          tracks: [],
          leafMembersByRank,
          leafSpan,
          outerSize: padStart + leafSpan + padEnd,
          trackPos: 0,
          trackSize: 0,
        };
      }

      const subItems: ZonePackItem[] = childPrefixes.map((ck) => buildZonePackNode(ck));
      for (let r = span.minR; r <= span.maxR; r++) {
        const directMembers = byRank[r].filter((n) => n.zone === pk);
        if (!directMembers.length) continue;
        const ds = axisAxisDir
          ? memberSpanLR(directMembers, lrZonedSameEdgeGap, lrZonedNodeGap)
          : memberSpanTD(directMembers, tdZonedSameEdgeGap, tdZonedNodeGap);
        subItems.push({
          kind: "direct",
          rank: r,
          members: directMembers,
          minR: r,
          maxR: r,
          orderKey: zoneOrder.get(pk) ?? 0,
          outerSize: ds,
          trackPos: 0,
          trackSize: 0,
        });
      }
      const { tracks, innerSize } = packIntoTracks(subItems, trackGap);
      return {
        kind: "zone",
        fullPath: pk,
        minR: span.minR,
        maxR: span.maxR,
        orderKey: zoneOrder.get(pk) ?? 0,
        tracks,
        outerSize: padStart + Math.max(axisAxisDir ? 48 : 132, innerSize) + padEnd,
        trackPos: 0,
        trackSize: 0,
      };
    };

    const topPrefixes = [...prefixRankSpan.entries()]
      .filter(([, sp]) => sp.parts.length === 1)
      .map(([pk]) => pk);
    const rootPack = packIntoTracks(
      topPrefixes.map((pk) => buildZonePackNode(pk)),
      trackGap,
    );

    const leafBands = new Map<string, { start: number; size: number }>();
    const directPlacements: Array<{ rank: number; members: LayoutNode[]; start: number; size: number }> = [];

    const assignPackCoords = (tracks: ZonePackTrack[], origin: number) => {
      let cur = origin;
      for (const tr of tracks) {
        for (const it of tr.items) {
          const itemStart = cur + ceil4((tr.size - it.outerSize) / 2);
          it.trackPos = itemStart;
          it.trackSize = it.outerSize;
          if (it.kind === "direct") {
            directPlacements.push({ rank: it.rank, members: it.members, start: itemStart, size: it.outerSize });
          } else if (it.leafMembersByRank) {
            leafBands.set(it.fullPath, { start: itemStart + padStart, size: it.leafSpan ?? it.outerSize - padStart - padEnd });
          } else {
            assignPackCoords(it.tracks, itemStart + padStart);
          }
        }
        cur += tr.size + trackGap;
      }
    };

    if (dir === "LR") {
      assignPackCoords(rootPack.tracks, 0);
      const zonedBottom = rootPack.innerSize;
      for (let r = 0; r <= maxRank; r++) {
        const list = byRank[r];
        const rankHasZoned = isRankInsideZones(r);
        for (const [zk, band] of leafBands) {
          const members = list.filter((n) => n.zone === zk);
          if (!members.length) continue;
          const totalH = memberSpanLR(members, lrZonedSameEdgeGap, lrZonedNodeGap);
          const y0 = ceil4(band.start + Math.max(0, (band.size - totalH) / 2));
          placeMembersCrossLR(members, y0, lrZonedSameEdgeGap, lrZonedNodeGap);
        }
        for (const dp of directPlacements) {
          if (dp.rank !== r) continue;
          placeMembersCrossLR(dp.members, dp.start, lrZonedSameEdgeGap, lrZonedNodeGap);
        }
        const unzoned = list.filter((n) => !n.zone);
        if (unzoned.length) {
          const totalH = memberSpanLR(unzoned, lrSameEdgeGap, lrNodeGap);
          const y0 = rankHasZoned
            ? ceil4(zonedBottom + (density === "compact" ? 30 : 48))
            : ceil4(Math.max(0, (zonedBottom - totalH) / 2));
          placeMembersCrossLR(unzoned, y0, lrSameEdgeGap, lrNodeGap);
        }
      }
    } else {
      assignPackCoords(rootPack.tracks, 0);
      const zonedRight = rootPack.innerSize;
      for (let r = 0; r <= maxRank; r++) {
        const list = byRank[r];
        const rankHasZoned = isRankInsideZones(r);
        for (const [zk, band] of leafBands) {
          const members = list.filter((n) => n.zone === zk);
          if (!members.length) continue;
          const totalW = memberSpanTD(members, tdZonedSameEdgeGap, tdZonedNodeGap);
          const x0 = ceil4(band.start + Math.max(0, (band.size - totalW) / 2));
          placeMembersCrossTD(members, x0, tdZonedSameEdgeGap, tdZonedNodeGap);
        }
        for (const dp of directPlacements) {
          if (dp.rank !== r) continue;
          placeMembersCrossTD(dp.members, dp.start, tdZonedSameEdgeGap, tdZonedNodeGap);
        }
        const unzoned = list.filter((n) => !n.zone);
        if (unzoned.length) {
          const totalW = memberSpanTD(unzoned, tdSameEdgeGap, tdNodeGap);
          const x0 = rankHasZoned
            ? ceil4(zonedRight + (density === "compact" ? 28 : 40))
            : ceil4(Math.max(0, (zonedRight - totalW) / 2));
          placeMembersCrossTD(unzoned, x0, tdSameEdgeGap, tdNodeGap);
        }
      }
    }
  } else if (dir === "LR") {
    const rankHeights: number[] = byRank.map((list) => {
      let total = 0;
      for (let i = 0; i < list.length; i++) {
        if (i > 0) {
          const sameEdge = hasDirectSameAdj(list[i - 1], list[i]);
          const extraZone = list[i].zone !== list[i - 1].zone ? lrZoneSep : 0;
          total += (sameEdge ? lrSameEdgeGap : lrNodeGap) + extraZone;
        }
        total += list[i].h;
      }
      return total;
    });
    const maxColH = Math.max(88, ...rankHeights);

    for (let r = 0; r <= maxRank; r++) {
      const list = byRank[r];
      let y = ceil4(Math.max(0, (maxColH - rankHeights[r]) / 2));
      for (let i = 0; i < list.length; i++) {
        if (i > 0) {
          const sameEdge = hasDirectSameAdj(list[i - 1], list[i]);
          const extraZone = list[i].zone !== list[i - 1].zone ? lrZoneSep : 0;
          y += (sameEdge ? lrSameEdgeGap : lrNodeGap) + extraZone;
        }
        const n = list[i];
        n.y = y;
        n.cy = n.y + round4(n.h / 2);
        y += n.h;
      }
    }

    // Balanced vertical alignment pass: gently center sparse ranks toward their peers
    if (!hasZones) {
      for (let vPass = 0; vPass < 2; vPass++) {
        for (let r = 0; r <= maxRank; r++) {
          const list = byRank[r];
          if (list.length !== 1) continue;
          const n = list[0];
          const peers = mergedEdges
            .filter((e) => (e.from === n.id || e.to === n.id) && e.from !== e.to)
            .map((e) => nodeMap.get(e.from === n.id ? e.to : e.from)!)
            .filter((p) => p && p.rank !== n.rank);
          if (!peers.length) continue;
          let wSum = 0;
          let cySum = 0;
          for (const p of peers) {
            const w = Math.abs(p.rank - n.rank) === 1 ? 2 : 1;
            wSum += w;
            cySum += p.cy * w;
          }
          const targetCy = round4(cySum / wSum);
          const clampedCy = Math.max(round4(n.h / 2), Math.min(maxColH - round4(n.h / 2), targetCy));
          n.cy = clampedCy;
          n.y = clampedCy - round4(n.h / 2);
        }
      }
    }
  } else {
    const rankWidths: number[] = byRank.map((list) => {
      let total = 0;
      for (let i = 0; i < list.length; i++) {
        if (i > 0) {
          const sameEdge = hasDirectSameAdj(list[i - 1], list[i]);
          const extraZone = list[i].zone !== list[i - 1].zone ? tdZoneSep : 0;
          total += (sameEdge ? tdSameEdgeGap : tdNodeGap) + extraZone;
        }
        total += list[i].w;
      }
      return total;
    });
    const maxRowW = Math.max(260, ...rankWidths);

    for (let r = 0; r <= maxRank; r++) {
      const list = byRank[r];
      let x = ceil4(Math.max(0, (maxRowW - rankWidths[r]) / 2));
      for (let i = 0; i < list.length; i++) {
        if (i > 0) {
          const sameEdge = hasDirectSameAdj(list[i - 1], list[i]);
          const extraZone = list[i].zone !== list[i - 1].zone ? tdZoneSep : 0;
          x += (sameEdge ? tdSameEdgeGap : tdNodeGap) + extraZone;
        }
        const n = list[i];
        n.x = x;
        n.cx = n.x + round4(n.w / 2);
        x += n.w;
      }
    }
  }

  // Geometric normalized cross-axis position after Phase 1 placement
  const crossNodes = [...nodeMap.values()];
  const crossMin =
    dir === "LR" ? Math.min(...crossNodes.map((n) => n.y)) : Math.min(...crossNodes.map((n) => n.x));
  const crossMax =
    dir === "LR"
      ? Math.max(...crossNodes.map((n) => n.y + n.h))
      : Math.max(...crossNodes.map((n) => n.x + n.w));
  const normCrossPos = (n: LayoutNode) =>
    ((dir === "LR" ? n.cy : n.cx) - crossMin) / Math.max(1, crossMax - crossMin);

  // Assign outer bus sides geometrically by actual cross-axis position, keeping reciprocal pairs together
  const busPairSide = new Map<string, Side>();
  const busEdges = classEdges.filter((ce) => ce.kind === "bus");
  const sideCounts: Record<Side, number> = { top: 0, bottom: 0, left: 0, right: 0 };
  for (const ce of busEdges) {
    const pairKey = [ce.u.id, ce.v.id].sort().join("\0");
    let side = busPairSide.get(pairKey);
    if (!side) {
      const posAvg = (normCrossPos(ce.u) + normCrossPos(ce.v)) / 2;
      if (dir === "LR") {
        if (posAvg < 0.48) side = "top";
        else if (posAvg > 0.52) side = "bottom";
        else side = sideCounts.top <= sideCounts.bottom ? "top" : "bottom";
      } else {
        if (posAvg < 0.48) side = "left";
        else if (posAvg > 0.52) side = "right";
        else side = sideCounts.right <= sideCounts.left ? "right" : "left";
      }
      busPairSide.set(pairKey, side);
    }
    ce.busSide = side;
    sideCounts[side]++;
  }

  busEdges.sort((a, b) => {
    const spanA = a.maxR - a.minR;
    const spanB = b.maxR - b.minR;
    if (spanA !== spanB) return spanA - spanB;
    if ((a.pairOrder ?? 0) !== (b.pairOrder ?? 0)) return (b.pairOrder ?? 0) - (a.pairOrder ?? 0);
    return a.idx - b.idx;
  });

  const assignedBySide: Record<Side, ClassEdge[]> = { top: [], bottom: [], left: [], right: [] };
  const busMaxTracks: Record<Side, number> = { top: 0, bottom: 0, left: 0, right: 0 };
  const spansOverlap = (a: ClassEdge, b: ClassEdge) => a.minR <= b.maxR && b.minR <= a.maxR;

  const selfLoopNodes = selfLoopNodesSet;
  const selfLoopBothSidesTop = new Set<string>();
  if (dir === "LR") {
    for (const nodeId of selfLoopNodes) {
      let hasLeft = false;
      let hasRight = false;
      for (const ce of busEdges) {
        if ((ce.busSide ?? "top") !== "top") continue;
        if (ce.u.id === nodeId) {
          if (ce.v.rank < ce.u.rank) hasLeft = true;
          else if (ce.v.rank > ce.u.rank) hasRight = true;
        } else if (ce.v.id === nodeId) {
          if (ce.u.rank < ce.v.rank) hasLeft = true;
          else if (ce.u.rank > ce.v.rank) hasRight = true;
        }
      }
      if (hasLeft && hasRight) selfLoopBothSidesTop.add(nodeId);
    }
  }

  const hasZoneOpeningAt = (node: LayoutNode): boolean => {
    if (!node.zone || !prefixRankSpan.size) return false;
    const parts = zonePartsOf(node.zone);
    for (let d = 1; d <= parts.length; d++) {
      const sp = prefixRankSpan.get(parts.slice(0, d).join(" / "));
      if (sp && sp.minR === node.rank) return true;
    }
    return false;
  };

  // Allow direct orthogonal bus connections on topmost/bottommost (or leftmost/rightmost) nodes,
  // including zoned nodes except top exits right under a zone-opening header title.
  const canDirectBus = (node: LayoutNode, side: Side): boolean => {
    const col = byRank[node.rank];
    if (dir === "LR") {
      if (side === "top") {
        return (
          !col.some((o) => o.id !== node.id && o.y < node.y) &&
          !selfLoopBothSidesTop.has(node.id) &&
          !hasZoneOpeningAt(node)
        );
      }
      if (side === "bottom") {
        return !col.some((o) => o.id !== node.id && o.y + o.h > node.y + node.h);
      }
      return false;
    }
    if (side === "left") return !col.some((o) => o.id !== node.id && o.x < node.x);
    if (side === "right") return !col.some((o) => o.id !== node.id && o.x + o.w > node.x + node.w);
    return false;
  };

  const directBusSides = new Set<string>();
  const enableBusPalette = busEdges.length >= 3;
  const preferredBusColor = (ce: ClassEdge): number => {
    if (ce.u.tone === "closed") return 5;
    if (ce.u.tone === "warn") return 3;
    switch (ce.u.phaseColor) {
      case "blue":
        return 0;
      case "teal":
        return 1;
      case "purple":
        return 2;
      case "orange":
      case "tan":
      case "yellow":
        return 3;
      case "pink":
        return 4;
      default:
        return 0;
    }
  };
  for (const ce of busEdges) {
    const side = ce.busSide ?? (dir === "LR" ? "top" : "right");
    let maxOverlapTrack = -1;
    const usedColors = new Set<number>();
    for (const prev of assignedBySide[side]) {
      if (spansOverlap(ce, prev)) {
        maxOverlapTrack = Math.max(maxOverlapTrack, prev.busTrack ?? 0);
        if (prev.busColorIdx !== undefined) usedColors.add(prev.busColorIdx);
      }
    }
    ce.busTrack = maxOverlapTrack + 1;
    if (enableBusPalette && (ce.edge.tone ?? "muted") === "muted") {
      const pref = preferredBusColor(ce);
      if (!usedColors.has(pref)) {
        ce.busColorIdx = pref;
      } else {
        let picked: number | undefined;
        for (let ci = 0; ci < 6; ci++) {
          if (!usedColors.has(ci)) {
            picked = ci;
            break;
          }
        }
        ce.busColorIdx = picked ?? (assignedBySide[side].length % 6);
      }
    }
    ce.busDirectFrom = canDirectBus(ce.u, side);
    ce.busDirectTo = canDirectBus(ce.v, side);
    if (ce.busDirectFrom) directBusSides.add(`${ce.u.id}:${side}`);
    if (ce.busDirectTo) directBusSides.add(`${ce.v.id}:${side}`);
    assignedBySide[side].push(ce);
    busMaxTracks[side] = Math.max(busMaxTracks[side], ce.busTrack + 1);
  }

  // Detect steep cross-track adjacent edges that can cleanly use a 1-bend L-connector (top/bottom in LR, left/right in TD)
  const sameRankUsedSides = new Set<string>();
  for (const ce of classEdges) {
    if (ce.kind !== "sameRankAdjacent") continue;
    if (dir === "LR") {
      const uAbove = ce.u.y < ce.v.y;
      sameRankUsedSides.add(`${ce.u.id}:${uAbove ? "bottom" : "top"}`);
      sameRankUsedSides.add(`${ce.v.id}:${uAbove ? "top" : "bottom"}`);
    } else {
      const uLeft = ce.u.x < ce.v.x;
      sameRankUsedSides.add(`${ce.u.id}:${uLeft ? "right" : "left"}`);
      sameRankUsedSides.add(`${ce.v.id}:${uLeft ? "left" : "right"}`);
    }
  }
  const lEdgeClaims = new Map<string, number>();
  const claimLEdgeSide = (id: string, side: Side) => {
    const k = `${id}:${side}`;
    lEdgeClaims.set(k, (lEdgeClaims.get(k) ?? 0) + 1);
  };
  const sideFreeForLEdge = (node: LayoutNode, side: Side): boolean => {
    if (side === "top" && selfLoopNodes.has(node.id)) return false;
    if (directBusSides.has(`${node.id}:${side}`)) return false;
    if (sameRankUsedSides.has(`${node.id}:${side}`)) return false;
    if (side === "top" && hasZoneOpeningAt(node)) return false;
    return (lEdgeClaims.get(`${node.id}:${side}`) ?? 0) < 2;
  };
  const columnVerticallyClear = (rank: number, yA: number, yB: number, skipA: string, skipB: string): boolean => {
    const lo = Math.min(yA, yB);
    const hi = Math.max(yA, yB);
    return !byRank[rank].some(
      (o) => o.id !== skipA && o.id !== skipB && o.y - 8 < hi && o.y + o.h + 8 > lo,
    );
  };
  const columnHorizontallyClear = (rank: number, xA: number, xB: number, skipA: string, skipB: string): boolean => {
    const lo = Math.min(xA, xB);
    const hi = Math.max(xA, xB);
    return !byRank[rank].some(
      (o) => o.id !== skipA && o.id !== skipB && o.x - 8 < hi && o.x + o.w + 8 > lo,
    );
  };

  for (const ce of classEdges) {
    if (ce.kind !== "adjacent") continue;
    if (dir === "LR") {
      if (Math.abs(ce.v.cy - ce.u.cy) < (ce.u.h + ce.v.h) / 2 + 24) continue;
      const targetSideFrom: Side = ce.v.cy > ce.u.cy ? "bottom" : "top";
      const targetSideTo: Side = ce.u.cy < ce.v.cy ? "top" : "bottom";
      if (
        sideFreeForLEdge(ce.u, targetSideFrom) &&
        columnVerticallyClear(ce.u.rank, ce.u.cy, ce.v.cy, ce.u.id, ce.v.id)
      ) {
        ce.lEdgeMode = "exit-cross";
        ce.lCrossSide = targetSideFrom;
        claimLEdgeSide(ce.u.id, targetSideFrom);
      } else if (
        sideFreeForLEdge(ce.v, targetSideTo) &&
        columnVerticallyClear(ce.v.rank, ce.u.cy, ce.v.cy, ce.u.id, ce.v.id)
      ) {
        ce.lEdgeMode = "enter-cross";
        ce.lCrossSide = targetSideTo;
        claimLEdgeSide(ce.v.id, targetSideTo);
      }
    } else {
      if (Math.abs(ce.v.cx - ce.u.cx) < (ce.u.w + ce.v.w) / 2 + 28) continue;
      const targetSideFrom: Side = ce.v.cx > ce.u.cx ? "right" : "left";
      const targetSideTo: Side = ce.u.cx < ce.v.cx ? "left" : "right";
      if (
        sideFreeForLEdge(ce.u, targetSideFrom) &&
        columnHorizontallyClear(ce.u.rank, ce.u.cx, ce.v.cx, ce.u.id, ce.v.id)
      ) {
        ce.lEdgeMode = "exit-cross";
        ce.lCrossSide = targetSideFrom;
        claimLEdgeSide(ce.u.id, targetSideFrom);
      } else if (
        sideFreeForLEdge(ce.v, targetSideTo) &&
        columnHorizontallyClear(ce.v.rank, ce.u.cx, ce.v.cx, ce.u.id, ce.v.id)
      ) {
        ce.lEdgeMode = "enter-cross";
        ce.lCrossSide = targetSideTo;
        claimLEdgeSide(ce.v.id, targetSideTo);
      }
    }
  }

  // Wrap long adjacent/sameRankNonAdjacent pills cleanly into 2 compact lines when density is compact
  if (density === "compact" && dir === "LR") {
    for (const ce of classEdges) {
      if (ce.kind !== "adjacent" && ce.kind !== "sameRankNonAdjacent") continue;
      const wrapped = formatEdgeParts(ce.edge.label, ce.edge.badges, ce.lEdgeMode ? 14 : 11);
      ce.shortLabel = wrapped.shortLabel;
      ce.labelText = wrapped.labelText;
      ce.pillLines = wrapped.pillLines;
      ce.pillW = wrapped.pillW;
      ce.pillH = wrapped.pillH;
    }
  }

  // Now compute exact gutter lanes & label widths after smart L-edges & compact pill wrapping
  const gutterLanes = new Map<number, number>();
  const gutterMaxLabel = new Map<number, number>();
  for (let r = -1; r <= maxRank; r++) {
    gutterLanes.set(r, 0);
    gutterMaxLabel.set(r, 0);
  }
  const bumpGutter = (g: number, pillW: number, addLane = true) => {
    if (addLane) gutterLanes.set(g, (gutterLanes.get(g) ?? 0) + 1);
    gutterMaxLabel.set(g, Math.max(gutterMaxLabel.get(g) ?? 0, pillW));
  };

  for (const ce of classEdges) {
    if (ce.kind === "sameRankNonAdjacent") {
      const r = ce.u.rank;
      const gRight = r < maxRank ? r : r - 1;
      const gLeft = r > 0 ? r - 1 : r;
      const g = (gutterLanes.get(gRight) ?? 0) <= (gutterLanes.get(gLeft) ?? 0) ? gRight : gLeft;
      ce.gutterIdx = g;
      bumpGutter(g, ce.pillW, true);
    } else if (ce.kind === "adjacent") {
      const g = Math.min(ce.u.rank, ce.v.rank);
      ce.gutterIdx = g;
      if (ce.lEdgeMode) {
        if (dir === "LR") {
          const vertDrop = Math.abs(ce.v.cy - ce.u.cy) - (ce.u.h + ce.v.h) / 2;
          const halfSpan = Math.floor((ce.lEdgeMode === "exit-cross" ? ce.u.w : ce.v.w) / 2);
          const extraNeed = vertDrop >= 56 ? 0 : Math.max(0, ce.pillW - halfSpan + 12);
          bumpGutter(g, extraNeed, false);
        } else {
          const horizSpan = Math.abs(ce.v.cx - ce.u.cx) - (ce.u.w + ce.v.w) / 2;
          const halfSpan = Math.floor((ce.lEdgeMode === "exit-cross" ? ce.u.h : ce.v.h) / 2);
          const extraNeed = horizSpan >= 56 ? 0 : Math.max(0, ce.pillH - halfSpan + 12);
          bumpGutter(g, extraNeed, false);
        }
      } else {
        bumpGutter(g, ce.pillW, true);
      }
    }
  }

  for (const ce of busEdges) {
    const gOut = ce.v.rank > ce.u.rank ? ce.u.rank : ce.u.rank - 1;
    const gIn = ce.v.rank > ce.u.rank ? ce.v.rank - 1 : ce.v.rank;
    if (!ce.busDirectFrom) bumpGutter(gOut, 0, true);
    if (!ce.busDirectTo) bumpGutter(gIn, 0, true);
  }

  const gutterLeftSlots = new Map<number, ClassEdge[]>();
  const gutterRightSlots = new Map<number, ClassEdge[]>();
  for (const ce of busEdges) {
    const gOut = ce.v.rank > ce.u.rank ? ce.u.rank : ce.u.rank - 1;
    const gIn = ce.v.rank > ce.u.rank ? ce.v.rank - 1 : ce.v.rank;
    if (ce.v.rank > ce.u.rank) {
      if (!ce.busDirectFrom) {
        const l = gutterLeftSlots.get(gOut) ?? [];
        l.push(ce);
        gutterLeftSlots.set(gOut, l);
      }
      if (!ce.busDirectTo) {
        const r = gutterRightSlots.get(gIn) ?? [];
        r.push(ce);
        gutterRightSlots.set(gIn, r);
      }
    } else {
      if (!ce.busDirectFrom) {
        const r = gutterRightSlots.get(gOut) ?? [];
        r.push(ce);
        gutterRightSlots.set(gOut, r);
      }
      if (!ce.busDirectTo) {
        const l = gutterLeftSlots.get(gIn) ?? [];
        l.push(ce);
        gutterLeftSlots.set(gIn, l);
      }
    }
  }

  const closingChainAt = (r: number): number => {
    if (!useBandZones || r < 0 || r > maxRank) return 0;
    let best = 0;
    for (const [, span] of prefixRankSpan) {
      if (span.maxR !== r) continue;
      let chain = 0;
      for (let d = span.parts.length; d >= 1; d--) {
        const anc = prefixRankSpan.get(span.parts.slice(0, d).join(" / "));
        if (anc && anc.maxR === r) chain++;
        else break;
      }
      if (chain > best) best = chain;
    }
    return best;
  };

  const openingChainAt = (r: number): number => {
    if (!useBandZones || r < 0 || r > maxRank) return 0;
    let best = 0;
    for (const [, span] of prefixRankSpan) {
      if (span.minR !== r) continue;
      let chain = 0;
      for (let d = span.parts.length; d >= 1; d--) {
        const anc = prefixRankSpan.get(span.parts.slice(0, d).join(" / "));
        if (anc && anc.minR === r) chain++;
        else break;
      }
      if (chain > best) best = chain;
    }
    return best;
  };

  // Compute non-double-counted per-gutter sizes (walls added only to lane/wall channel)
  const minGutterLR = density === "compact" ? 68 : density === "spacious" ? 152 : 128;
  const minGutterTD = density === "compact" ? 52 : density === "spacious" ? 104 : 88;
  const labelNeedPad = density === "compact" ? 20 : density === "spacious" ? 64 : 52;
  const laneStep = density === "compact" ? 11 : density === "spacious" ? 18 : 16;
  const laneBase = density === "compact" ? 36 : density === "spacious" ? 76 : 64;
  const laneBaseTD = density === "compact" ? 36 : density === "spacious" ? 72 : 60;
  const wallEmptyPad = density === "compact" ? 28 : 48;

  const gutterSize = (r: number) => {
    const lanes = gutterLanes.get(r) ?? 0;
    const labelNeed = gutterMaxLabel.get(r) ?? 0;
    const closing = closingChainAt(r);
    const opening = openingChainAt(r + 1);
    const wallNeed =
      dir === "LR"
        ? closing * zonePadX + opening * zonePadX + (closing > 0 || opening > 0 ? zoneWallGap : 0)
        : closing * zonePadBottom + opening * zonePadTop + (closing > 0 || opening > 0 ? zoneWallGap : 0);
    if (r < 0 || r >= maxRank) {
      return Math.max(lanes > 0 ? Math.max(48, ceil4(lanes * 14 + 24)) : 24, wallNeed > 0 ? wallNeed + 8 : 0);
    }
    if (dir === "LR") {
      const pillNeed = labelNeed > 0 ? labelNeed + labelNeedPad : 0;
      const laneWallNeed =
        lanes > 0 ? lanes * laneStep + laneBase + wallNeed : wallNeed > 0 ? wallNeed + wallEmptyPad : 0;
      return Math.max(minGutterLR, ceil4(Math.max(pillNeed, laneWallNeed)));
    }
    const tdWallNeed =
      lanes > 0 ? lanes * laneStep + laneBaseTD + wallNeed : wallNeed > 0 ? wallNeed + wallEmptyPad : 0;
    return Math.max(minGutterTD, ceil4(tdWallNeed));
  };

  if (dir === "LR") {
    for (const ce of classEdges) {
      if (ce.kind !== "self") continue;
      const n = ce.u;
      const directTopCount = busEdges.filter(
        (b) =>
          (b.busSide ?? "top") === "top" &&
          ((b.u.id === n.id && b.busDirectFrom) || (b.v.id === n.id && b.busDirectTo)),
      ).length;
      const topBusSpan = directTopCount > 0 ? Math.max(44, 24 + (directTopCount - 1) * 18) : 0;
      const minW = directTopCount > 0 ? ceil4(topBusSpan + ce.pillW - 8) : ceil4(ce.pillW - 24);
      if (n.w < minW) n.w = minW;
    }
  }

  const busSpacing = density === "compact" ? 20 : density === "spacious" ? 30 : 26;
  const busBasePad = density === "compact" ? 18 : 24;
  const topBusBand =
    dir === "LR" ? Math.max(selfLoopCount ? 64 : 0, busMaxTracks.top * busSpacing + (busMaxTracks.top ? 14 : 0)) : selfLoopCount ? 64 : 0;
  const bottomBusBand = dir === "LR" ? busMaxTracks.bottom * busSpacing + (busMaxTracks.bottom ? 14 : 0) : 0;
  const leftBusBand = dir === "TD" ? busMaxTracks.left * busSpacing + (busMaxTracks.left ? 16 : 0) : 0;
  const rightBusBand = dir === "TD" ? busMaxTracks.right * busSpacing + (busMaxTracks.right ? 16 : 0) : 0;

  const startCount = [...nodeMap.values()].filter((n) => n.start).length;
  const marginX = density === "compact" ? 20 : density === "spacious" ? 44 : 36;
  const marginTop = density === "compact" ? 18 : density === "spacious" ? 40 : 32;

  const contentLeft =
    marginX +
    leftBusBand +
    (dir === "LR" && startCount ? 36 : 0) +
    (dir === "LR" ? Math.max(0, gutterSize(-1) - 24) : 0) +
    (hasZones ? Math.max(zonePadX, maxZoneDepth * zonePadX) : 0);
  const contentTop =
    marginTop + topBusBand + (dir === "TD" && startCount ? 28 : 0) + (hasZones ? Math.max(24, maxZoneDepth * zonePadTop) : 0);

  // Phase 2: Rank-axis placement (x/cx in LR, y/cy in TD) & cross-axis offset shift
  if (dir === "LR") {
    const rankMaxW: number[] = byRank.map((list) =>
      Math.max(density === "compact" ? 128 : 148, ...list.map((n) => n.w)),
    );
    let x = contentLeft;
    for (let r = 0; r <= maxRank; r++) {
      for (const n of byRank[r]) {
        n.x = x + ceil4((rankMaxW[r] - n.w) / 2);
        n.cx = n.x + round4(n.w / 2);
        n.y += contentTop;
        n.cy += contentTop;
      }
      x += rankMaxW[r] + gutterSize(r);
    }
  } else {
    const rankMaxH: number[] = byRank.map((list) =>
      Math.max(density === "compact" ? 48 : 56, ...list.map((n) => n.h)),
    );
    let y = contentTop;
    for (let r = 0; r <= maxRank; r++) {
      for (const n of byRank[r]) {
        n.x += contentLeft;
        n.cx += contentLeft;
        n.y = y + ceil4((rankMaxH[r] - n.h) / 2);
        n.cy = n.y + round4(n.h / 2);
      }
      y += rankMaxH[r] + gutterSize(r);
    }
  }

  // Compute safe hierarchical zone frames bottom-up (deepest C4 containers first -> outermost parent last)
  const zoneFrames: { title: string; fullPath: string; depth: number; rect: Rect }[] = [];
  if (hasZones) {
    const prefixMap = new Map<string, string[]>();
    for (const n of nodeMap.values()) {
      const parts = zonePartsOf(n.zone);
      for (let d = 1; d <= parts.length; d++) {
        const key = parts.slice(0, d).join(" / ");
        if (!prefixMap.has(key)) prefixMap.set(key, parts.slice(0, d));
      }
    }
    const isUnderPrefix = (pathStr: string | undefined, prefix: string): boolean =>
      pathStr === prefix || Boolean(pathStr && pathStr.startsWith(`${prefix} / `));

    const sortedPrefixes = [...prefixMap.entries()].sort((a, b) => b[1].length - a[1].length);
    for (const [pk, parts] of sortedPrefixes) {
      const members = [...nodeMap.values()].filter((n) => isUnderPrefix(n.zone, pk));
      if (!members.length) continue;
      const memberIds = new Set(members.map((m) => m.id));
      const childFrames = zoneFrames.filter(
        (zf) => zf.depth === parts.length && isUnderPrefix(zf.fullPath, pk),
      );
      const minX = Math.min(...members.map((m) => m.x), ...childFrames.map((cf) => cf.rect.x)) - zonePadX;
      const minY = Math.min(...members.map((m) => m.y), ...childFrames.map((cf) => cf.rect.y)) - zonePadTop;
      const maxX = Math.max(...members.map((m) => m.x + m.w), ...childFrames.map((cf) => cf.rect.x + cf.rect.w)) + zonePadX;
      const maxY = Math.max(...members.map((m) => m.y + m.h), ...childFrames.map((cf) => cf.rect.y + cf.rect.h)) + zonePadBottom;
      const rect: Rect = { x: minX, y: minY, w: maxX - minX, h: maxY - minY };

      const enclosesForeign = [...nodeMap.values()].some(
        (other) => !memberIds.has(other.id) && rectsOverlap(rect, other, 2),
      );
      const overlapsNonFamily = zoneFrames.some(
        (zf) => !isUnderPrefix(zf.fullPath, pk) && !isUnderPrefix(pk, zf.fullPath) && rectsOverlap(rect, zf.rect, 4),
      );
      if (!enclosesForeign && !overlapsNonFamily) {
        zoneFrames.push({
          title: parts[parts.length - 1],
          fullPath: pk,
          depth: parts.length - 1,
          rect,
        });
      }
    }
    zoneFrames.sort((a, b) => a.depth - b.depth);
  }

  const allNodes = [...nodeMap.values()];
  const boxMinX = Math.min(...allNodes.map((n) => n.x), ...zoneFrames.map((z) => z.rect.x));
  const boxMinY = Math.min(...allNodes.map((n) => n.y), ...zoneFrames.map((z) => z.rect.y));
  const boxMaxX = Math.max(...allNodes.map((n) => n.x + n.w), ...zoneFrames.map((z) => z.rect.x + z.rect.w));
  const boxMaxY = Math.max(...allNodes.map((n) => n.y + n.h), ...zoneFrames.map((z) => z.rect.y + z.rect.h));

  // Allocate ports along node sides
  type PortReq =
    | { kind: "edge"; ce: ClassEdge; role: "from" | "to"; side: Side; peerPos: number }
    | { kind: "start"; node: LayoutNode; side: Side; peerPos: number };
  const portGroups = new Map<string, PortReq[]>();
  const addPortReq = (nodeId: string, req: PortReq) => {
    const key = `${nodeId}:${req.side}`;
    const arr = portGroups.get(key) ?? [];
    arr.push(req);
    portGroups.set(key, arr);
  };

  for (const n of allNodes) {
    if (!n.start) continue;
    addPortReq(n.id, {
      kind: "start",
      node: n,
      side: dir === "LR" ? "left" : "top",
      peerPos: dir === "LR" ? n.cy : n.cx,
    });
  }

  for (const ce of classEdges) {
    if (ce.kind === "self") continue;
    if (ce.kind === "sameRankAdjacent") {
      if (dir === "LR") {
        const uAbove = ce.u.y < ce.v.y;
        const off = ce.sameRankOffset ?? 0;
        addPortReq(ce.u.id, {
          kind: "edge",
          ce,
          role: "from",
          side: uAbove ? "bottom" : "top",
          peerPos: ce.u.cx + off,
        });
        addPortReq(ce.v.id, {
          kind: "edge",
          ce,
          role: "to",
          side: uAbove ? "top" : "bottom",
          peerPos: ce.v.cx + off,
        });
      } else {
        const uLeft = ce.u.x < ce.v.x;
        const off = ce.sameRankOffset ?? 0;
        addPortReq(ce.u.id, {
          kind: "edge",
          ce,
          role: "from",
          side: uLeft ? "right" : "left",
          peerPos: ce.u.cy + off,
        });
        addPortReq(ce.v.id, {
          kind: "edge",
          ce,
          role: "to",
          side: uLeft ? "left" : "right",
          peerPos: ce.v.cy + off,
        });
      }
      continue;
    }

    if (ce.kind === "sameRankNonAdjacent") {
      const g = ce.gutterIdx ?? ce.u.rank;
      const side: Side = dir === "LR" ? (g >= ce.u.rank ? "right" : "left") : g >= ce.u.rank ? "bottom" : "top";
      addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side, peerPos: dir === "LR" ? ce.v.cy : ce.v.cx });
      addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side, peerPos: dir === "LR" ? ce.u.cy : ce.u.cx });
      continue;
    }

    if (ce.kind === "bus") {
      const side = ce.busSide ?? (dir === "LR" ? "top" : "right");
      if (ce.busDirectFrom) {
        const peerBefore = ce.v.rank < ce.u.rank;
        const peerPos = peerBefore ? -100000 + (ce.busTrack ?? 0) * 1000 : 100000 - (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side, peerPos });
      } else if (dir === "LR") {
        const fwd = ce.v.rank > ce.u.rank;
        const busBias = side === "top" ? -100000 - (ce.busTrack ?? 0) * 1000 : 100000 + (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: fwd ? "right" : "left", peerPos: ce.v.cy + busBias });
      } else {
        const fwd = ce.v.rank > ce.u.rank;
        const busBias = side === "left" ? -100000 - (ce.busTrack ?? 0) * 1000 : 100000 + (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: fwd ? "bottom" : "top", peerPos: ce.v.cx + busBias });
      }

      if (ce.busDirectTo) {
        const peerBefore = ce.u.rank < ce.v.rank;
        const peerPos = peerBefore ? -100000 + (ce.busTrack ?? 0) * 1000 : 100000 - (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side, peerPos });
      } else if (dir === "LR") {
        const fwd = ce.v.rank > ce.u.rank;
        const busBias = side === "top" ? -100000 - (ce.busTrack ?? 0) * 1000 : 100000 + (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: fwd ? "left" : "right", peerPos: ce.u.cy + busBias });
      } else {
        const fwd = ce.v.rank > ce.u.rank;
        const busBias = side === "left" ? -100000 - (ce.busTrack ?? 0) * 1000 : 100000 + (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: fwd ? "top" : "bottom", peerPos: ce.u.cx + busBias });
      }
      continue;
    }

    if (dir === "LR") {
      const fwd = ce.v.rank > ce.u.rank;
      if (ce.lEdgeMode === "exit-cross" && ce.lCrossSide) {
        const sign = fwd ? -1 : 1;
        addPortReq(ce.u.id, {
          kind: "edge",
          ce,
          role: "from",
          side: ce.lCrossSide,
          peerPos: sign * Math.abs(ce.v.cy - ce.u.cy),
        });
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: fwd ? "left" : "right", peerPos: ce.u.cy });
      } else if (ce.lEdgeMode === "enter-cross" && ce.lCrossSide) {
        const sign = fwd ? 1 : -1;
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: fwd ? "right" : "left", peerPos: ce.v.cy });
        addPortReq(ce.v.id, {
          kind: "edge",
          ce,
          role: "to",
          side: ce.lCrossSide,
          peerPos: sign * Math.abs(ce.v.cy - ce.u.cy),
        });
      } else {
        const exitSide: Side = fwd ? "right" : "left";
        const enterSide: Side = fwd ? "left" : "right";
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: exitSide, peerPos: ce.v.cy });
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: enterSide, peerPos: ce.u.cy });
      }
    } else {
      const fwd = ce.v.rank > ce.u.rank;
      if (ce.lEdgeMode === "exit-cross" && ce.lCrossSide) {
        const sign = fwd ? -1 : 1;
        addPortReq(ce.u.id, {
          kind: "edge",
          ce,
          role: "from",
          side: ce.lCrossSide,
          peerPos: sign * Math.abs(ce.v.cx - ce.u.cx),
        });
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: fwd ? "top" : "bottom", peerPos: ce.u.cx });
      } else if (ce.lEdgeMode === "enter-cross" && ce.lCrossSide) {
        const sign = fwd ? 1 : -1;
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: fwd ? "bottom" : "top", peerPos: ce.v.cx });
        addPortReq(ce.v.id, {
          kind: "edge",
          ce,
          role: "to",
          side: ce.lCrossSide,
          peerPos: sign * Math.abs(ce.v.cx - ce.u.cx),
        });
      } else {
        const exitSide: Side = fwd ? "bottom" : "top";
        const enterSide: Side = fwd ? "top" : "bottom";
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: exitSide, peerPos: ce.v.cx });
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: enterSide, peerPos: ce.u.cx });
      }
    }
  }

  const portKey = (req: PortReq): string =>
    req.kind === "start" ? `start:${req.node.id}` : `${req.ce.idx}:${req.role}`;

  const portCoord = new Map<string, { x: number; y: number }>();
  const portOrderByGroup = new Map<string, { req: PortReq; span: number; start: number; isVert: boolean }[]>();
  const reqGroupKey = new Map<string, { groupKey: string; index: number }>();

  for (const [key, reqs] of portGroups) {
    const splitAt = key.lastIndexOf(":");
    const nodeId = key.slice(0, splitAt);
    const side = key.slice(splitAt + 1) as Side;
    const node = nodeMap.get(nodeId);
    if (!node) continue;
    reqs.sort((a, b) => {
      if (a.peerPos !== b.peerPos) return a.peerPos - b.peerPos;
      const pa = a.kind === "edge" ? (a.ce.pairOrder ?? 0) : -1;
      const pb = b.kind === "edge" ? (b.ce.pairOrder ?? 0) : -1;
      if (pa !== pb) return pa - pb;
      const ia = a.kind === "edge" ? a.ce.idx : -1;
      const ib = b.kind === "edge" ? b.ce.idx : -1;
      return ia - ib;
    });
    const n = reqs.length;
    const isVertEdge = side === "left" || side === "right";
    let span = isVertEdge ? node.h : node.w;
    let start = isVertEdge ? node.y : node.x;
    if (side === "top" && dir === "LR" && selfLoopNodes.has(nodeId) && reqs.every((r) => r.kind === "edge" && r.ce.kind === "bus")) {
      const allLeft = reqs.every((r) => r.peerPos < 0);
      const allRight = reqs.every((r) => r.peerPos > 0);
      if (allLeft) {
        start = node.x + 4;
        span = Math.max(44, Math.min(Math.floor(node.w * 0.36), 24 + (n - 1) * 18));
      } else if (allRight) {
        const rightSpan = Math.max(44, Math.min(Math.floor(node.w * 0.36), 24 + (n - 1) * 18));
        start = node.x + node.w - rightSpan - 4;
        span = rightSpan;
      }
    }
    const usable = Math.max(0, span - 24);
    const desiredGap = n >= 2 ? Math.min(22, Math.max(12, Math.floor(usable / (n - 1)))) : 12;

    const groupList: { req: PortReq; span: number; start: number; isVert: boolean }[] = [];
    for (let k = 0; k < n; k++) {
      let off = round4((span * (k + 1)) / (n + 1));
      off = Math.max(12, Math.min(span - 12, off));
      if (k > 0) {
        const prev = portCoord.get(portKey(reqs[k - 1]));
        if (prev) {
          const prevVal = isVertEdge ? prev.y - node.y : prev.x - node.x;
          if (off - prevVal < desiredGap) off = Math.min(span - 12, prevVal + desiredGap);
        }
      }
      const pt = isVertEdge
        ? { x: side === "left" ? node.x : node.x + node.w, y: start + off }
        : { x: start + off, y: side === "top" ? node.y : node.y + node.h };
      const pk = portKey(reqs[k]);
      portCoord.set(pk, pt);
      groupList.push({ req: reqs[k], span, start, isVert: isVertEdge });
      reqGroupKey.set(pk, { groupKey: key, index: k });
    }
    // Pull ports symmetrically backward if trailing ports compressed at span - 12
    for (let k = n - 2; k >= 0; k--) {
      const cur = portCoord.get(portKey(reqs[k]))!;
      const nxt = portCoord.get(portKey(reqs[k + 1]))!;
      const curPos = isVertEdge ? cur.y : cur.x;
      const nxtPos = isVertEdge ? nxt.y : nxt.x;
      if (nxtPos - curPos < desiredGap) {
        const pulled = Math.max(start + 12, nxtPos - desiredGap);
        if (isVertEdge) cur.y = pulled;
        else cur.x = pulled;
      }
    }
    portOrderByGroup.set(key, groupList);
  }

  // Opposing-port alignment pass: snap near-horizontal/near-vertical adjacent edges to straight 0-bend lines
  const adjForAlign = classEdges
    .filter((ce) => ce.kind === "adjacent" && !ce.lEdgeMode)
    .sort((a, b) => {
      const pa = portCoord.get(`${a.idx}:from`)!;
      const pb = portCoord.get(`${a.idx}:to`)!;
      const qa = portCoord.get(`${b.idx}:from`)!;
      const qb = portCoord.get(`${b.idx}:to`)!;
      const da = dir === "LR" ? Math.abs(pa.y - pb.y) : Math.abs(pa.x - pb.x);
      const db = dir === "LR" ? Math.abs(qa.y - qb.y) : Math.abs(qa.x - qb.x);
      return da - db || a.idx - b.idx;
    });

  const allowedPortInterval = (pk: string): [number, number] => {
    const info = reqGroupKey.get(pk)!;
    const list = portOrderByGroup.get(info.groupKey)!;
    const entry = list[info.index];
    const minEdge = entry.start + 12;
    const maxEdge = entry.start + entry.span - 12;
    const gap = list.length >= 2 ? 14 : 12;
    let lo = minEdge;
    let hi = maxEdge;
    if (info.index > 0) {
      const prevPt = portCoord.get(portKey(list[info.index - 1].req))!;
      lo = Math.max(lo, (entry.isVert ? prevPt.y : prevPt.x) + gap);
    }
    if (info.index + 1 < list.length) {
      const nextPt = portCoord.get(portKey(list[info.index + 1].req))!;
      hi = Math.min(hi, (entry.isVert ? nextPt.y : nextPt.x) - gap);
    }
    return [lo, hi];
  };

  for (let alignPass = 0; alignPass < 2; alignPass++) {
    for (const ce of adjForAlign) {
      const fk = `${ce.idx}:from`;
      const tk = `${ce.idx}:to`;
      const pFrom = portCoord.get(fk)!;
      const pTo = portCoord.get(tk)!;
      const curValFrom = dir === "LR" ? pFrom.y : pFrom.x;
      const curValTo = dir === "LR" ? pTo.y : pTo.x;
      if (Math.abs(curValFrom - curValTo) > 40) continue;

      const [loF, hiF] = allowedPortInterval(fk);
      const [loT, hiT] = allowedPortInterval(tk);
      const lo = Math.max(loF, loT);
      const hi = Math.min(hiF, hiT);
      if (lo <= hi) {
        const snapped = round4(Math.max(lo, Math.min(hi, (curValFrom + curValTo) / 2)));
        if (dir === "LR") {
          pFrom.y = snapped;
          pTo.y = snapped;
        } else {
          pFrom.x = snapped;
          pTo.x = snapped;
        }
      }
    }
  }

  // Project ports on sloped polygons (diamond / hexagon) onto exact perimeter points
  for (const [, list] of portOrderByGroup) {
    for (const entry of list) {
      const req = entry.req;
      const node = req.kind === "start" ? req.node : req.role === "from" ? req.ce.u : req.ce.v;
      const shape = node.shape ?? "box";
      if (shape !== "diamond" && shape !== "hexagon") continue;
      const pt = portCoord.get(portKey(req));
      if (!pt) continue;
      if (shape === "diamond") {
        if (req.side === "left" || req.side === "right") {
          const ratio = Math.min(0.85, Math.abs(pt.y - node.cy) / Math.max(1, node.h / 2));
          const inset = round4((node.w / 2) * ratio);
          pt.x = req.side === "left" ? node.x + inset : node.x + node.w - inset;
        } else {
          const ratio = Math.min(0.85, Math.abs(pt.x - node.cx) / Math.max(1, node.w / 2));
          const inset = round4((node.h / 2) * ratio);
          pt.y = req.side === "top" ? node.y + inset : node.y + node.h - inset;
        }
      } else if (shape === "hexagon" && (req.side === "left" || req.side === "right")) {
        const cut = 14;
        const ratio = Math.min(1, Math.abs(pt.y - node.cy) / Math.max(1, node.h / 2));
        const inset = round4(cut * ratio);
        pt.x = req.side === "left" ? node.x + inset : node.x + node.w - inset;
      }
    }
  }

  // Precompute rank boundaries for gutter lane placement
  const rankRightEdge = new Map<number, number>();
  const rankLeftEdge = new Map<number, number>();
  const rankBottomEdge = new Map<number, number>();
  const rankTopEdge = new Map<number, number>();
  for (let r = 0; r <= maxRank; r++) {
    const list = byRank[r];
    if (!list.length) continue;
    rankLeftEdge.set(r, Math.min(...list.map((n) => n.x)));
    rankRightEdge.set(r, Math.max(...list.map((n) => n.x + n.w)));
    rankTopEdge.set(r, Math.min(...list.map((n) => n.y)));
    rankBottomEdge.set(r, Math.max(...list.map((n) => n.y + n.h)));
  }

  const gutterUsed = new Map<number, number>();
  const nextGutterLane = (g: number) => {
    const leftReserve = gutterLeftSlots.get(g)?.length ?? 0;
    const c = gutterUsed.get(g) ?? leftReserve;
    gutterUsed.set(g, c + 1);
    return c;
  };

  const laneX = (g: number, lane: number, totalOverride?: number) => {
    const total = Math.max(1, totalOverride ?? (gutterLanes.get(g) ?? 1));
    const gLeft =
      g < 0
        ? (rankLeftEdge.get(0) ?? boxMinX) - gutterSize(g) + 14
        : (rankRightEdge.get(g) ?? boxMaxX) + 18;
    const gRight =
      g >= maxRank
        ? (rankRightEdge.get(maxRank) ?? boxMaxX) + gutterSize(g) - 14
        : (rankLeftEdge.get(g + 1) ?? boxMinX) - 18;
    return round4(gLeft + (Math.max(16, gRight - gLeft) * (lane + 1)) / (total + 1));
  };

  const laneY = (g: number, lane: number, totalOverride?: number) => {
    const total = Math.max(1, totalOverride ?? (gutterLanes.get(g) ?? 1));
    const gTop =
      g < 0
        ? (rankTopEdge.get(0) ?? boxMinY) - gutterSize(g) + 14
        : (rankBottomEdge.get(g) ?? boxMaxY) + 18;
    const gBot =
      g >= maxRank
        ? (rankBottomEdge.get(maxRank) ?? boxMaxY) + gutterSize(g) - 14
        : (rankTopEdge.get(g + 1) ?? boxMinY) - 18;
    return round4(gTop + (Math.max(16, gBot - gTop) * (lane + 1)) / (total + 1));
  };

  // Assign non-overlapping concentric gutter lanes for bus edges:
  // outer arches (larger busTrack) sit closer to their endpoint rank (0.. on left, total-1.. on right).
  const busGutterLane = new Map<string, number>();
  for (const [g, list] of gutterLeftSlots) {
    list.sort((a, b) => (b.busTrack ?? 0) - (a.busTrack ?? 0) || a.idx - b.idx);
    list.forEach((ce, idx) => {
      const role = ce.v.rank > ce.u.rank ? "out" : "in";
      busGutterLane.set(`${ce.idx}:${role}`, idx);
    });
    void g;
  }
  for (const [g, list] of gutterRightSlots) {
    const total = Math.max(1, gutterLanes.get(g) ?? 1);
    list.sort((a, b) => (b.busTrack ?? 0) - (a.busTrack ?? 0) || a.idx - b.idx);
    list.forEach((ce, idx) => {
      const role = ce.v.rank > ce.u.rank ? "in" : "out";
      busGutterLane.set(`${ce.idx}:${role}`, total - 1 - idx);
    });
  }

  // Order non-bus gutter edges consistently to minimize gutter crossings
  const nonBusSorted = [...classEdges].filter((ce) => ce.kind !== "bus");
  nonBusSorted.sort((a, b) => {
    const ya = a.u.cy + a.v.cy;
    const yb = b.u.cy + b.v.cy;
    return ya - yb || a.idx - b.idx;
  });

  const routes: EdgeRoute[] = [];
  const allPlacedSegs: Seg[] = [];

  for (const ce of [...nonBusSorted, ...busEdges]) {
    let pts: { x: number; y: number }[];

    if (ce.kind === "self") {
      const topReqs = portGroups.get(`${ce.u.id}:top`) ?? [];
      const busTopReqs = topReqs.filter((rq) => rq.kind === "edge" && rq.ce.kind === "bus");
      let x1 = ce.u.cx - 28;
      let x2 = ce.u.cx + 28;
      if (dir === "LR" && busTopReqs.length) {
        if (busTopReqs.every((rq) => rq.peerPos < 0)) {
          x1 = ce.u.x + ce.u.w - 64;
          x2 = ce.u.x + ce.u.w - 16;
        } else if (busTopReqs.every((rq) => rq.peerPos > 0)) {
          x1 = ce.u.x + 16;
          x2 = ce.u.x + 64;
        }
      }
      const yTop = ce.u.y - 36;
      pts = [
        { x: x1, y: ce.u.y },
        { x: x1, y: yTop },
        { x: x2, y: yTop },
        { x: x2, y: ce.u.y },
      ];
    } else if (ce.kind === "sameRankAdjacent") {
      const pFrom = portCoord.get(`${ce.idx}:from`)!;
      const pTo = portCoord.get(`${ce.idx}:to`)!;
      pts = [pFrom, pTo];
    } else if (ce.kind === "sameRankNonAdjacent") {
      const pFrom = portCoord.get(`${ce.idx}:from`)!;
      const pTo = portCoord.get(`${ce.idx}:to`)!;
      const g = ce.gutterIdx ?? ce.u.rank;
      const lane = nextGutterLane(g);
      if (dir === "LR") {
        const gx = laneX(g, lane);
        pts = [pFrom, { x: gx, y: pFrom.y }, { x: gx, y: pTo.y }, pTo];
      } else {
        const gy = laneY(g, lane);
        pts = [pFrom, { x: pFrom.x, y: gy }, { x: pTo.x, y: gy }, pTo];
      }
    } else if (ce.kind === "adjacent") {
      const pFrom = portCoord.get(`${ce.idx}:from`)!;
      const pTo = portCoord.get(`${ce.idx}:to`)!;
      const g = ce.gutterIdx ?? Math.min(ce.u.rank, ce.v.rank);
      if (ce.lEdgeMode) {
        const corner =
          dir === "LR"
            ? ce.lEdgeMode === "exit-cross"
              ? { x: pFrom.x, y: pTo.y }
              : { x: pTo.x, y: pFrom.y }
            : ce.lEdgeMode === "exit-cross"
              ? { x: pTo.x, y: pFrom.y }
              : { x: pFrom.x, y: pTo.y };
        const candPts = [pFrom, corner, pTo];
        const hitsForeign = segmentsOf(candPts).some((s) =>
          allNodes.some((n) => n.id !== ce.u.id && n.id !== ce.v.id && segIntersectsRect(s, n, 2)),
        );
        if (!hitsForeign) {
          pts = candPts;
        } else if (dir === "LR") {
          const gx = laneX(g, nextGutterLane(g));
          pts = [pFrom, { x: gx, y: pFrom.y }, { x: gx, y: pTo.y }, pTo];
        } else {
          const gy = laneY(g, nextGutterLane(g));
          pts = [pFrom, { x: pFrom.x, y: gy }, { x: pTo.x, y: gy }, pTo];
        }
      } else if (dir === "LR") {
        if (Math.abs(pFrom.y - pTo.y) <= 2) {
          const midY = round4((pFrom.y + pTo.y) / 2);
          pts = [
            { x: pFrom.x, y: midY },
            { x: pTo.x, y: midY },
          ];
        } else {
          const gx = laneX(g, nextGutterLane(g));
          pts = [pFrom, { x: gx, y: pFrom.y }, { x: gx, y: pTo.y }, pTo];
        }
      } else {
        if (Math.abs(pFrom.x - pTo.x) <= 2) {
          const midX = round4((pFrom.x + pTo.x) / 2);
          pts = [
            { x: midX, y: pFrom.y },
            { x: midX, y: pTo.y },
          ];
        } else {
          const gy = laneY(g, nextGutterLane(g));
          pts = [pFrom, { x: pFrom.x, y: gy }, { x: pTo.x, y: gy }, pTo];
        }
      }
    } else {
      // Bus edge (|v.rank - u.rank| >= 2): local-span concentric outer highway arches
      const pFrom = portCoord.get(`${ce.idx}:from`)!;
      const pTo = portCoord.get(`${ce.idx}:to`)!;
      const gOut = ce.v.rank > ce.u.rank ? ce.u.rank : ce.u.rank - 1;
      const gIn = ce.v.rank > ce.u.rank ? ce.v.rank - 1 : ce.v.rank;
      const lOut = busGutterLane.get(`${ce.idx}:out`) ?? nextGutterLane(gOut);
      const lIn = busGutterLane.get(`${ce.idx}:in`) ?? nextGutterLane(gIn);

      const spanNodes = allNodes.filter((n) => n.rank >= ce.minR && n.rank <= ce.maxR);
      const spanZones = zoneFrames.filter((z) =>
        spanNodes.some((n) => rectsOverlap(z.rect, n, 2)),
      );

      if (dir === "LR") {
        const gxOut = laneX(gOut, lOut);
        const gxIn = laneX(gIn, lIn);
        const side = ce.busSide ?? "top";
        const overlappingInner = assignedBySide[side].filter(
          (o) => o !== ce && (o.busTrack ?? 0) < (ce.busTrack ?? 0) && o.busAxisCoord !== undefined && spansOverlap(ce, o),
        );
        let yBus: number;
        if (side === "top") {
          const localMinY = Math.min(
            ...spanNodes.map((n) => n.y - (selfLoopNodes.has(n.id) ? 64 : 0)),
            ...spanZones.map((z) => z.rect.y),
          );
          yBus = round4(
            Math.min(
              localMinY - busBasePad,
              ...overlappingInner.map((o) => o.busAxisCoord! - busSpacing),
            ),
          );
        } else {
          const localMaxY = Math.max(
            ...spanNodes.map((n) => n.y + n.h),
            ...spanZones.map((z) => z.rect.y + z.rect.h),
          );
          yBus = round4(
            Math.max(
              localMaxY + busBasePad,
              ...overlappingInner.map((o) => o.busAxisCoord! + busSpacing),
            ),
          );
        }
        ce.busAxisCoord = yBus;
        pts = [
          pFrom,
          ...(ce.busDirectFrom
            ? [{ x: pFrom.x, y: yBus }]
            : [
                { x: gxOut, y: pFrom.y },
                { x: gxOut, y: yBus },
              ]),
          ...(ce.busDirectTo
            ? [{ x: pTo.x, y: yBus }]
            : [
                { x: gxIn, y: yBus },
                { x: gxIn, y: pTo.y },
              ]),
          pTo,
        ];
      } else {
        const gyOut = laneY(gOut, lOut);
        const gyIn = laneY(gIn, lIn);
        const side = ce.busSide ?? "right";
        const overlappingInner = assignedBySide[side].filter(
          (o) => o !== ce && (o.busTrack ?? 0) < (ce.busTrack ?? 0) && o.busAxisCoord !== undefined && spansOverlap(ce, o),
        );
        let xBus: number;
        if (side === "left") {
          const localMinX = Math.min(
            ...spanNodes.map((n) => n.x),
            ...spanZones.map((z) => z.rect.x),
          );
          xBus = round4(
            Math.min(
              localMinX - busBasePad,
              ...overlappingInner.map((o) => o.busAxisCoord! - busSpacing),
            ),
          );
        } else {
          const localMaxX = Math.max(
            ...spanNodes.map((n) => n.x + n.w),
            ...spanZones.map((z) => z.rect.x + z.rect.w),
          );
          xBus = round4(
            Math.max(
              localMaxX + busBasePad,
              ...overlappingInner.map((o) => o.busAxisCoord! + busSpacing),
            ),
          );
        }
        ce.busAxisCoord = xBus;
        pts = [
          pFrom,
          ...(ce.busDirectFrom
            ? [{ x: xBus, y: pFrom.y }]
            : [
                { x: pFrom.x, y: gyOut },
                { x: xBus, y: gyOut },
              ]),
          ...(ce.busDirectTo
            ? [{ x: xBus, y: pTo.y }]
            : [
                { x: xBus, y: gyIn },
                { x: pTo.x, y: gyIn },
              ]),
          pTo,
        ];
      }
    }

    const segs = segmentsOf(pts);
    allPlacedSegs.push(...segs);
    routes.push({
      ce,
      edge: ce.edge,
      shortLabel: ce.shortLabel,
      labelText: ce.labelText,
      pillLines: ce.pillLines,
      badgeList: ce.badgeList,
      pts,
      pathD: "",
      segments: segs,
    });
  }

  // Restore original edge declaration order for deterministic halo/drawing order
  routes.sort((a, b) => a.ce.idx - b.ce.idx);

  // Flag long highway connectors and reserve directional chevron room inside their edge pills
  for (const r of routes) {
    const pathLen = r.segments.reduce((s, seg) => s + Math.hypot(seg.x2 - seg.x1, seg.y2 - seg.y1), 0);
    r.ce.isLongEdge = r.ce.kind === "bus" && pathLen >= 480;
    if (r.ce.isLongEdge && r.shortLabel && !r.badgeList.length) {
      r.ce.pillW = ceil4(r.ce.pillW + 12);
    }
  }

  return finalizeAndEmitSectionSvg({
    section,
    sectionIndex,
    slugPrefix,
    options,
    dir,
    busAxis: dir === "LR" ? "y" : "x",
    density,
    edgeStyle,
    allNodes,
    zoneFrames,
    maxZoneDepth,
    routes,
    portCoord,
    marginX,
    marginTop,
  });
}

function buildBandedSectionSvg(
  section: EditorialSection,
  sectionIndex: number,
  slugPrefix: string,
  options?: {
    theme?: "auto" | "light" | "dark";
    profile?: ThemeProfile;
    density?: LayoutDensity;
    layout?: LayoutMode;
    edgeStyle?: EdgeStyle;
  },
): { svg: string; width: number; height: number } {
  const layout: "bands" | "columns" = options?.layout === "columns" ? "columns" : "bands";
  const isBands = layout === "bands";
  const density: LayoutDensity = options?.density ?? "balanced";
  const edgeStyle: EdgeStyle = options?.edgeStyle ?? "rounded";
  const mergedEdges = mergeParallelEdges(section.edges);
  const marginX = density === "compact" ? 20 : density === "spacious" ? 40 : 32;
  const marginTop = density === "compact" ? 18 : density === "spacious" ? 36 : 28;

  if (!section.nodes.length) {
    return {
      svg: `<svg id="${slugPrefix}-${sectionIndex}-svg" viewBox="0 0 600 160" width="600" height="160" xmlns="http://www.w3.org/2000/svg"><rect width="100%" height="100%" rx="10" fill="var(--sc-paper)"/></svg>`,
      width: 600,
      height: 160,
    };
  }

  const { zonePartsOf, zoneOrder } = computeZoneOrder(section.nodes);
  const ranks = assignRanks(section.nodes, mergedEdges, "LR");
  const maxRank = Math.max(0, ...[...ranks.values()]);

  // Initial LayoutNodes for ordering within ranks
  const nodeMap = new Map<string, LayoutNode>();
  for (const n of section.nodes) {
    const parts = zonePartsOf(n.zone);
    const isHealthyPhase =
      Boolean(n.phaseColor) &&
      (n.tone === undefined || n.tone === "default" || n.tone === "muted");
    const sized = nodeSize(n, isBands ? "LR" : "TD", 2, 2, isHealthyPhase, density);
    nodeMap.set(n.id, {
      ...n,
      zone: parts.length ? parts.join(" / ") : undefined,
      titleLines: sized.titleLines,
      subLines: sized.subLines,
      rank: ranks.get(n.id) ?? 0,
      order: 0,
      x: 0,
      y: 0,
      w: sized.w,
      h: sized.h,
      cx: 0,
      cy: 0,
    });
  }

  const byRank: LayoutNode[][] = Array.from({ length: maxRank + 1 }, () => []);
  for (const n of nodeMap.values()) byRank[n.rank].push(n);
  orderRanks(byRank, mergedEdges, zoneOrder);

  // Partition non-empty rank groups into balanced contiguous stage buckets
  const rankGroups = byRank.filter((g) => g.length > 0);
  const totalN = nodeMap.size;
  const targetStages =
    rankGroups.length <= 1
      ? 1
      : !isBands && rankGroups.length <= 4 && totalN <= 8
        ? rankGroups.length
        : Math.min(5, rankGroups.length, Math.max(2, Math.ceil(totalN / (isBands ? 4.5 : 5))));

  const stages: LayoutNode[][] = [];
  if (rankGroups.length <= targetStages) {
    for (const g of rankGroups) stages.push([...g]);
  } else {
    let cur: LayoutNode[] = [];
    let remainingNodes = totalN;
    for (let ri = 0; ri < rankGroups.length; ri++) {
      const g = rankGroups[ri];
      const remainingRanks = rankGroups.length - ri;
      const remainingStagesNeeded = targetStages - stages.length;
      const ideal = remainingNodes / Math.max(1, remainingStagesNeeded);
      if (
        cur.length > 0 &&
        remainingRanks >= remainingStagesNeeded &&
        (cur.length >= ideal || (cur.length + g.length > Math.max(6, Math.ceil(ideal * 1.35)) && remainingStagesNeeded > 1))
      ) {
        stages.push(cur);
        cur = [];
      }
      cur.push(...g);
      remainingNodes -= g.length;
    }
    if (cur.length) stages.push(cur);
  }

  const stageOf = new Map<string, number>();
  stages.forEach((st, si) => {
    for (const n of st) stageOf.set(n.id, si);
  });

  // Derive stage header titles from dominant leaf zone or phaseLabel
  const usedBaseTitles = new Map<string, number>();
  const stageTitles = stages.map((st, si) => {
    const counts = new Map<string, number>();
    for (const n of st) {
      const zParts = zonePartsOf(n.zone);
      const rawTag = zParts.length ? zParts[zParts.length - 1] : (n.phaseLabel || n.sublabel);
      if (rawTag) counts.set(rawTag, (counts.get(rawTag) ?? 0) + 1);
    }
    let best = "";
    let bestC = 0;
    for (const [k, c] of counts) {
      if (c > bestC) {
        best = k;
        bestC = c;
      }
    }
    if (!best) return `STAGE ${si + 1}`;
    const seen = (usedBaseTitles.get(best) ?? 0) + 1;
    usedBaseTitles.set(best, seen);
    const suffix = seen > 1 ? ` (${seen})` : "";
    return `STAGE ${si + 1} · ${best}${suffix}`;
  });

  // Build dynamic 2D internal rank grid for every stage (mixes LR & TD based on content)
  type StageGrid = {
    internalDir: "LR" | "TD";
    slices: LayoutNode[][]; // slices along internal flow: rows if TD, cols if LR
  };
  const stageGrids: StageGrid[] = stages.map((st) => {
    const rankBuckets = new Map<number, LayoutNode[]>();
    for (const n of st) {
      const arr = rankBuckets.get(n.rank) ?? [];
      arr.push(n);
      rankBuckets.set(n.rank, arr);
    }
    const subRanks = [...rankBuckets.entries()].sort((a, b) => a[0] - b[0]).map(([, list]) => list);
    const numSubRanks = subRanks.length;
    const maxSubRankSize = Math.max(...subRanks.map((r) => r.length));

    if (isBands) {
      if (numSubRanks === 1) {
        const oneRow = subRanks[0];
        const estSumW = oneRow.reduce((s, n) => s + n.w, 0) + Math.max(0, oneRow.length - 1) * 44;
        const maxRowW = density === "compact" ? 1140 : 1340;
        const byW = Math.max(1, Math.ceil(estSumW / maxRowW));
        const byC = oneRow.length <= 5 && estSumW <= maxRowW ? 1 : Math.ceil(oneRow.length / 4);
        const numRows = Math.max(byW, byC);
        const perRow = Math.ceil(oneRow.length / numRows);
        const rows: LayoutNode[][] = [];
        for (let i = 0; i < oneRow.length; i += perRow) rows.push(oneRow.slice(i, i + perRow));
        return { internalDir: "TD", slices: rows };
      }
      if (numSubRanks === 2 && maxSubRankSize >= 3) {
        // Wide fan-in or fan-out inside band: top sub-rank row -> bottom sub-rank row (TD)
        const rows: LayoutNode[][] = [];
        const maxRowW = density === "compact" ? 1140 : 1340;
        for (const sr of subRanks) {
          const estW = sr.reduce((s, n) => s + n.w, 0) + Math.max(0, sr.length - 1) * 44;
          const byW = Math.max(1, Math.ceil(estW / maxRowW));
          const perRow = Math.ceil(sr.length / byW);
          for (let i = 0; i < sr.length; i += perRow) rows.push(sr.slice(i, i + perRow));
        }
        return { internalDir: "TD", slices: rows };
      }
      // Sequential chain or 3-rank fan-out/fan-in inside band: sub-ranks Left -> Right, parallel stacked vertically
      const cols: LayoutNode[][] = [];
      for (const sr of subRanks) {
        const maxPerCol = sr.length <= 4 ? sr.length : Math.ceil(sr.length / 2);
        for (let i = 0; i < sr.length; i += maxPerCol) cols.push(sr.slice(i, i + maxPerCol));
      }
      return { internalDir: "LR", slices: cols };
    }

    // Columns mode
    if (numSubRanks === 1) {
      const oneCol = subRanks[0];
      const maxPerCol = oneCol.length <= 5 ? oneCol.length : Math.ceil(oneCol.length / 2);
      const cols: LayoutNode[][] = [];
      for (let i = 0; i < oneCol.length; i += maxPerCol) cols.push(oneCol.slice(i, i + maxPerCol));
      return { internalDir: "LR", slices: cols };
    }
    // Multi-rank column: flow Top -> Bottom across internal sub-ranks, placing <=2 siblings side-by-side
    const rows: LayoutNode[][] = [];
    for (const sr of subRanks) {
      const perRow = sr.length <= 2 ? 2 : sr.length <= 4 ? 2 : 1;
      for (let i = 0; i < sr.length; i += perRow) rows.push(sr.slice(i, i + perRow));
    }
    return { internalDir: "TD", slices: rows };
  });

  const subSliceOf = new Map<string, number>();
  const posInSliceOf = new Map<string, number>();
  stageGrids.forEach((grid) => {
    grid.slices.forEach((slice, slIdx) => {
      slice.forEach((n, pIdx) => {
        subSliceOf.set(n.id, slIdx);
        posInSliceOf.set(n.id, pIdx);
      });
    });
  });

  // Count ports per node side using actual 2D internal + inter-stage roles
  const sideCounts = new Map<string, { left: number; right: number; top: number; bottom: number }>();
  const bump = (id: string, s: Side) => {
    const rec = sideCounts.get(id) ?? { left: 0, right: 0, top: 0, bottom: 0 };
    rec[s]++;
    sideCounts.set(id, rec);
  };
  for (const n of nodeMap.values()) {
    if (n.start) bump(n.id, "left");
  }
  for (const e of mergedEdges) {
    if (e.from === e.to) continue;
    const su = stageOf.get(e.from);
    const sv = stageOf.get(e.to);
    if (su === undefined || sv === undefined) continue;
    if (su === sv) {
      const dir = stageGrids[su].internalDir;
      const slU = subSliceOf.get(e.from)!;
      const slV = subSliceOf.get(e.to)!;
      if (dir === "LR") {
        if (slU === slV) {
          const pU = posInSliceOf.get(e.from)!;
          const pV = posInSliceOf.get(e.to)!;
          if (Math.abs(pU - pV) === 1) {
            bump(e.from, pU < pV ? "bottom" : "top");
            bump(e.to, pU < pV ? "top" : "bottom");
          } else {
            bump(e.from, "right");
            bump(e.to, "right");
          }
        } else {
          bump(e.from, slU < slV ? "right" : "left");
          bump(e.to, slU < slV ? "left" : "right");
        }
      } else {
        if (slU === slV) {
          const pU = posInSliceOf.get(e.from)!;
          const pV = posInSliceOf.get(e.to)!;
          if (Math.abs(pU - pV) === 1) {
            bump(e.from, pU < pV ? "right" : "left");
            bump(e.to, pU < pV ? "left" : "right");
          } else {
            bump(e.from, "bottom");
            bump(e.to, "bottom");
          }
        } else {
          bump(e.from, slU < slV ? "bottom" : "top");
          bump(e.to, slU < slV ? "top" : "bottom");
        }
      }
    } else if (isBands) {
      const fwd = sv > su;
      bump(e.from, fwd ? "bottom" : "top");
      bump(e.to, fwd ? "top" : "bottom");
    } else if (Math.abs(sv - su) === 1) {
      const fwd = sv > su;
      bump(e.from, fwd ? "right" : "left");
      bump(e.to, fwd ? "left" : "right");
    } else {
      const fwd = sv > su;
      bump(e.from, fwd ? "top" : "bottom");
      bump(e.to, fwd ? "top" : "bottom");
    }
  }
  for (const n of nodeMap.values()) {
    const rec = sideCounts.get(n.id) ?? { left: 0, right: 0, top: 0, bottom: 0 };
    const isHealthyPhase =
      Boolean(n.phaseColor) &&
      (n.tone === undefined || n.tone === "default" || n.tone === "muted");
    const sized = nodeSize(
      n,
      isBands ? "LR" : "TD",
      Math.max(rec.left, rec.right),
      Math.max(rec.top, rec.bottom),
      isHealthyPhase,
      density,
    );
    n.titleLines = sized.titleLines;
    n.subLines = sized.subLines;
    n.w = sized.w;
    n.h = sized.h;
  }

  // Classify edges cleanly BEFORE layout so internal & inter-stage gutters expand proportionally
  const classEdges: ClassEdge[] = [];
  const intraSkipCounts = new Array(stages.length).fill(0);
  const intraGutterEdgeCounts = stageGrids.map((g) => new Array(Math.max(0, g.slices.length - 1)).fill(0));
  const corridorEdgeCounts = new Array(Math.max(0, stages.length - 1)).fill(0);

  for (let idx = 0; idx < mergedEdges.length; idx++) {
    const edge = mergedEdges[idx];
    const u = nodeMap.get(edge.from);
    const v = nodeMap.get(edge.to);
    if (!u || !v) continue;
    const su = stageOf.get(u.id)!;
    const sv = stageOf.get(v.id)!;
    const parts = formatEdgeParts(edge.label, edge.badges, density === "compact" ? 18 : undefined);
    let kind: EdgeKind;
    if (u.id === v.id) {
      kind = "self";
    } else if (su === sv) {
      const slU = subSliceOf.get(u.id)!;
      const slV = subSliceOf.get(v.id)!;
      const pU = posInSliceOf.get(u.id)!;
      const pV = posInSliceOf.get(v.id)!;
      if (slU === slV && Math.abs(pU - pV) === 1) {
        kind = "sameRankAdjacent";
      } else if (Math.abs(slU - slV) === 1) {
        // Adjacent internal sub-ranks across a stage's internal vertical/horizontal gutter
        kind = "sameRankAdjacent";
        intraGutterEdgeCounts[su][Math.min(slU, slV)]++;
      } else {
        kind = "sameRankNonAdjacent";
        intraSkipCounts[su]++;
      }
    } else if (Math.abs(su - sv) === 1) {
      kind = "adjacent";
      corridorEdgeCounts[Math.min(su, sv)]++;
    } else {
      kind = "bus";
    }
    classEdges.push({
      idx,
      edge,
      u,
      v,
      kind,
      ...parts,
      minR: Math.min(su, sv),
      maxR: Math.max(su, sv),
    });
  }

  const busEdges = classEdges.filter((ce) => ce.kind === "bus");
  busEdges.forEach((ce, bi) => {
    ce.busColorIdx = bi % 6;
  });

  // Assign clean left/right sides for intra-stage skips in columns so 2D rows don't wrap across siblings
  const sameRankSkipSide = new Map<number, "left" | "right" | "bottom">();
  const intraSkipLeftCounts = new Array(stages.length).fill(0);
  const intraSkipRightCounts = new Array(stages.length).fill(0);
  for (const ce of classEdges) {
    if (ce.kind !== "sameRankNonAdjacent") continue;
    const su = stageOf.get(ce.u.id)!;
    if (isBands) {
      sameRankSkipSide.set(ce.idx, "bottom");
    } else if (
      stageGrids[su].internalDir === "TD" &&
      posInSliceOf.get(ce.u.id) === 0 &&
      posInSliceOf.get(ce.v.id) === 0 &&
      stageGrids[su].slices.some((sl) => sl.length > 1)
    ) {
      sameRankSkipSide.set(ce.idx, "left");
      intraSkipLeftCounts[su]++;
    } else {
      sameRankSkipSide.set(ce.idx, "right");
      intraSkipRightCounts[su]++;
    }
  }

  // Count unified physical bus stub strips per inter-stage corridor (bands) & columns
  const startBusStubs = new Array(Math.max(0, stages.length - 1)).fill(0);
  const endBusStubs = new Array(Math.max(0, stages.length - 1)).fill(0);
  if (isBands) {
    for (const be of busEdges) {
      const su = stageOf.get(be.u.id)!;
      const sv = stageOf.get(be.v.id)!;
      if (sv > su) {
        if (su < stages.length - 1) startBusStubs[su]++;
        if (sv - 1 >= 0 && sv - 1 < stages.length - 1) endBusStubs[sv - 1]++;
      } else {
        if (su - 1 >= 0 && su - 1 < stages.length - 1) endBusStubs[su - 1]++;
        if (sv < stages.length - 1) startBusStubs[sv]++;
      }
    }
  } else {
    // Reserve modest safety margin in column corridors for potential blocked vertical bus detours
    for (const be of busEdges) {
      const su = stageOf.get(be.u.id)!;
      const sv = stageOf.get(be.v.id)!;
      if (su < stages.length - 1) startBusStubs[su] += stages[su].length > 2 ? 1 : 0;
      if (sv > 0 && sv - 1 < stages.length - 1) endBusStubs[sv - 1] += stages[sv].length > 2 ? 1 : 0;
    }
  }

  const sibGapH = isBands
    ? density === "compact"
      ? 34
      : density === "spacious"
        ? 56
        : 44
    : density === "compact"
      ? 48
      : density === "spacious"
        ? 68
        : 56;
  const sibGapV = density === "compact" ? 48 : density === "spacious" ? 68 : 58;
  const innerPadX = density === "compact" ? 22 : density === "spacious" ? 32 : 26;
  const innerPadTop = 38;
  const innerPadBottom = density === "compact" ? 20 : density === "spacious" ? 28 : 24;
  const intraTrackStep = 24;
  const startPadInside = 34;

  const trackStep = density === "compact" ? 26 : 30;
  const baseCorridor = density === "compact" ? 48 : density === "spacious" ? 72 : 58;
  const corridorSizes = corridorEdgeCounts.map((cnt, ci) => {
    const stubSpace = (startBusStubs[ci] + endBusStubs[ci]) * 16;
    return Math.max(baseCorridor, cnt * trackStep + 28 + stubSpace);
  });

  // Measure each 2D stage grid symmetrically around centerline
  const stageDims = stageGrids.map((grid, si) => {
    const { internalDir, slices } = grid;
    const gutterBase = density === "compact" ? 46 : density === "spacious" ? 66 : 56;
    const gutters = intraGutterEdgeCounts[si].map((c) => Math.max(gutterBase, c * 22 + 24));
    const hasStart = stages[si].some((n) => n.start);
    const leftSkipPad = !isBands && intraSkipLeftCounts[si] > 0 ? intraSkipLeftCounts[si] * intraTrackStep + 14 : 0;
    const rightSkipPad = !isBands && intraSkipRightCounts[si] > 0 ? intraSkipRightCounts[si] * intraTrackStep + 14 : 0;
    const skipPad = isBands
      ? (intraSkipCounts[si] > 0 ? intraSkipCounts[si] * intraTrackStep + 14 : 0)
      : leftSkipPad + rightSkipPad;

    if (internalDir === "TD") {
      // slices = rows horizontally, stacked vertically
      const rowWidths = slices.map((r) => r.reduce((s, n) => s + n.w, 0) + Math.max(0, r.length - 1) * sibGapH);
      const rowHeights = slices.map((r) => Math.max(...r.map((n) => n.h)));
      const contentW = Math.max(...rowWidths, 200) + (hasStart ? startPadInside * 2 : 0) + (isBands ? 0 : skipPad);
      const contentH =
        rowHeights.reduce((s, h) => s + h, 0) +
        gutters.reduce((s, g) => s + g, 0) +
        (isBands ? skipPad : 0);
      const titleW = ceil4(textWidth(stageTitles[si].toUpperCase(), 9, true, 0.12) + 64);
      return {
        internalDir,
        sliceSizes: rowWidths,
        sliceCrossSizes: rowHeights,
        gutters,
        contentW: Math.max(contentW, titleW - innerPadX * 2),
        contentH,
        skipPad,
        leftSkipPad,
        rightSkipPad,
        hasStart,
      };
    }

    // internalDir === "LR": slices = vertical columns laid Left -> Right
    const colWidths = slices.map((c) => Math.max(...c.map((n) => n.w)));
    const colHeights = slices.map((c) => c.reduce((s, n) => s + n.h, 0) + Math.max(0, c.length - 1) * sibGapV);
    const rawW = colWidths.reduce((s, w) => s + w, 0) + gutters.reduce((s, g) => s + g, 0);
    const contentW = rawW + (hasStart ? startPadInside * 2 : 0) + (isBands ? 0 : skipPad);
    const contentH = Math.max(...colHeights, 120) + (isBands ? skipPad : 0);
    const titleW = ceil4(textWidth(stageTitles[si].toUpperCase(), 9, true, 0.12) + 64);
    return {
      internalDir,
      sliceSizes: colHeights,
      sliceCrossSizes: colWidths,
      gutters,
      contentW: Math.max(contentW, titleW - innerPadX * 2),
      contentH,
      skipPad,
      leftSkipPad,
      rightSkipPad,
      hasStart,
    };
  });

  const stageRects: Rect[] = [];
  if (isBands) {
    const uniformW = Math.max(480, ...stageDims.map((d) => d.contentW + innerPadX * 2));
    let curY = 0;
    for (let si = 0; si < stages.length; si++) {
      const d = stageDims[si];
      const h = innerPadTop + d.contentH + innerPadBottom;
      const rect: Rect = { x: 0, y: curY, w: uniformW, h };
      stageRects.push(rect);
      const grid = stageGrids[si];

      if (d.internalDir === "TD") {
        let ry = rect.y + innerPadTop;
        grid.slices.forEach((row, rIdx) => {
          const rw = d.sliceSizes[rIdx];
          const rh = d.sliceCrossSizes[rIdx];
          // Symmetrical centering on rect.x + rect.w / 2 keeps cross-band nodes aligned
          let rx = rect.x + round4((rect.w - rw) / 2);
          for (const n of row) {
            n.x = rx;
            n.y = ry + round4((rh - n.h) / 2);
            n.cx = n.x + round4(n.w / 2);
            n.cy = n.y + round4(n.h / 2);
            rx += n.w + sibGapH;
          }
          ry += rh + (rIdx < grid.slices.length - 1 ? d.gutters[rIdx] : 0);
        });
      } else {
        const rawW = d.sliceCrossSizes.reduce((s, w) => s + w, 0) + d.gutters.reduce((s, g) => s + g, 0);
        const rawH = d.contentH - d.skipPad;
        let cx = rect.x + round4((rect.w - rawW) / 2);
        const baseY = rect.y + innerPadTop + round4((d.contentH - d.skipPad - rawH) / 2);
        grid.slices.forEach((col, cIdx) => {
          const cw = d.sliceCrossSizes[cIdx];
          const ch = d.sliceSizes[cIdx];
          let cy = baseY + round4((rawH - ch) / 2);
          for (const n of col) {
            n.x = cx + round4((cw - n.w) / 2);
            n.y = cy;
            n.cx = n.x + round4(n.w / 2);
            n.cy = n.y + round4(n.h / 2);
            cy += n.h + sibGapV;
          }
          cx += cw + (cIdx < grid.slices.length - 1 ? d.gutters[cIdx] : 0);
        });
      }
      curY += h + (si < stages.length - 1 ? corridorSizes[si] : 0);
    }
  } else {
    const uniformH = Math.max(240, ...stageDims.map((d) => innerPadTop + d.contentH + innerPadBottom));
    let curX = 0;
    for (let si = 0; si < stages.length; si++) {
      const d = stageDims[si];
      const w = d.contentW + innerPadX * 2;
      const rect: Rect = { x: curX, y: 0, w, h: uniformH };
      stageRects.push(rect);
      const grid = stageGrids[si];
      const innerAvailH = uniformH - innerPadTop - innerPadBottom;

      if (d.internalDir === "TD") {
        let ry = rect.y + innerPadTop + Math.max(0, round4((innerAvailH - d.contentH) / 2));
        grid.slices.forEach((row, rIdx) => {
          const rw = d.sliceSizes[rIdx];
          const rh = d.sliceCrossSizes[rIdx];
          let rx = rect.x + d.leftSkipPad + round4((rect.w - d.leftSkipPad - d.rightSkipPad - rw) / 2);
          for (const n of row) {
            n.x = rx;
            n.y = ry + round4((rh - n.h) / 2);
            n.cx = n.x + round4(n.w / 2);
            n.cy = n.y + round4(n.h / 2);
            rx += n.w + sibGapH;
          }
          ry += rh + (rIdx < grid.slices.length - 1 ? d.gutters[rIdx] : 0);
        });
      } else {
        const rawW = d.sliceCrossSizes.reduce((s, cw) => s + cw, 0) + d.gutters.reduce((s, g) => s + g, 0);
        let cx = rect.x + d.leftSkipPad + round4((rect.w - d.leftSkipPad - d.rightSkipPad - rawW) / 2);
        grid.slices.forEach((col, cIdx) => {
          const cw = d.sliceCrossSizes[cIdx];
          const ch = d.sliceSizes[cIdx];
          let cy = rect.y + innerPadTop + Math.max(0, round4((innerAvailH - ch) / 2));
          for (const n of col) {
            n.x = cx + round4((cw - n.w) / 2);
            n.y = cy;
            n.cx = n.x + round4(n.w / 2);
            n.cy = n.y + round4(n.h / 2);
            cy += n.h + sibGapV;
          }
          cx += cw + (cIdx < grid.slices.length - 1 ? d.gutters[cIdx] : 0);
        });
      }
      curX += w + (si < stages.length - 1 ? corridorSizes[si] + 12 : 0);
    }
  }

  const allNodes = [...nodeMap.values()];
  const zoneFrames = stageRects.map((rect, si) => ({
    title: stageTitles[si],
    fullPath: stageTitles[si],
    depth: 0,
    rect,
  }));

  // Allocate & spread ports along node boundaries
  type PortReq =
    | { kind: "edge"; ce: ClassEdge; role: "from" | "to"; side: Side; peerPos: number }
    | { kind: "start"; node: LayoutNode; side: Side; peerPos: number };
  const portGroups = new Map<string, PortReq[]>();
  const addPortReq = (nodeId: string, req: PortReq) => {
    const key = `${nodeId}:${req.side}`;
    const arr = portGroups.get(key) ?? [];
    arr.push(req);
    portGroups.set(key, arr);
  };
  for (const n of allNodes) {
    if (n.start) addPortReq(n.id, { kind: "start", node: n, side: "left", peerPos: n.cy });
  }

  const edgePorts = new Map<number, { fromSide: Side; toSide: Side }>();
  for (const ce of classEdges) {
    if (ce.kind === "self") continue;
    const su = stageOf.get(ce.u.id)!;
    const sv = stageOf.get(ce.v.id)!;
    let fromSide: Side;
    let toSide: Side;
    if (ce.kind === "sameRankAdjacent" || ce.kind === "sameRankNonAdjacent") {
      const dir = stageGrids[su].internalDir;
      const slU = subSliceOf.get(ce.u.id)!;
      const slV = subSliceOf.get(ce.v.id)!;
      const pU = posInSliceOf.get(ce.u.id)!;
      const pV = posInSliceOf.get(ce.v.id)!;
      if (ce.kind === "sameRankAdjacent") {
        if (slU === slV) {
          if (dir === "LR") {
            fromSide = pU < pV ? "bottom" : "top";
            toSide = pU < pV ? "top" : "bottom";
          } else {
            fromSide = pU < pV ? "right" : "left";
            toSide = pU < pV ? "left" : "right";
          }
        } else if (dir === "LR") {
          fromSide = slU < slV ? "right" : "left";
          toSide = slU < slV ? "left" : "right";
        } else {
          fromSide = slU < slV ? "bottom" : "top";
          toSide = slU < slV ? "top" : "bottom";
        }
      } else {
        // Non-adjacent skip inside same stage
        fromSide = sameRankSkipSide.get(ce.idx) ?? (isBands ? "bottom" : "right");
        toSide = fromSide;
      }
    } else if (ce.kind === "adjacent") {
      const fwd = sv > su;
      if (isBands) {
        fromSide = fwd ? "bottom" : "top";
        toSide = fwd ? "top" : "bottom";
      } else {
        fromSide = fwd ? "right" : "left";
        toSide = fwd ? "left" : "right";
      }
    } else {
      const fwd = sv > su;
      if (isBands) {
        fromSide = fwd ? "bottom" : "top";
        toSide = fwd ? "top" : "bottom";
      } else {
        fromSide = fwd ? "top" : "bottom";
        toSide = fwd ? "top" : "bottom";
      }
    }
    edgePorts.set(ce.idx, { fromSide, toSide });
    addPortReq(ce.u.id, {
      kind: "edge",
      ce,
      role: "from",
      side: fromSide,
      peerPos: fromSide === "left" || fromSide === "right" ? ce.v.cy : ce.v.cx,
    });
    addPortReq(ce.v.id, {
      kind: "edge",
      ce,
      role: "to",
      side: toSide,
      peerPos: toSide === "left" || toSide === "right" ? ce.u.cy : ce.u.cx,
    });
  }

  const portCoord = new Map<string, { x: number; y: number }>();
  for (const [key, reqs] of portGroups) {
    const [nodeId, side] = key.split(":") as [string, Side];
    const n = nodeMap.get(nodeId)!;
    reqs.sort(
      (a, b) =>
        a.peerPos - b.peerPos || (a.kind === "edge" && b.kind === "edge" ? a.ce.idx - b.ce.idx : 0),
    );
    const isHorizSide = side === "top" || side === "bottom";
    const span = isHorizSide ? Math.max(24, n.w - 36) : Math.max(20, n.h - 24);
    const step = reqs.length <= 1 ? 0 : Math.min(isHorizSide ? 26 : 22, span / Math.max(1, reqs.length - 1));
    const total = step * (reqs.length - 1);
    const base = (isHorizSide ? n.cx : n.cy) - total / 2;
    reqs.forEach((req, ri) => {
      const pos = round4(base + ri * step);
      const coord =
        side === "left"
          ? { x: n.x, y: pos }
          : side === "right"
            ? { x: n.x + n.w, y: pos }
            : side === "top"
              ? { x: pos, y: n.y }
              : { x: pos, y: n.y + n.h };
      if (req.kind === "start") {
        portCoord.set(`start:${nodeId}`, coord);
      } else {
        portCoord.set(`${req.ce.idx}:${req.role}`, coord);
      }
    });
  }

  // Opposing-port alignment snap (makes bidirectional pairs & nearby aligned arrows straight 0-bend lines)
  const portClearOnSide = (
    nodeId: string,
    side: Side,
    skipKeys: Set<string>,
    coordPos: number,
  ): boolean => {
    const reqs = portGroups.get(`${nodeId}:${side}`) ?? [];
    const isHorizSide = side === "top" || side === "bottom";
    for (const r of reqs) {
      const k = r.kind === "start" ? `start:${nodeId}` : `${r.ce.idx}:${r.role}`;
      if (skipKeys.has(k)) continue;
      const pt = portCoord.get(k);
      if (!pt) continue;
      if (Math.abs((isHorizSide ? pt.x : pt.y) - coordPos) < 14) return false;
    }
    return true;
  };

  const straightSnappedIds = new Set<number>();

  // 1. Joint bidirectional opposing-pair alignment snap (e.g., forward + return between the same 2 nodes)
  const eligibleSnap = classEdges.filter(
    (ce) => ce.kind === "adjacent" || ce.kind === "sameRankAdjacent",
  );
  for (let i = 0; i < eligibleSnap.length; i++) {
    const e1 = eligibleSnap[i];
    if (straightSnappedIds.has(e1.idx)) continue;
    const e2 = eligibleSnap.find(
      (cand, j) =>
        j > i &&
        !straightSnappedIds.has(cand.idx) &&
        cand.u.id === e1.v.id &&
        cand.v.id === e1.u.id,
    );
    if (!e2) continue;
    const ports1 = edgePorts.get(e1.idx);
    const ports2 = edgePorts.get(e2.idx);
    const pf1 = portCoord.get(`${e1.idx}:from`);
    const pt1 = portCoord.get(`${e1.idx}:to`);
    const pf2 = portCoord.get(`${e2.idx}:from`);
    const pt2 = portCoord.get(`${e2.idx}:to`);
    if (!ports1 || !ports2 || !pf1 || !pt1 || !pf2 || !pt2) continue;
    const vertBoth =
      ((ports1.fromSide === "bottom" && ports1.toSide === "top") ||
        (ports1.fromSide === "top" && ports1.toSide === "bottom")) &&
      ((ports2.fromSide === "bottom" && ports2.toSide === "top") ||
        (ports2.fromSide === "top" && ports2.toSide === "bottom"));
    const horizBoth =
      ((ports1.fromSide === "right" && ports1.toSide === "left") ||
        (ports1.fromSide === "left" && ports1.toSide === "right")) &&
      ((ports2.fromSide === "right" && ports2.toSide === "left") ||
        (ports2.fromSide === "left" && ports2.toSide === "right"));
    if (vertBoth) {
      const ovMin = Math.max(e1.u.x + 14, e1.v.x + 14);
      const ovMax = Math.min(e1.u.x + e1.u.w - 14, e1.v.x + e1.v.w - 14);
      if (ovMax - ovMin >= 24) {
        const mid = (ovMin + ovMax) / 2;
        const gap = Math.min(28, Math.max(20, round4((ovMax - ovMin) * 0.4)));
        const skipU = new Set([`${e1.idx}:from`, `${e2.idx}:to`]);
        const skipV = new Set([`${e1.idx}:to`, `${e2.idx}:from`]);
        const e1Left = pf1.x + pt1.x <= pf2.x + pt2.x;
        for (const shift of [0, -12, 12, -24, 24]) {
          const cLeft = round4(mid + shift - gap / 2);
          const cRight = round4(mid + shift + gap / 2);
          if (cLeft < ovMin || cRight > ovMax) continue;
          const c1 = e1Left ? cLeft : cRight;
          const c2 = e1Left ? cRight : cLeft;
          const s1: Seg = { x1: c1, y1: pf1.y, x2: c1, y2: pt1.y };
          const s2: Seg = { x1: c2, y1: pf2.y, x2: c2, y2: pt2.y };
          const clearNodes = !allNodes.some(
            (n) =>
              n.id !== e1.u.id &&
              n.id !== e1.v.id &&
              (segIntersectsRect(s1, n, 6) || segIntersectsRect(s2, n, 6)),
          );
          if (
            clearNodes &&
            portClearOnSide(e1.u.id, ports1.fromSide, skipU, c1) &&
            portClearOnSide(e1.u.id, ports2.toSide, skipU, c2) &&
            portClearOnSide(e1.v.id, ports1.toSide, skipV, c1) &&
            portClearOnSide(e1.v.id, ports2.fromSide, skipV, c2)
          ) {
            pf1.x = c1;
            pt1.x = c1;
            pf2.x = c2;
            pt2.x = c2;
            straightSnappedIds.add(e1.idx);
            straightSnappedIds.add(e2.idx);
            break;
          }
        }
      }
    } else if (horizBoth) {
      const ovMin = Math.max(e1.u.y + 12, e1.v.y + 12);
      const ovMax = Math.min(e1.u.y + e1.u.h - 12, e1.v.y + e1.v.h - 12);
      if (ovMax - ovMin >= 24) {
        const mid = (ovMin + ovMax) / 2;
        const gap = Math.min(26, Math.max(18, round4((ovMax - ovMin) * 0.4)));
        const skipU = new Set([`${e1.idx}:from`, `${e2.idx}:to`]);
        const skipV = new Set([`${e1.idx}:to`, `${e2.idx}:from`]);
        const e1Top = pf1.y + pt1.y <= pf2.y + pt2.y;
        for (const shift of [0, -10, 10, -20, 20]) {
          const cTop = round4(mid + shift - gap / 2);
          const cBot = round4(mid + shift + gap / 2);
          if (cTop < ovMin || cBot > ovMax) continue;
          const c1 = e1Top ? cTop : cBot;
          const c2 = e1Top ? cBot : cTop;
          const s1: Seg = { x1: pf1.x, y1: c1, x2: pt1.x, y2: c1 };
          const s2: Seg = { x1: pf2.x, y1: c2, x2: pt2.x, y2: c2 };
          const clearNodes = !allNodes.some(
            (n) =>
              n.id !== e1.u.id &&
              n.id !== e1.v.id &&
              (segIntersectsRect(s1, n, 6) || segIntersectsRect(s2, n, 6)),
          );
          if (
            clearNodes &&
            portClearOnSide(e1.u.id, ports1.fromSide, skipU, c1) &&
            portClearOnSide(e1.u.id, ports2.toSide, skipU, c2) &&
            portClearOnSide(e1.v.id, ports1.toSide, skipV, c1) &&
            portClearOnSide(e1.v.id, ports2.fromSide, skipV, c2)
          ) {
            pf1.y = c1;
            pt1.y = c1;
            pf2.y = c2;
            pt2.y = c2;
            straightSnappedIds.add(e1.idx);
            straightSnappedIds.add(e2.idx);
            break;
          }
        }
      }
    }
  }

  // 2. Single-edge opposing-port alignment snap across candidates
  const snapCandidates = eligibleSnap
    .filter((ce) => !straightSnappedIds.has(ce.idx))
    .map((ce) => {
      const pf = portCoord.get(`${ce.idx}:from`);
      const pt = portCoord.get(`${ce.idx}:to`);
      return { ce, delta: pf && pt ? Math.hypot(pf.x - pt.x, pf.y - pt.y) : 9999 };
    })
    .sort((a, b) => a.delta - b.delta);

  for (const { ce } of snapCandidates) {
    const ports = edgePorts.get(ce.idx);
    const pFrom = portCoord.get(`${ce.idx}:from`);
    const pTo = portCoord.get(`${ce.idx}:to`);
    if (!ports || !pFrom || !pTo) continue;
    const vertOpp =
      (ports.fromSide === "bottom" && ports.toSide === "top") ||
      (ports.fromSide === "top" && ports.toSide === "bottom");
    const horizOpp =
      (ports.fromSide === "right" && ports.toSide === "left") ||
      (ports.fromSide === "left" && ports.toSide === "right");
    const skipFrom = new Set([`${ce.idx}:from`]);
    const skipTo = new Set([`${ce.idx}:to`]);
    if (vertOpp) {
      const ovMin = Math.max(ce.u.x + 14, ce.v.x + 14);
      const ovMax = Math.min(ce.u.x + ce.u.w - 14, ce.v.x + ce.v.w - 14);
      if (ovMin <= ovMax && Math.abs(pFrom.x - pTo.x) <= 76) {
        const mid = (pFrom.x + pTo.x) / 2;
        const ovMid = (ovMin + ovMax) / 2;
        const rawCands = [mid, pTo.x, pFrom.x, ovMid, mid - 8, mid + 8, mid - 16, mid + 16];
        const tested = new Set<number>();
        for (const rc of rawCands) {
          const snapX = round4(Math.min(ovMax, Math.max(ovMin, rc)));
          if (tested.has(snapX)) continue;
          tested.add(snapX);
          const straightSeg: Seg = { x1: snapX, y1: pFrom.y, x2: snapX, y2: pTo.y };
          const clearNodes = !allNodes.some(
            (n) => n.id !== ce.u.id && n.id !== ce.v.id && segIntersectsRect(straightSeg, n, 6),
          );
          if (
            clearNodes &&
            portClearOnSide(ce.u.id, ports.fromSide, skipFrom, snapX) &&
            portClearOnSide(ce.v.id, ports.toSide, skipTo, snapX)
          ) {
            pFrom.x = snapX;
            pTo.x = snapX;
            straightSnappedIds.add(ce.idx);
            break;
          }
        }
      }
    } else if (horizOpp) {
      const ovMin = Math.max(ce.u.y + 12, ce.v.y + 12);
      const ovMax = Math.min(ce.u.y + ce.u.h - 12, ce.v.y + ce.v.h - 12);
      if (ovMin <= ovMax && Math.abs(pFrom.y - pTo.y) <= 76) {
        const mid = (pFrom.y + pTo.y) / 2;
        const ovMid = (ovMin + ovMax) / 2;
        const rawCands = [mid, pTo.y, pFrom.y, ovMid, mid - 8, mid + 8, mid - 16, mid + 16];
        const tested = new Set<number>();
        for (const rc of rawCands) {
          const snapY = round4(Math.min(ovMax, Math.max(ovMin, rc)));
          if (tested.has(snapY)) continue;
          tested.add(snapY);
          const straightSeg: Seg = { x1: pFrom.x, y1: snapY, x2: pTo.x, y2: snapY };
          const clearNodes = !allNodes.some(
            (n) => n.id !== ce.u.id && n.id !== ce.v.id && segIntersectsRect(straightSeg, n, 6),
          );
          if (
            clearNodes &&
            portClearOnSide(ce.u.id, ports.fromSide, skipFrom, snapY) &&
            portClearOnSide(ce.v.id, ports.toSide, skipTo, snapY)
          ) {
            pFrom.y = snapY;
            pTo.y = snapY;
            straightSnappedIds.add(ce.idx);
            break;
          }
        }
      }
    }
  }

  // Order tracks in a corridor/gutter so an edge leaving the near wall completes its turn
  // before another edge dropping to/from the far wall crosses that same perpendicular line.
  const orderGutterTracks = (list: ClassEdge[], horizGutter: boolean): ClassEdge[] => {
    if (list.length <= 1) return list;
    const base = [...list].sort((a, b) =>
      horizGutter ? (a.u.cx + a.v.cx) - (b.u.cx + b.v.cx) : (a.u.cy + a.v.cy) - (b.u.cy + b.v.cy),
    );
    const n = base.length;
    const adj: number[][] = Array.from({ length: n }, () => []);
    const indeg = new Array<number>(n).fill(0);
    const getLegs = (ce: ClassEdge) => {
      const pf = portCoord.get(`${ce.idx}:from`)!;
      const pt = portCoord.get(`${ce.idx}:to`)!;
      const ports = edgePorts.get(ce.idx)!;
      const nearSide = horizGutter ? "bottom" : "right";
      const farSide = horizGutter ? "top" : "left";
      return {
        nearCoord: ports.fromSide === nearSide ? (horizGutter ? pf.x : pf.y) : ports.toSide === nearSide ? (horizGutter ? pt.x : pt.y) : undefined,
        farCoord: ports.fromSide === farSide ? (horizGutter ? pf.x : pf.y) : ports.toSide === farSide ? (horizGutter ? pt.x : pt.y) : undefined,
      };
    };
    const legs = base.map(getLegs);
    for (let i = 0; i < n; i++) {
      for (let j = 0; j < n; j++) {
        if (i === j) continue;
        const nc = legs[i].nearCoord;
        const fc = legs[j].farCoord;
        if (nc !== undefined && fc !== undefined && Math.abs(nc - fc) < 12) {
          adj[i].push(j);
          indeg[j]++;
        }
      }
    }
    const ordered: ClassEdge[] = [];
    const used = new Array<boolean>(n).fill(false);
    while (ordered.length < n) {
      let pick = -1;
      for (let i = 0; i < n; i++) {
        if (!used[i] && indeg[i] === 0) {
          pick = i;
          break;
        }
      }
      if (pick === -1) pick = used.findIndex((u) => !u);
      used[pick] = true;
      ordered.push(base[pick]);
      for (const nxt of adj[pick]) indeg[nxt]--;
    }
    return ordered;
  };

  // Assign corridor track coordinates (excluding already-straight snapped arrows)
  const corridorTracks = new Map<number, number>();
  for (let c = 0; c < stages.length - 1; c++) {
    const rawCorridor = classEdges.filter(
      (ce) => ce.kind === "adjacent" && ce.minR === c && !straightSnappedIds.has(ce.idx),
    );
    const bentInCorridor = orderGutterTracks(rawCorridor, isBands);
    if (!bentInCorridor.length) continue;
    const cStart =
      (isBands ? stageRects[c].y + stageRects[c].h : stageRects[c].x + stageRects[c].w) +
      startBusStubs[c] * 14 +
      6;
    const cEnd =
      (isBands ? stageRects[c + 1].y : stageRects[c + 1].x) - endBusStubs[c] * 14 - 6;
    const usable = Math.max(18, cEnd - cStart - 16);
    bentInCorridor.forEach((ce, ti) => {
      const pos = round4(cStart + 8 + ((ti + 0.5) / bentInCorridor.length) * usable);
      corridorTracks.set(ce.idx, pos);
    });
  }

  // Assign internal gutter track coordinates for bent adjacent-slice edges inside stages
  const intraGutterTracks = new Map<number, number>();
  for (let si = 0; si < stages.length; si++) {
    const grid = stageGrids[si];
    for (let gi = 0; gi < grid.slices.length - 1; gi++) {
      const rawGutter = classEdges.filter((ce) => {
        if (ce.kind !== "sameRankAdjacent" || straightSnappedIds.has(ce.idx)) return false;
        const su = stageOf.get(ce.u.id)!;
        if (su !== si) return false;
        const slU = subSliceOf.get(ce.u.id)!;
        const slV = subSliceOf.get(ce.v.id)!;
        return slU !== slV && Math.min(slU, slV) === gi;
      });
      const bentInGutter = orderGutterTracks(rawGutter, grid.internalDir === "TD");
      if (!bentInGutter.length) continue;
      const sliceA = grid.slices[gi];
      const sliceB = grid.slices[gi + 1];
      const gStart =
        grid.internalDir === "LR"
          ? Math.max(...sliceA.map((n) => n.x + n.w))
          : Math.max(...sliceA.map((n) => n.y + n.h));
      const gEnd =
        grid.internalDir === "LR"
          ? Math.min(...sliceB.map((n) => n.x))
          : Math.min(...sliceB.map((n) => n.y));
      const usable = Math.max(16, gEnd - gStart - 16);
      bentInGutter.forEach((ce, ti) => {
        const pos = round4(gStart + 8 + ((ti + 0.5) / bentInGutter.length) * usable);
        intraGutterTracks.set(ce.idx, pos);
      });
    }
  }

  const busTrackStep = density === "compact" ? 26 : 30;
  const fwdBus = busEdges.filter((ce) => stageOf.get(ce.v.id)! > stageOf.get(ce.u.id)!);
  const bwdBus = busEdges.filter((ce) => stageOf.get(ce.v.id)! < stageOf.get(ce.u.id)!);
  const busCoordMap = new Map<number, number>();

  if (isBands) {
    const rightBase = stageRects[0].x + stageRects[0].w + 28;
    const leftBase = stageRects[0].x - 28;
    fwdBus.sort((a, b) => (a.maxR - a.minR) - (b.maxR - b.minR) || a.minR - b.minR);
    bwdBus.sort((a, b) => (a.maxR - a.minR) - (b.maxR - b.minR) || a.minR - b.minR);
    fwdBus.forEach((ce, i) => {
      const xBus = round4(rightBase + i * busTrackStep);
      busCoordMap.set(ce.idx, xBus);
      ce.busAxisCoord = xBus;
      ce.longDir = "down";
    });
    bwdBus.forEach((ce, i) => {
      const xBus = round4(leftBase - i * busTrackStep);
      busCoordMap.set(ce.idx, xBus);
      ce.busAxisCoord = xBus;
      ce.longDir = "up";
    });
  } else {
    const topBase = stageRects[0].y - 28;
    const botBase = stageRects[0].y + stageRects[0].h + 28;
    fwdBus.sort((a, b) => (a.maxR - a.minR) - (b.maxR - b.minR) || a.minR - b.minR);
    bwdBus.sort((a, b) => (a.maxR - a.minR) - (b.maxR - b.minR) || a.minR - b.minR);
    fwdBus.forEach((ce, i) => {
      const yBus = round4(topBase - i * busTrackStep);
      busCoordMap.set(ce.idx, yBus);
      ce.busAxisCoord = yBus;
      ce.longDir = "right";
    });
    bwdBus.forEach((ce, i) => {
      const yBus = round4(botBase + i * busTrackStep);
      busCoordMap.set(ce.idx, yBus);
      ce.busAxisCoord = yBus;
      ce.longDir = "left";
    });
  }

  // Helper to detour around sibling nodes inside a 2D stage grid using 2D span-aware collision intervals
  type SpanSlot = { pos: number; a: number; b: number };
  const stageDetourCounter = new Array(stages.length).fill(0);
  const usedDetourLanes: SpanSlot[][] = Array.from({ length: stages.length }, () => []);
  const usedDetourGaps: SpanSlot[][] = Array.from({ length: stages.length }, () => []);
  const spansOverlap = (a1: number, b1: number, a2: number, b2: number) =>
    Math.max(Math.min(a1, b1), Math.min(a2, b2)) <= Math.min(Math.max(a1, b1), Math.max(a2, b2)) + 6;
  for (const ce of classEdges) {
    const gp = intraGutterTracks.get(ce.idx);
    if (gp !== undefined) {
      const si = stageOf.get(ce.u.id)!;
      const pf = portCoord.get(`${ce.idx}:from`)!;
      const pt = portCoord.get(`${ce.idx}:to`)!;
      const horiz = stageGrids[si].internalDir === "TD";
      const isGapCoord = isBands ? horiz : !horiz;
      (isGapCoord ? usedDetourGaps[si] : usedDetourLanes[si]).push({
        pos: gp,
        a: Math.min(horiz ? pf.x : pf.y, horiz ? pt.x : pt.y),
        b: Math.max(horiz ? pf.x : pf.y, horiz ? pt.x : pt.y),
      });
    }
    if (ce.kind === "adjacent" || ce.kind === "bus" || ce.kind === "sameRankNonAdjacent") {
      const pf = portCoord.get(`${ce.idx}:from`);
      const pt = portCoord.get(`${ce.idx}:to`);
      if (pf) {
        const srU = stageRects[stageOf.get(ce.u.id)!];
        usedDetourLanes[stageOf.get(ce.u.id)!].push({
          pos: isBands ? pf.x : pf.y,
          a: isBands ? srU.y : srU.x,
          b: isBands ? srU.y + srU.h : srU.x + srU.w,
        });
      }
      if (pt) {
        const srV = stageRects[stageOf.get(ce.v.id)!];
        usedDetourLanes[stageOf.get(ce.v.id)!].push({
          pos: isBands ? pt.x : pt.y,
          a: isBands ? srV.y : srV.x,
          b: isBands ? srV.y + srV.h : srV.x + srV.w,
        });
      }
    }
  }
  const overlapsSlot = (slots: SpanSlot[], cand: number, sa: number, sb: number, minSep: number) =>
    slots.some((s) => Math.abs(s.pos - cand) < minSep && spansOverlap(s.a, s.b, sa, sb));
  const pickUnique = (
    val: number,
    used: SpanSlot[],
    sa: number,
    sb: number,
    step: number,
    isValid?: (cand: number) => boolean,
    minSep = 10,
  ): number => {
    const cands: number[] = [round4(val)];
    for (let k = 1; k <= 16; k++) {
      const dir = k % 2 === 1 ? 1 : -1;
      const mult = Math.ceil(k / 2);
      cands.push(round4(val + dir * mult * step));
    }
    const chosen =
      cands.find((c) => !overlapsSlot(used, c, sa, sb, minSep) && (!isValid || isValid(c))) ??
      cands.find((c) => !isValid || isValid(c)) ??
      cands[0];
    used.push({ pos: chosen, a: Math.min(sa, sb), b: Math.max(sa, sb) });
    return chosen;
  };
  const buildOffsetCands = (val: number, step = 8, count = 16): number[] => {
    const res = [round4(val)];
    for (let k = 1; k <= count; k++) {
      const dir = k % 2 === 1 ? 1 : -1;
      const mult = Math.ceil(k / 2);
      res.push(round4(val + dir * mult * step));
    }
    return res;
  };
  const clearStageExit = (
    node: LayoutNode,
    pStart: { x: number; y: number },
    towardEnd: number,
    stageIdx: number,
    targetCross?: number,
  ): { pts: { x: number; y: number }[]; laneCoord: number } => {
    const siblings = stages[stageIdx].filter((s) => s.id !== node.id);
    const grid = stageGrids[stageIdx];
    const slIdx = subSliceOf.get(node.id)!;
    if (isBands) {
      const seg: Seg = { x1: pStart.x, y1: pStart.y, x2: pStart.x, y2: towardEnd };
      const blockers = siblings.filter((s) => segIntersectsRect(seg, s, 6));
      if (!blockers.length) return { pts: [], laneCoord: pStart.x };
      const detIdx = stageDetourCounter[stageIdx]++;
      const goDown = towardEnd > node.cy;
      const inGutter =
        (grid.internalDir === "TD" && goDown && slIdx + 1 < grid.slices.length) ||
        (grid.internalDir === "TD" && !goDown && slIdx > 0);
      const baseGapY =
        grid.internalDir === "TD" && goDown && slIdx + 1 < grid.slices.length
          ? round4((Math.max(...grid.slices[slIdx].map((x) => x.y + x.h)) + Math.min(...grid.slices[slIdx + 1].map((x) => x.y))) / 2)
          : grid.internalDir === "TD" && !goDown && slIdx > 0
            ? round4((Math.max(...grid.slices[slIdx - 1].map((x) => x.y + x.h)) + Math.min(...grid.slices[slIdx].map((x) => x.y))) / 2)
            : round4(pStart.y + (goDown ? 12 : -12));
      const validGapY = (gy: number) =>
        (inGutter || (goDown ? gy >= pStart.y + 4 : gy <= pStart.y - 4)) &&
        !siblings.some((s) => segIntersectsRect({ x1: pStart.x, y1: pStart.y, x2: pStart.x, y2: gy }, s, 4));
      const sr = stageRects[stageIdx];
      const candidates = [sr.x + 14 + detIdx * 10, sr.x + sr.w - 14 - detIdx * 10];
      for (const b of blockers) {
        candidates.push(b.x - 14, b.x + b.w + 14);
      }
      // Mid-gaps between adjacent sibling nodes in the blocking row
      const sortedBlockers = [...siblings]
        .filter((s) => Math.min(s.y + s.h, Math.max(pStart.y, towardEnd)) > Math.max(s.y, Math.min(pStart.y, towardEnd)))
        .sort((a, b) => a.x - b.x);
      for (let bi = 0; bi + 1 < sortedBlockers.length; bi++) {
        if (sortedBlockers[bi + 1].x - (sortedBlockers[bi].x + sortedBlockers[bi].w) >= 24) {
          candidates.push(round4((sortedBlockers[bi].x + sortedBlockers[bi].w + sortedBlockers[bi + 1].x) / 2));
        }
      }
      candidates.sort(
        (a, b) =>
          Math.abs(a - pStart.x) +
          (targetCross !== undefined ? Math.abs(a - targetCross) : 0) -
          (Math.abs(b - pStart.x) + (targetCross !== undefined ? Math.abs(b - targetCross) : 0)),
      );
      const validBestXAt = (gy: number, cx: number) =>
        !siblings.some(
          (s) =>
            segIntersectsRect({ x1: pStart.x, y1: gy, x2: cx, y2: gy }, s, 4) ||
            segIntersectsRect({ x1: cx, y1: gy, x2: cx, y2: towardEnd }, s, 4),
        );
      let chosenGapY: number | undefined;
      let chosenBestX: number | undefined;
      let fallbackPair: { gy: number; bx: number; minSepDist: number } | undefined;
      for (const gy of buildOffsetCands(baseGapY, 8, 16)) {
        if (!validGapY(gy)) continue;
        const rawX =
          candidates.find((cx) => !overlapsSlot(usedDetourLanes[stageIdx], cx, gy, towardEnd, 10) && validBestXAt(gy, cx)) ??
          candidates.find((cx) => validBestXAt(gy, cx)) ??
          (pStart.x < sr.x + sr.w / 2 ? sr.x + 14 + detIdx * 10 : sr.x + sr.w - 14 - detIdx * 10);
        const bxCands = buildOffsetCands(rawX, 8, 16);
        const bx =
          bxCands.find((cx) => !overlapsSlot(usedDetourLanes[stageIdx], cx, gy, towardEnd, 6) && validBestXAt(gy, cx)) ??
          bxCands.find((cx) => validBestXAt(gy, cx)) ??
          bxCands[0];
        const gapClear = !overlapsSlot(usedDetourGaps[stageIdx], gy, Math.min(pStart.x, bx), Math.max(pStart.x, bx), 6);
        const laneClear = !overlapsSlot(usedDetourLanes[stageIdx], bx, Math.min(gy, towardEnd), Math.max(gy, towardEnd), 6);
        if (gapClear && laneClear) {
          chosenGapY = gy;
          chosenBestX = bx;
          break;
        }
        const sa = Math.min(pStart.x, bx);
        const sb = Math.max(pStart.x, bx);
        const sepDist = usedDetourGaps[stageIdx].reduce(
          (best, s) => (spansOverlap(s.a, s.b, sa, sb) ? Math.min(best, Math.abs(s.pos - gy)) : best),
          999,
        );
        if (!fallbackPair || sepDist > fallbackPair.minSepDist) {
          fallbackPair = { gy, bx, minSepDist: sepDist };
        }
      }
      const gapY = chosenGapY ?? fallbackPair?.gy ?? round4(baseGapY);
      const bestX = chosenBestX ?? fallbackPair?.bx ?? round4(pStart.x < sr.x + sr.w / 2 ? sr.x + 14 + detIdx * 10 : sr.x + sr.w - 14 - detIdx * 10);
      usedDetourGaps[stageIdx].push({ pos: gapY, a: Math.min(pStart.x, bestX), b: Math.max(pStart.x, bestX) });
      usedDetourLanes[stageIdx].push({ pos: bestX, a: Math.min(gapY, towardEnd), b: Math.max(gapY, towardEnd) });
      return { pts: [{ x: pStart.x, y: gapY }, { x: bestX, y: gapY }], laneCoord: bestX };
    }
    const seg: Seg = { x1: pStart.x, y1: pStart.y, x2: towardEnd, y2: pStart.y };
    const blockers = siblings.filter((s) => segIntersectsRect(seg, s, 6));
    if (!blockers.length) return { pts: [], laneCoord: pStart.y };
    const detIdx = stageDetourCounter[stageIdx]++;
    const goRight = towardEnd > node.cx;
    const inGutter =
      (grid.internalDir === "LR" && goRight && slIdx + 1 < grid.slices.length) ||
      (grid.internalDir === "LR" && !goRight && slIdx > 0);
    const baseGapX =
      grid.internalDir === "LR" && goRight && slIdx + 1 < grid.slices.length
        ? round4((Math.max(...grid.slices[slIdx].map((x) => x.x + x.w)) + Math.min(...grid.slices[slIdx + 1].map((x) => x.x))) / 2)
        : grid.internalDir === "LR" && !goRight && slIdx > 0
          ? round4((Math.max(...grid.slices[slIdx - 1].map((x) => x.x + x.w)) + Math.min(...grid.slices[slIdx].map((x) => x.x))) / 2)
          : round4(pStart.x + (goRight ? 12 : -12));
    const validGapX = (gx: number) =>
      (inGutter || (goRight ? gx >= pStart.x + 4 : gx <= pStart.x - 4)) &&
      !siblings.some((s) => segIntersectsRect({ x1: pStart.x, y1: pStart.y, x2: gx, y2: pStart.y }, s, 4));
    const sr = stageRects[stageIdx];
    const candidates = [sr.y + innerPadTop - 6, sr.y + sr.h - 12 - detIdx * 10];
    for (const b of blockers) {
      candidates.push(b.y - 14, b.y + b.h + 14);
    }
    const sortedBlockers = [...siblings]
      .filter((s) => Math.min(s.x + s.w, Math.max(pStart.x, towardEnd)) > Math.max(s.x, Math.min(pStart.x, towardEnd)))
      .sort((a, b) => a.y - b.y);
    for (let bi = 0; bi + 1 < sortedBlockers.length; bi++) {
      if (sortedBlockers[bi + 1].y - (sortedBlockers[bi].y + sortedBlockers[bi].h) >= 24) {
        candidates.push(round4((sortedBlockers[bi].y + sortedBlockers[bi].h + sortedBlockers[bi + 1].y) / 2));
      }
    }
    candidates.sort(
      (a, b) =>
        Math.abs(a - pStart.y) +
        (targetCross !== undefined ? Math.abs(a - targetCross) : 0) -
        (Math.abs(b - pStart.y) + (targetCross !== undefined ? Math.abs(b - targetCross) : 0)),
    );
    const validBestYAt = (gx: number, cy: number) =>
      !siblings.some(
        (s) =>
          segIntersectsRect({ x1: gx, y1: pStart.y, x2: gx, y2: cy }, s, 4) ||
          segIntersectsRect({ x1: gx, y1: cy, x2: towardEnd, y2: cy }, s, 4),
      );
    let chosenGapX: number | undefined;
    let chosenBestY: number | undefined;
    let fallbackColPair: { gx: number; by: number; minSepDist: number } | undefined;
    for (const gx of buildOffsetCands(baseGapX, 8, 16)) {
      if (!validGapX(gx)) continue;
      const rawY =
        candidates.find((cy) => !overlapsSlot(usedDetourLanes[stageIdx], cy, gx, towardEnd, 10) && validBestYAt(gx, cy)) ??
        candidates.find((cy) => validBestYAt(gx, cy)) ??
        round4(sr.y + sr.h - 12 - detIdx * 10);
      const byCands = buildOffsetCands(rawY, 8, 16);
      const by =
        byCands.find((cy) => !overlapsSlot(usedDetourLanes[stageIdx], cy, gx, towardEnd, 6) && validBestYAt(gx, cy)) ??
        byCands.find((cy) => validBestYAt(gx, cy)) ??
        byCands[0];
      const gapClear = !overlapsSlot(usedDetourGaps[stageIdx], gx, Math.min(pStart.y, by), Math.max(pStart.y, by), 6);
      const laneClear = !overlapsSlot(usedDetourLanes[stageIdx], by, Math.min(gx, towardEnd), Math.max(gx, towardEnd), 6);
      if (gapClear && laneClear) {
        chosenGapX = gx;
        chosenBestY = by;
        break;
      }
      const sa = Math.min(pStart.y, by);
      const sb = Math.max(pStart.y, by);
      const sepDist = usedDetourGaps[stageIdx].reduce(
        (best, s) => (spansOverlap(s.a, s.b, sa, sb) ? Math.min(best, Math.abs(s.pos - gx)) : best),
        999,
      );
      if (!fallbackColPair || sepDist > fallbackColPair.minSepDist) {
        fallbackColPair = { gx, by, minSepDist: sepDist };
      }
    }
    const gapX = chosenGapX ?? fallbackColPair?.gx ?? round4(baseGapX);
    const bestY = chosenBestY ?? fallbackColPair?.by ?? round4(sr.y + sr.h - 12 - detIdx * 10);
    usedDetourGaps[stageIdx].push({ pos: gapX, a: Math.min(pStart.y, bestY), b: Math.max(pStart.y, bestY) });
    usedDetourLanes[stageIdx].push({ pos: bestY, a: Math.min(gapX, towardEnd), b: Math.max(gapX, towardEnd) });
    return { pts: [{ x: gapX, y: pStart.y }, { x: gapX, y: bestY }], laneCoord: bestY };
  };

  // Unified physical strip counters for bus entry/exit stubs so lines never stack collinearly
  const corridorTopStubUsed = new Array(Math.max(0, stages.length - 1)).fill(0);
  const corridorBotStubUsed = new Array(Math.max(0, stages.length - 1)).fill(0);
  let outerTopStubUsed = 0;
  let outerBotStubUsed = 0;
  const colRightStubUsed = new Array(stages.length).fill(0);
  const colLeftStubUsed = new Array(stages.length).fill(0);

  // Route every edge cleanly
  const intraSkipCounter = new Array(stages.length).fill(0);
  const intraSkipLeftCounter = new Array(stages.length).fill(0);
  const intraSkipRightCounter = new Array(stages.length).fill(0);
  const routes: EdgeRoute[] = [];
  for (const ce of classEdges) {
    let pts: { x: number; y: number }[];
    if (ce.kind === "self") {
      const n = ce.u;
      const sxCands = [0.76, 0.84, 0.88, 0.68, 0.6, 0.24].map((f) =>
        round4(Math.min(n.x + n.w - 12, Math.max(n.x + 12, n.x + n.w * f))),
      );
      const sx = sxCands.find((cx) => portClearOnSide(n.id, "top", new Set(), cx)) ?? sxCands[0];
      const ryCands = [12, 20, 28, n.h - 12].map((off) =>
        round4(Math.min(n.y + n.h - 10, Math.max(n.y + 10, n.y + off))),
      );
      const ry = ryCands.find((cy) => portClearOnSide(n.id, "right", new Set(), cy)) ?? ryCands[0];
      const tx = round4(n.x + n.w * 0.88);
      const topY = round4(n.y - 22);
      pts = [
        { x: sx, y: n.y },
        { x: sx, y: topY },
        { x: tx + 14, y: topY },
        { x: tx + 14, y: ry },
        { x: n.x + n.w, y: ry },
      ];
    } else {
      const pFrom = portCoord.get(`${ce.idx}:from`)!;
      const pTo = portCoord.get(`${ce.idx}:to`)!;
      const su = stageOf.get(ce.u.id)!;
      const sv = stageOf.get(ce.v.id)!;

      if (ce.kind === "sameRankAdjacent") {
        const dir = stageGrids[su].internalDir;
        const slU = subSliceOf.get(ce.u.id)!;
        const slV = subSliceOf.get(ce.v.id)!;
        if (straightSnappedIds.has(ce.idx)) {
          pts = [pFrom, pTo];
        } else if (slU === slV) {
          if (dir === "LR" ? pFrom.x === pTo.x : pFrom.y === pTo.y) {
            pts = [pFrom, pTo];
          } else if (dir === "TD") {
            const midX = round4((pFrom.x + pTo.x) / 2);
            pts = [pFrom, { x: midX, y: pFrom.y }, { x: midX, y: pTo.y }, pTo];
          } else {
            const midY = round4((pFrom.y + pTo.y) / 2);
            pts = [pFrom, { x: pFrom.x, y: midY }, { x: pTo.x, y: midY }, pTo];
          }
        } else {
          const gPos = intraGutterTracks.get(ce.idx)!;
          if (dir === "LR") {
            pts = [pFrom, { x: gPos, y: pFrom.y }, { x: gPos, y: pTo.y }, pTo];
          } else {
            pts = [pFrom, { x: pFrom.x, y: gPos }, { x: pTo.x, y: gPos }, pTo];
          }
        }
      } else if (ce.kind === "sameRankNonAdjacent") {
        const sr = stageRects[su];
        const stageMaxBottom = Math.max(...stages[su].map((n) => n.y + n.h));
        const stageMaxRight = Math.max(...stages[su].map((n) => n.x + n.w));
        const stageMinLeft = Math.min(...stages[su].map((n) => n.x));
        if (isBands) {
          const track = intraSkipCounter[su]++;
          const laneY = round4(Math.min(sr.y + sr.h - 6, stageMaxBottom + 16 + track * intraTrackStep));
          const ex = clearStageExit(ce.u, pFrom, laneY, su, pTo.x);
          const en = clearStageExit(ce.v, pTo, laneY, sv, pFrom.x);
          pts = [
            pFrom,
            ...ex.pts,
            { x: ex.laneCoord, y: laneY },
            { x: en.laneCoord, y: laneY },
            ...[...en.pts].reverse(),
            pTo,
          ];
        } else if ((sameRankSkipSide.get(ce.idx) ?? "right") === "left") {
          const track = intraSkipLeftCounter[su]++;
          const laneX = round4(Math.max(sr.x + 8, stageMinLeft - 16 - track * intraTrackStep));
          const ex = clearStageExit(ce.u, pFrom, laneX, su, pTo.y);
          const en = clearStageExit(ce.v, pTo, laneX, sv, pFrom.y);
          pts = [
            pFrom,
            ...ex.pts,
            { x: laneX, y: ex.laneCoord },
            { x: laneX, y: en.laneCoord },
            ...[...en.pts].reverse(),
            pTo,
          ];
        } else {
          const track = intraSkipRightCounter[su]++;
          const laneX = round4(Math.min(sr.x + sr.w - 8, stageMaxRight + 16 + track * intraTrackStep));
          const ex = clearStageExit(ce.u, pFrom, laneX, su, pTo.y);
          const en = clearStageExit(ce.v, pTo, laneX, sv, pFrom.y);
          pts = [
            pFrom,
            ...ex.pts,
            { x: laneX, y: ex.laneCoord },
            { x: laneX, y: en.laneCoord },
            ...[...en.pts].reverse(),
            pTo,
          ];
        }
      } else if (ce.kind === "adjacent") {
        if (straightSnappedIds.has(ce.idx)) {
          pts = [pFrom, pTo];
        } else {
          const track = corridorTracks.get(ce.idx)!;
          const ex = clearStageExit(ce.u, pFrom, track, su, isBands ? pTo.x : pTo.y);
          const en = clearStageExit(ce.v, pTo, track, sv, isBands ? pFrom.x : pFrom.y);
          if (isBands) {
            pts = [
              pFrom,
              ...ex.pts,
              { x: ex.laneCoord, y: track },
              { x: en.laneCoord, y: track },
              ...[...en.pts].reverse(),
              pTo,
            ];
          } else {
            pts = [
              pFrom,
              ...ex.pts,
              { x: track, y: ex.laneCoord },
              { x: track, y: en.laneCoord },
              ...[...en.pts].reverse(),
              pTo,
            ];
          }
        }
      } else {
        // Multi-stage bypass bus through dedicated outer lanes + non-overlapping corridor strips
        const busCoord = busCoordMap.get(ce.idx)!;
        const srU = stageRects[su];
        const srV = stageRects[sv];
        if (isBands) {
          const fwd = sv > su;
          const allocBelow = (stIdx: number) => {
            if (stIdx < stages.length - 1) {
              const k = corridorTopStubUsed[stIdx]++;
              return round4(stageRects[stIdx].y + stageRects[stIdx].h + 12 + k * 14);
            }
            const k = outerBotStubUsed++;
            return round4(stageRects[stIdx].y + stageRects[stIdx].h + 12 + k * 14);
          };
          const allocAbove = (stIdx: number) => {
            if (stIdx > 0) {
              const k = corridorBotStubUsed[stIdx - 1]++;
              return round4(stageRects[stIdx].y - 12 - k * 14);
            }
            const k = outerTopStubUsed++;
            return round4(stageRects[stIdx].y - 12 - k * 14);
          };
          const yOut = fwd ? allocBelow(su) : allocAbove(su);
          const yIn = fwd ? allocAbove(sv) : allocBelow(sv);
          const ex = clearStageExit(ce.u, pFrom, yOut, su, busCoord);
          const en = clearStageExit(ce.v, pTo, yIn, sv, busCoord);
          pts = [
            pFrom,
            ...ex.pts,
            { x: ex.laneCoord, y: yOut },
            { x: busCoord, y: yOut },
            { x: busCoord, y: yIn },
            { x: en.laneCoord, y: yIn },
            ...[...en.pts].reverse(),
            pTo,
          ];
        } else {
          const sibU = stages[su].filter((s) => s.id !== ce.u.id);
          const sibV = stages[sv].filter((s) => s.id !== ce.v.id);
          const uBlocked = sibU.some((s) => segIntersectsRect({ x1: pFrom.x, y1: pFrom.y, x2: pFrom.x, y2: busCoord }, s, 6));
          const vBlocked = sibV.some((s) => segIntersectsRect({ x1: pTo.x, y1: pTo.y, x2: pTo.x, y2: busCoord }, s, 6));
          const outStub = uBlocked ? colRightStubUsed[su]++ : 0;
          const inStub = vBlocked ? colLeftStubUsed[sv]++ : 0;
          const xU = uBlocked ? round4(srU.x + srU.w + 12 + outStub * 14) : pFrom.x;
          const xV = vBlocked ? round4(srV.x - 12 - inStub * 14) : pTo.x;
          const stepOutY = fwdDirY(pFrom.y, busCoord, uBlocked, outStub);
          const stepInY = fwdDirY(pTo.y, busCoord, vBlocked, inStub);
          pts = [
            pFrom,
            ...(uBlocked ? [{ x: pFrom.x, y: stepOutY }, { x: xU, y: stepOutY }] : []),
            { x: xU, y: busCoord },
            { x: xV, y: busCoord },
            ...(vBlocked ? [{ x: xV, y: stepInY }, { x: pTo.x, y: stepInY }] : []),
            pTo,
          ];
        }
      }
    }
    const segs = segmentsOf(pts);
    routes.push({
      ce,
      edge: ce.edge,
      shortLabel: ce.shortLabel,
      labelText: ce.labelText,
      pillLines: ce.pillLines,
      badgeList: ce.badgeList,
      pts,
      pathD: "",
      segments: segs,
    });
  }

  routes.sort((a, b) => a.ce.idx - b.ce.idx);
  for (const r of routes) {
    const pathLen = r.segments.reduce((s, seg) => s + Math.hypot(seg.x2 - seg.x1, seg.y2 - seg.y1), 0);
    r.ce.isLongEdge = r.ce.kind === "bus" && pathLen >= 380;
    if (r.ce.isLongEdge && r.shortLabel && !r.badgeList.length) {
      r.ce.pillW = ceil4(r.ce.pillW + 12);
    }
  }

  return finalizeAndEmitSectionSvg({
    section,
    sectionIndex,
    slugPrefix,
    options,
    dir: "LR",
    busAxis: isBands ? "x" : "y",
    density,
    edgeStyle,
    allNodes,
    zoneFrames,
    maxZoneDepth: 0,
    routes,
    portCoord,
    marginX,
    marginTop,
  });
}

function fwdDirY(y: number, targetY: number, blocked: boolean, stubIdx = 0): number {
  if (!blocked) return y;
  return round4(y + (targetY < y ? -10 - stubIdx * 10 : 10 + stubIdx * 10));
}

function finalizeAndEmitSectionSvg(params: {
  section: EditorialSection;
  sectionIndex: number;
  slugPrefix: string;
  options?: {
    theme?: "auto" | "light" | "dark";
    profile?: ThemeProfile;
    density?: LayoutDensity;
    layout?: LayoutMode;
    edgeStyle?: EdgeStyle;
  };
  dir: "LR" | "TD";
  busAxis: "x" | "y";
  density: LayoutDensity;
  edgeStyle: EdgeStyle;
  allNodes: LayoutNode[];
  zoneFrames: { title: string; fullPath: string; depth: number; rect: Rect }[];
  maxZoneDepth: number;
  routes: EdgeRoute[];
  portCoord: Map<string, { x: number; y: number }>;
  marginX: number;
  marginTop: number;
}): { svg: string; width: number; height: number } {
  const {
    section,
    sectionIndex,
    slugPrefix,
    options,
    dir,
    busAxis,
    density,
    edgeStyle,
    allNodes,
    zoneFrames,
    maxZoneDepth,
    routes,
    portCoord,
    marginX,
    marginTop,
  } = params;
  const startCount = allNodes.filter((n) => n.start).length;
  const allPlacedSegs = routes.flatMap((r) => r.segments);
  const boxMinX = Math.min(...allNodes.map((n) => n.x), ...zoneFrames.map((z) => z.rect.x));
  const boxMinY = Math.min(...allNodes.map((n) => n.y), ...zoneFrames.map((z) => z.rect.y));
  const boxMaxX = Math.max(...allNodes.map((n) => n.x + n.w), ...zoneFrames.map((z) => z.rect.x + z.rect.w));
  const boxMaxY = Math.max(...allNodes.map((n) => n.y + n.h), ...zoneFrames.map((z) => z.rect.y + z.rect.h));

  // Place collision-free edge label pills BEFORE finalizing bounds so no edge label ever clips
  const placedMasks: Rect[] = [];
  const allNodeRects: Rect[] = allNodes.map((n) => ({ x: n.x, y: n.y, w: n.w, h: n.h }));
  const zoneHeaderLines = (title: string, rectW = 200, reservePx = 36): string[] => {
    const upper = title.toUpperCase();
    const maxCols = Math.max(14, Math.floor((rectW - reservePx) / 6.2));
    return upper.length > maxCols ? wrapText(upper, maxCols, 2) : [upper];
  };
  const buildZoneHeaderMeta = (z: { title: string; depth: number; rect: Rect }) => {
    const stageMatch = z.title.match(/^(STAGE\s+\d+)(?:\s*·\s*(.+))?$/i);
    const chipX = z.rect.x + 10;
    const chipY = z.rect.y + 6;
    if (stageMatch) {
      const badge = stageMatch[1].toUpperCase();
      const restRaw = stageMatch[2]?.trim() ?? "";
      const badgeW = ceil4(textWidth(badge, 8.5, true, 0.08) + 12);
      const restLines = restRaw ? zoneHeaderLines(restRaw, z.rect.w, badgeW + 40) : [];
      const fontSize = restLines.length > 1 ? 8 : 8.5;
      const maxRestW = restLines.length
        ? Math.max(...restLines.map((l) => textWidth(l, fontSize, true, 0.09)))
        : 0;
      const chipW = Math.min(z.rect.w - 20, ceil4(badgeW + (restLines.length ? 10 + maxRestW + 10 : 6)));
      const chipH = restLines.length > 1 ? 26 : 20;
      return { kind: "stage" as const, badge, badgeW, restLines, chipX, chipY, chipW, chipH };
    }
    const reserve = maxZoneDepth >= 2 ? 62 : 36;
    const lines = zoneHeaderLines(z.title, z.rect.w, reserve);
    const fontSize = lines.length > 1 ? 8 : 9;
    const maxLW = Math.max(...lines.map((l) => textWidth(l, fontSize, true, 0.1)));
    const chipW = Math.min(z.rect.w - 20, ceil4(maxLW + (maxZoneDepth >= 2 ? 42 : 20)));
    const chipH = lines.length > 1 ? 26 : 20;
    return { kind: "zone" as const, lines, chipX, chipY, chipW, chipH };
  };
  const zoneHeaderRects: Rect[] = zoneFrames.map((z) => {
    const meta = buildZoneHeaderMeta(z);
    return {
      x: meta.chipX - 2,
      y: meta.chipY - 2,
      w: meta.chipW + 4,
      h: meta.chipH + 4,
    };
  });

  const isInsideZone = (r: Rect) =>
    zoneFrames.some(
      (z) =>
        r.x >= z.rect.x &&
        r.y >= z.rect.y &&
        r.x + r.w <= z.rect.x + z.rect.w &&
        r.y + r.h <= z.rect.y + z.rect.h,
    );

  // Sort routes so longest/bus labels lock down prime real estate first, then adjacent
  const labelOrder = [...routes].sort((a, b) => {
    const prio = (k: EdgeKind) =>
      k === "self" ? 0 : k === "bus" ? 1 : k === "sameRankAdjacent" ? 2 : 3;
    return prio(a.ce.kind) - prio(b.ce.kind) || b.ce.pillW - a.ce.pillW;
  });

  for (const r of labelOrder) {
    if (!r.shortLabel) continue;
    const mw = r.ce.pillW;
    const mh = r.ce.pillH;

    // Score segments: bus edges strongly prefer their outer highway segment;
    // other edges prefer longest horizontal segment that fits, else longest vertical segment.
    const sortedSegs = r.segments
      .map((seg, segIdx) => {
        const isHoriz = seg.y1 === seg.y2;
        const len = Math.hypot(seg.x2 - seg.x1, seg.y2 - seg.y1);
        const isBusHighway =
          r.ce.kind === "bus" &&
          r.ce.busAxisCoord !== undefined &&
          (busAxis === "y"
            ? seg.y1 === seg.y2 && Math.abs(seg.y1 - r.ce.busAxisCoord) < 1
            : seg.x1 === seg.x2 && Math.abs(seg.x1 - r.ce.busAxisCoord) < 1);
        const isSelfTop = r.ce.kind === "self" && segIdx === 1;
        const fitsHoriz = isHoriz && len >= mw + 16;
        const score =
          (isBusHighway || isSelfTop ? 10000 : 0) +
          (fitsHoriz ? 2000 : isHoriz ? 400 : 800) +
          len;
        return { seg, segIdx, len, isHoriz, score };
      })
      .sort((a, b) => b.score - a.score);

    const fracs = [0.5, 0.44, 0.56, 0.36, 0.64, 0.28, 0.72, 0.2, 0.8];
    const strictCands: { rect: Rect; nearPenalty: number }[] = [];
    const relaxedCands: { rect: Rect; edgeHits: number; nearPenalty: number }[] = [];

    for (const item of sortedSegs) {
      if (item.len < 24) continue;
      const { seg, isHoriz, segIdx } = item;
      const isLastSeg = segIdx === r.segments.length - 1;
      const isSelfBar = r.ce.kind === "self" && segIdx === 1;
      const xShifts = isSelfBar ? [0, -12, 12, -24, 24, -36, 36, -48, 48, -60, 60] : [0];

      for (const rawT of fracs) {
        const t = isLastSeg && rawT > 0.72 ? 0.72 : rawT;
        for (const shift of xShifts) {
          const cx = round4(seg.x1 + (seg.x2 - seg.x1) * t + shift);
          const cy = round4(seg.y1 + (seg.y2 - seg.y1) * t);

          // Place pill centered directly ON the segment line
          const cand: Rect = {
            x: round4(cx - mw / 2),
            y: round4(cy - mh / 2),
            w: mw,
            h: mh,
          };

          if (allNodeRects.some((nr) => rectsOverlap(cand, nr, 10))) continue;
          if (zoneHeaderRects.some((zh) => rectsOverlap(cand, zh, 3))) continue;
          if (placedMasks.some((pm) => rectsOverlap(cand, pm, 6))) continue;

          const nearPenalty = allNodeRects.some((nr) => rectsOverlap(cand, nr, 14)) ? 1 : 0;
          let otherEdgeHits = 0;
          for (const other of routes) {
            if (other === r) continue;
            if (other.segments.some((os) => segIntersectsRect(os, cand, 3))) {
              otherEdgeHits++;
            }
          }
          if (otherEdgeHits === 0 && (!isHoriz || item.len >= mw + 8 || r.ce.kind === "self")) {
            strictCands.push({ rect: cand, nearPenalty });
          } else {
            relaxedCands.push({ rect: cand, edgeHits: otherEdgeHits, nearPenalty });
          }
        }
      }
    }

    let chosen: Rect | undefined;
    let chosenTick: { x1: number; y1: number; x2: number; y2: number } | undefined;
    if (strictCands.length) {
      strictCands.sort((a, b) => a.nearPenalty - b.nearPenalty);
      chosen = strictCands[0].rect;
    }
    // Search perpendicular offsets off the segment midpoint if on-line positions hit another edge
    if (!chosen) {
      for (const item of sortedSegs) {
        if (item.len < 24) continue;
        const { seg, isHoriz } = item;
        const perps = isHoriz
          ? [-14, 14, -20, 20]
          : [-round4(mw / 2 + 8), round4(mw / 2 + 8), -14, 14, -22, 22];
        for (const t of [0.5, 0.4, 0.6, 0.3, 0.7]) {
          const bx = seg.x1 + (seg.x2 - seg.x1) * t;
          const by = seg.y1 + (seg.y2 - seg.y1) * t;
          for (const perp of perps) {
            const cx = round4(isHoriz ? bx : bx + perp);
            const cy = round4(isHoriz ? by + perp : by);
            const cand: Rect = { x: round4(cx - mw / 2), y: round4(cy - mh / 2), w: mw, h: mh };
            if (allNodeRects.some((nr) => rectsOverlap(cand, nr, 8))) continue;
            if (zoneHeaderRects.some((zh) => rectsOverlap(cand, zh, 3))) continue;
            if (placedMasks.some((pm) => rectsOverlap(cand, pm, 5))) continue;
            const hitsOther = routes.some(
              (other) => other !== r && other.segments.some((os) => segIntersectsRect(os, cand, 3)),
            );
            if (hitsOther) continue;
            let tick: { x1: number; y1: number; x2: number; y2: number } | undefined;
            if (!isHoriz && Math.abs(cx - bx) > mw / 2 + 1) {
              const nearX = cx > bx ? cand.x : cand.x + cand.w;
              const tickSeg: Seg = { x1: round4(bx), y1: round4(cy), x2: round4(nearX), y2: round4(cy) };
              const tickBlocked = routes.some(
                (other) =>
                  other !== r &&
                  other.segments.some((os) =>
                    segIntersectsRect(os, {
                      x: Math.min(tickSeg.x1, tickSeg.x2) - 1,
                      y: tickSeg.y1 - 2,
                      w: Math.abs(tickSeg.x2 - tickSeg.x1) + 2,
                      h: 4,
                    }, 1),
                  ),
              );
              if (tickBlocked) continue;
              tick = tickSeg;
            }
            chosen = cand;
            chosenTick = tick;
            break;
          }
          if (chosen) break;
        }
        if (chosen) break;
      }
    }
    if (!chosen && relaxedCands.length) {
      relaxedCands.sort((a, b) => a.edgeHits - b.edgeHits || a.nearPenalty - b.nearPenalty);
      chosen = relaxedCands[0].rect;
    }

    // Guaranteed fallback: search outward around the longest segment midpoint so a label is NEVER dropped
    if (!chosen && sortedSegs.length) {
      const anchorSeg = sortedSegs[0].seg;
      const ax = round4((anchorSeg.x1 + anchorSeg.x2) / 2);
      const ay = round4((anchorSeg.y1 + anchorSeg.y2) / 2);
      const offsets = [0, -14, 14, -26, 26, -38, 38, -52, 52];
      outer: for (const dy of offsets) {
        for (const dx of [0, -24, 24, -48, 48]) {
          const cand: Rect = {
            x: round4(ax + dx - mw / 2),
            y: round4(ay + dy - mh / 2),
            w: mw,
            h: mh,
          };
          if (
            !allNodeRects.some((nr) => rectsOverlap(cand, nr, 4)) &&
            !zoneHeaderRects.some((zh) => rectsOverlap(cand, zh, 2)) &&
            !placedMasks.some((pm) => rectsOverlap(cand, pm, 4))
          ) {
            chosen = cand;
            break outer;
          }
        }
      }
      if (!chosen) {
        chosen = { x: round4(ax - mw / 2), y: round4(ay - mh / 2), w: mw, h: mh };
      }
    }

    if (chosen) {
      placedMasks.push(chosen);
      const inZone = isInsideZone(chosen);
      r.labelBox = {
        ...chosen,
        tx: round4(chosen.x + chosen.w / 2),
        ty: chosen.y + 14.5,
        bg: inZone ? "var(--sc-pill-zone-bg)" : "var(--sc-pill-bg)",
        insideZone: inZone,
        tick: chosenTick,
      };
    }
  }

  // Compute true diagram bounds including nodes, zones, routes, start dots, and label pills
  const allXs = [
    boxMinX,
    boxMaxX,
    ...allPlacedSegs.flatMap((s) => [s.x1, s.x2]),
    ...placedMasks.flatMap((m) => [m.x, m.x + m.w]),
  ];
  const allYs = [
    boxMinY,
    boxMaxY,
    ...allPlacedSegs.flatMap((s) => [s.y1, s.y2]),
    ...placedMasks.flatMap((m) => [m.y, m.y + m.h]),
  ];

  const startPadLeft = dir === "LR" && startCount ? 34 : 0;
  const startPadTop = dir === "TD" && startCount ? 30 : 0;

  const minAllX = Math.min(...allXs) - startPadLeft;
  const minAllY = Math.min(...allYs) - startPadTop;
  const maxAllX = Math.max(...allXs);
  const maxAllY = Math.max(...allYs);

  const shiftX = ceil4(marginX - minAllX);
  const shiftY = ceil4(marginTop - minAllY);

  for (const n of allNodes) {
    n.x += shiftX;
    n.y += shiftY;
    n.cx += shiftX;
    n.cy += shiftY;
  }
  for (const z of zoneFrames) {
    z.rect.x += shiftX;
    z.rect.y += shiftY;
  }
  for (const r of routes) {
    r.pts = r.pts.map((p) => ({ x: p.x + shiftX, y: p.y + shiftY }));
    r.segments = segmentsOf(r.pts);
    const radius = r.ce.kind === "bus" ? 8 + Math.min(8, (r.ce.busTrack ?? 0) * 4) : r.ce.kind === "self" ? 12 : 10;
    r.pathD = formatEdgePath(r.pts, edgeStyle, radius);
    if (r.labelBox) {
      r.labelBox.x += shiftX;
      r.labelBox.y += shiftY;
      r.labelBox.tx += shiftX;
      r.labelBox.ty += shiftY;
      if (r.labelBox.tick) {
        r.labelBox.tick.x1 += shiftX;
        r.labelBox.tick.y1 += shiftY;
        r.labelBox.tick.x2 += shiftX;
        r.labelBox.tick.y2 += shiftY;
      }
    }
  }

  const contentRight = ceil4(maxAllX + shiftX + marginX);
  const contentBottom = ceil4(maxAllY + shiftY + (density === "compact" ? 20 : density === "spacious" ? 36 : 28));
  const svgW = Math.max(density === "compact" ? 560 : 760, contentRight);

  // Wrap legend items across rows if needed so NO legend item is ever dropped
  const legendPadX = 28;
  const legendStartX = 96;
  const legendMaxX = svgW - legendPadX;
  const legendRows: { item: EditorialLegendItem; x: number; row: number; w: number }[] = [];
  let lx = legendStartX;
  let lrow = 0;
  for (const item of section.legend) {
    const lw = ceil4(textWidth(item.label, 10.5, false, 0));
    const itemW = 28 + lw + 22;
    if (lx > legendStartX && lx + itemW > legendMaxX) {
      lx = legendStartX;
      lrow++;
    }
    legendRows.push({ item, x: lx, row: lrow, w: itemW });
    lx += itemW;
  }
  const legendRowCount = section.legend.length ? lrow + 1 : 0;
  const legendHeight = legendRowCount ? 22 + legendRowCount * 26 + 12 : 20;
  const svgH = contentBottom + legendHeight;

  // Render SVG
  const rootId = `${slugPrefix}-${sectionIndex}-svg`;
  const titleId = `${slugPrefix}-${sectionIndex}-title`;
  const descId = `${slugPrefix}-${sectionIndex}-desc`;
  const mPrefix = `${slugPrefix}-${sectionIndex}-`;

  const themeAttr =
    options?.theme === "light" || options?.theme === "dark" ? ` data-theme="${options.theme}"` : "";
  const out: string[] = [];
  out.push(
    `<svg id="${rootId}"${themeAttr} viewBox="0 0 ${svgW} ${svgH}" width="${svgW}" height="${svgH}" style="min-width:min(100%,${svgW}px)" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="${titleId} ${descId}">`,
  );
  out.push(`<title id="${titleId}">${escXml(section.title || "Statechart diagram")}</title>`);
  out.push(
    `<desc id="${descId}">${escXml(section.subtitle || "Orthogonal editorial diagram generated directly from the verified IR.")}</desc>`,
  );
  out.push(`<defs>`);
  out.push(`  <style>${svgThemeStyle(rootId, options?.profile)}</style>`);
  out.push(
    `  <pattern id="${mPrefix}grid" width="20" height="20" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r="0.85" fill="var(--sc-grid)" opacity="0.45"/></pattern>`,
  );
  out.push(
    `  <filter id="${mPrefix}shadow" x="-6%" y="-8%" width="112%" height="122%"><feDropShadow dx="0" dy="1.5" stdDeviation="2.2" flood-color="#000000" flood-opacity="0.10"/></filter>`,
  );
  out.push(
    `  <marker id="${mPrefix}arrow" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-arrow)"/></marker>`,
  );
  out.push(
    `  <marker id="${mPrefix}arrow-back" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-arrow-back)"/></marker>`,
  );
  out.push(
    `  <marker id="${mPrefix}arrow-focal" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-tone-focal-stroke)"/></marker>`,
  );
  out.push(
    `  <marker id="${mPrefix}arrow-link" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-tone-link-stroke)"/></marker>`,
  );
  out.push(
    `  <marker id="${mPrefix}arrow-warn" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-tone-warn-stroke)"/></marker>`,
  );
  for (let bi = 0; bi < 6; bi++) {
    out.push(
      `  <marker id="${mPrefix}arrow-bus-${bi}" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-bus-${bi})"/></marker>`,
    );
  }
  for (let ni = 0; ni < allNodes.length; ni++) {
    const n = allNodes[ni];
    out.push(
      `  <clipPath id="${mPrefix}clip-${ni}"><rect x="${n.x}" y="${n.y}" width="${n.w}" height="${n.h}" rx="10"/></clipPath>`,
    );
  }
  out.push(`</defs>`);

  // Paper background + subtle dot grid
  out.push(
    `<rect class="svg-paper" width="100%" height="100%" rx="10" fill="var(--sc-paper)" stroke="var(--sc-paper-border)" stroke-width="1"/>`,
  );
  out.push(`<rect width="${svgW}" height="${contentBottom}" fill="url(#${mPrefix}grid)"/>`);

  // Zone frames (outermost containers first, nested C4 sub-boundaries inside)
  for (const z of zoneFrames) {
    const zDash = z.depth === 0 ? "6,4" : z.depth === 1 ? "4,3" : "2,2";
    const zSw = z.depth === 0 ? "1.25" : "1.05";
    out.push(
      `<g class="zone-frame" data-depth="${z.depth}"><rect x="${z.rect.x}" y="${z.rect.y}" width="${z.rect.w}" height="${z.rect.h}" rx="12" fill="var(--sc-zone-fill)" stroke="var(--sc-zone-stroke)" stroke-width="${zSw}" stroke-dasharray="${zDash}"/></g>`,
    );
  }

  // Start dots
  for (const n of allNodes) {
    if (!n.start) continue;
    const pt = portCoord.get(`start:${n.id}`);
    if (dir === "LR") {
      const sy = pt ? pt.y + shiftY : n.cy;
      const tx = pt ? pt.x + shiftX : n.x;
      const sx = n.x - 28;
      out.push(
        `<line x1="${sx + 6}" y1="${sy}" x2="${tx - 1}" y2="${sy}" stroke="var(--sc-arrow)" stroke-width="1.5" marker-end="url(#${mPrefix}arrow)"/>`,
      );
      out.push(`<circle cx="${sx}" cy="${sy}" r="8.5" fill="var(--sc-start-ring)"/>`);
      out.push(`<circle cx="${sx}" cy="${sy}" r="5" fill="var(--sc-start)"/>`);
    } else {
      const sx = pt ? pt.x + shiftX : n.cx;
      const ty = pt ? pt.y + shiftY : n.y;
      const sy = n.y - 24;
      out.push(
        `<line x1="${sx}" y1="${sy + 6}" x2="${sx}" y2="${ty - 1}" stroke="var(--sc-arrow)" stroke-width="1.5" marker-end="url(#${mPrefix}arrow)"/>`,
      );
      out.push(`<circle cx="${sx}" cy="${sy}" r="8.5" fill="var(--sc-start-ring)"/>`);
      out.push(`<circle cx="${sx}" cy="${sy}" r="5" fill="var(--sc-start)"/>`);
    }
  }

  // Connectors with crossing halos, origin anchors, and mid-highway chevrons on long edges
  const distPointToSeg = (px: number, py: number, s: Seg): number => {
    const dx = s.x2 - s.x1;
    const dy = s.y2 - s.y1;
    const len2 = dx * dx + dy * dy;
    if (len2 === 0) return Math.hypot(px - s.x1, py - s.y1);
    const t = Math.max(0, Math.min(1, ((px - s.x1) * dx + (py - s.y1) * dy) / len2));
    return Math.hypot(px - (s.x1 + t * dx), py - (s.y1 + t * dy));
  };
  const edgeDrawPrio = (r: EdgeRoute) => {
    const tone = r.edge.tone ?? "muted";
    if (tone === "link" || tone === "focal" || tone === "warn" || r.edge.thick) return 2;
    if (r.ce.busColorIdx !== undefined) return 1;
    return 0;
  };
  const drawRoutes = [...routes].sort((a, b) => edgeDrawPrio(a) - edgeDrawPrio(b) || a.ce.idx - b.ce.idx);
  for (const r of drawRoutes) {
    const tone = r.edge.tone ?? "muted";
    const isBackEdge = r.ce.v.rank < r.ce.u.rank && tone === "muted";
    const useBusHue = r.ce.busColorIdx !== undefined && tone === "muted";
    const stroke =
      tone === "focal"
        ? "var(--sc-tone-focal-stroke)"
        : tone === "link"
          ? "var(--sc-tone-link-stroke)"
          : tone === "warn"
            ? "var(--sc-tone-warn-stroke)"
            : useBusHue
              ? `var(--sc-bus-${r.ce.busColorIdx})`
              : isBackEdge
                ? "var(--sc-edge-back)"
                : "var(--sc-edge)";
    const marker =
      tone === "focal"
        ? `${mPrefix}arrow-focal`
        : tone === "link"
          ? `${mPrefix}arrow-link`
          : tone === "warn"
            ? `${mPrefix}arrow-warn`
            : useBusHue
              ? `${mPrefix}arrow-bus-${r.ce.busColorIdx}`
              : isBackEdge
                ? `${mPrefix}arrow-back`
                : `${mPrefix}arrow`;
    const sw = r.edge.thick
      ? "2.2"
      : r.ce.isLongEdge
        ? isBackEdge || r.edge.dashed
          ? "1.55"
          : "1.75"
        : tone === "focal"
          ? "1.7"
          : isBackEdge
            ? "1.35"
            : "1.5";
    const dash = r.edge.dotted
      ? ` stroke-dasharray="3,3"`
      : r.edge.dashed
        ? r.ce.isLongEdge
          ? ` stroke-dasharray="7,4"`
          : ` stroke-dasharray="6,4"`
        : isBackEdge
          ? r.ce.isLongEdge
            ? ` stroke-dasharray="7,4"`
            : ` stroke-dasharray="5,3.5"`
          : "";
    const rulesAttr = r.edge.rules?.length ? ` data-rules="${escXml(r.edge.rules.join(","))}"` : "";
    const edgeBadgesAttr = r.badgeList.length ? ` data-badges="${escXml(r.badgeList.join(","))}"` : "";
    const tip = r.edge.label ? `<title>${escXml(r.edge.label)}</title>` : "";
    const haloW = (Number(sw) + (r.ce.isLongEdge ? 5.5 : 4.5)).toFixed(1);
    const backCls = isBackEdge ? " edge-back" : "";
    const longCls = r.ce.isLongEdge ? " edge-long" : "";

    let originSvg = "";
    let chevronSvg = "";
    if (r.ce.isLongEdge && r.pts.length) {
      const p0 = r.pts[0];
      originSvg = `<circle class="edge-origin" cx="${p0.x}" cy="${p0.y}" r="3.2" fill="${stroke}" stroke="var(--sc-paper)" stroke-width="1.3"/>`;
      for (const seg of r.segments) {
        const len = Math.hypot(seg.x2 - seg.x1, seg.y2 - seg.y1);
        if (len < 750) continue;
        const ux = (seg.x2 - seg.x1) / len;
        const uy = (seg.y2 - seg.y1) / len;
        const nx = -uy;
        const ny = ux;
        for (const t of [0.22, 0.78]) {
          const px = round4(seg.x1 + ux * len * t);
          const py = round4(seg.y1 + uy * len * t);
          if (
            r.labelBox &&
            px >= r.labelBox.x - 24 &&
            px <= r.labelBox.x + r.labelBox.w + 24 &&
            py >= r.labelBox.y - 24 &&
            py <= r.labelBox.y + r.labelBox.h + 24
          ) {
            continue;
          }
          const nearOther = routes.some(
            (other) => other !== r && other.segments.some((os) => distPointToSeg(px, py, os) < 14),
          );
          if (nearOther) continue;
          const tipPt = `${round4(px + ux * 3)},${round4(py + uy * 3)}`;
          const w1 = `${round4(px - ux * 2.5 + nx * 3.5)},${round4(py - uy * 2.5 + ny * 3.5)}`;
          const w2 = `${round4(px - ux * 2.5 - nx * 3.5)},${round4(py - uy * 2.5 - ny * 3.5)}`;
          chevronSvg += `<polyline class="edge-mid-chevron" points="${w1} ${tipPt} ${w2}" fill="none" stroke="${stroke}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>`;
        }
      }
    }

    out.push(
      `<g class="edge ${TONES[tone].cssClass}${backCls}${longCls}" data-from="${escXml(r.edge.from)}" data-to="${escXml(r.edge.to)}"${rulesAttr}${edgeBadgesAttr}>${tip}<path d="${r.pathD}" fill="none" stroke="var(--sc-paper)" stroke-width="${haloW}" stroke-linecap="round"/><path d="${r.pathD}" class="edge-stroke" fill="none" stroke="${stroke}" stroke-width="${sw}" stroke-linecap="round"${dash} marker-end="url(#${marker})"/>${originSvg}${chevronSvg}</g>`,
    );
  }

  // Opaque stage & zone header chips rendered above edge strokes so wires never slice through header labels
  for (const z of zoneFrames) {
    const meta = buildZoneHeaderMeta(z);
    const parts: string[] = [
      `<g class="zone-header" data-depth="${z.depth}">`,
      `<rect x="${meta.chipX}" y="${meta.chipY}" width="${meta.chipW}" height="${meta.chipH}" rx="6" fill="var(--sc-paper)" stroke="var(--sc-zone-stroke)" stroke-width="0.85"/>`,
    ];
    if (meta.kind === "stage") {
      parts.push(
        `<rect x="${meta.chipX + 3}" y="${meta.chipY + 3}" width="${meta.badgeW}" height="${meta.chipH - 6}" rx="4" fill="var(--sc-pill-zone-bg)"/>`,
        `<text x="${meta.chipX + 3 + round4(meta.badgeW / 2)}" y="${meta.chipY + round4(meta.chipH / 2)}" fill="var(--sc-ink)" font-size="8.5" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central" letter-spacing="0.06em">${escXml(meta.badge)}</text>`,
      );
      const restX = meta.chipX + meta.badgeW + 10;
      if (meta.restLines.length === 1) {
        parts.push(
          `<text x="${restX}" y="${meta.chipY + round4(meta.chipH / 2)}" fill="var(--sc-muted)" font-size="8.5" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.09em">${escXml(meta.restLines[0])}</text>`,
        );
      } else if (meta.restLines.length > 1) {
        parts.push(
          `<text x="${restX}" y="${meta.chipY + 8}" fill="var(--sc-muted)" font-size="8" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.08em">${escXml(meta.restLines[0])}</text>`,
          `<text x="${restX}" y="${meta.chipY + 18}" fill="var(--sc-muted)" font-size="8" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.08em">${escXml(meta.restLines[1])}</text>`,
        );
      }
    } else {
      if (maxZoneDepth >= 2) {
        parts.push(
          `<rect x="${meta.chipX + 4}" y="${meta.chipY + 3}" width="22" height="14" rx="4" fill="var(--sc-pill-bg)" stroke="var(--sc-zone-stroke)" stroke-width="0.9"/>`,
          `<text x="${meta.chipX + 15}" y="${meta.chipY + 10}" fill="var(--sc-muted)" font-size="8" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central">L${z.depth + 1}</text>`,
        );
      }
      const titleX = meta.chipX + (maxZoneDepth >= 2 ? 32 : 9);
      if (meta.lines.length > 1) {
        parts.push(
          `<text x="${titleX}" y="${meta.chipY + 8}" fill="var(--sc-muted)" font-size="8" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.08em">${escXml(meta.lines[0])}</text>`,
          `<text x="${titleX}" y="${meta.chipY + 18}" fill="var(--sc-muted)" font-size="8" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.08em">${escXml(meta.lines[1])}</text>`,
        );
      } else {
        parts.push(
          `<text x="${titleX}" y="${meta.chipY + round4(meta.chipH / 2)}" fill="var(--sc-muted)" font-size="9" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.09em">${escXml(meta.lines[0])}</text>`,
        );
      }
    }
    parts.push(`</g>`);
    out.push(parts.join(""));
  }

  // Edge label pills (with inline crimson rule chips or vector flow chevrons on long edges)
  for (const r of routes) {
    if (!r.shortLabel || !r.labelBox) continue;
    const lb = r.labelBox;
    const tone = r.edge.tone ?? "muted";
    const isBackEdge = r.ce.v.rank < r.ce.u.rank && tone === "muted";
    const useBusHue = r.ce.isLongEdge && r.ce.busColorIdx !== undefined && tone === "muted";
    const pillStroke =
      tone === "focal"
        ? "var(--sc-tone-focal-tag)"
        : tone === "link"
          ? "var(--sc-tone-link-tag)"
          : tone === "warn"
            ? "var(--sc-tone-warn-tag)"
            : useBusHue
              ? `var(--sc-bus-${r.ce.busColorIdx})`
              : "var(--sc-pill-border)";
    const pillSw = useBusHue ? "1.2" : "1";
    const pillDash = (r.edge.dashed || isBackEdge) && tone === "muted" && !useBusHue ? ` stroke-dasharray="3.5,2.5"` : "";
    const textFill =
      tone === "focal"
        ? "var(--sc-tone-focal-text)"
        : tone === "link"
          ? "var(--sc-tone-link-text)"
          : tone === "warn"
            ? "var(--sc-tone-warn-text)"
            : "var(--sc-pill-text)";
    const fontWeight = tone === "link" || tone === "focal" ? "600" : "500";
    const labelRulesAttr = r.edge.rules?.length ? ` data-rules="${escXml(r.edge.rules.join(","))}"` : "";
    const labelBadgesAttr = r.badgeList.length ? ` data-badges="${escXml(r.badgeList.join(","))}"` : "";
    const tickSvg = lb.tick
      ? `<line x1="${lb.tick.x1}" y1="${lb.tick.y1}" x2="${lb.tick.x2}" y2="${lb.tick.y2}" stroke="${pillStroke}" stroke-width="1" opacity="0.65"${pillDash}/>`
      : "";
    const parts: string[] = [
      `<g class="edge-label" data-from="${escXml(r.edge.from)}" data-to="${escXml(r.edge.to)}"${labelRulesAttr}${labelBadgesAttr}>`,
      `<rect class="pill-bg" x="${lb.x}" y="${lb.y}" width="${lb.w}" height="${lb.h}" rx="${lb.h > 24 ? 9 : 11}" fill="${lb.bg}" stroke="${pillStroke}" stroke-width="${pillSw}"${pillDash}/>`,
      tickSvg,
    ];
    if (r.badgeList.length) {
      let cx = lb.x + 8;
      for (const b of r.badgeList) {
        const bw = Math.max(20, ceil4(textWidth(b, 7.5, true, 0.06) + 9));
        const by = lb.y + 4;
        parts.push(
          `<rect class="edge-badge-bg" x="${cx}" y="${by}" width="${bw}" height="14" rx="4" fill="var(--sc-badge-fill)" stroke="var(--sc-badge-stroke)" stroke-width="0.9"/>`,
        );
        parts.push(
          `<text class="edge-badge-text" x="${cx + round4(bw / 2)}" y="${by + 7}" fill="var(--sc-badge-text)" font-size="7.5" font-weight="600" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central" letter-spacing="0.04em">${escXml(b)}</text>`,
        );
        cx += bw + 3;
      }
      if (r.labelText) {
        const textX = cx + 3;
        parts.push(
          `<text class="edge-label-text" x="${textX}" y="${lb.y + 11}" fill="${textFill}" font-size="10.5" font-weight="${fontWeight}" font-family="${FONT_SANS}" text-anchor="start" dominant-baseline="central">${escXml(r.labelText)}</text>`,
        );
      }
    } else if (r.pillLines && r.pillLines.length > 1) {
      parts.push(
        `<text class="edge-label-text" x="${lb.tx}" y="${lb.y + 9.5}" fill="${textFill}" font-size="10" font-weight="${fontWeight}" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(r.pillLines[0])}</text>`,
        `<text class="edge-label-text" x="${lb.tx}" y="${lb.y + 20.5}" fill="${textFill}" font-size="10" font-weight="${fontWeight}" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(r.pillLines[1])}</text>`,
      );
    } else if (r.ce.isLongEdge) {
      const pillDir =
        r.ce.longDir ??
        (dir === "LR"
          ? r.ce.v.rank >= r.ce.u.rank
            ? "right"
            : "left"
          : r.ce.v.rank >= r.ce.u.rank
            ? "down"
            : "up");
      const chevronOnRight = pillDir === "right" || pillDir === "down";
      const textX = lb.tx + (chevronOnRight ? -5 : 5);
      const cx = chevronOnRight ? lb.x + lb.w - 10 : lb.x + 10;
      const cy = lb.y + 11;
      const dirPts =
        pillDir === "right"
          ? `${cx - 2},${cy - 3} ${cx + 2},${cy} ${cx - 2},${cy + 3}`
          : pillDir === "left"
            ? `${cx + 2},${cy - 3} ${cx - 2},${cy} ${cx + 2},${cy + 3}`
            : pillDir === "down"
              ? `${cx - 3},${cy - 2} ${cx},${cy + 2} ${cx + 3},${cy - 2}`
              : `${cx - 3},${cy + 2} ${cx},${cy - 2} ${cx + 3},${cy + 2}`;
      const dirColor =
        tone === "focal"
          ? "var(--sc-tone-focal-stroke)"
          : tone === "link"
            ? "var(--sc-tone-link-stroke)"
            : tone === "warn"
              ? "var(--sc-tone-warn-stroke)"
              : useBusHue
                ? `var(--sc-bus-${r.ce.busColorIdx})`
                : "var(--sc-muted)";
      parts.push(
        `<text class="edge-label-text" x="${textX}" y="${cy}" fill="${textFill}" font-size="10.5" font-weight="${fontWeight}" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(r.labelText ?? r.shortLabel)}</text>`,
        `<polyline class="pill-dir" points="${dirPts}" fill="none" stroke="${dirColor}" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round"/>`,
      );
    } else {
      parts.push(
        `<text class="edge-label-text" x="${lb.tx}" y="${lb.y + 11}" fill="${textFill}" font-size="10.5" font-weight="${fontWeight}" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(r.labelText ?? r.shortLabel)}</text>`,
      );
    }
    parts.push(`</g>`);
    out.push(parts.join(""));
  }

  // Nodes
  for (let ni = 0; ni < allNodes.length; ni++) {
    const n = allNodes[ni];
    const tone = n.tone ?? "default";
    const p = resolveNodePalette(n);
    const shape = n.shape ?? "box";
    const dash = n.dotted ? ` stroke-dasharray="3,3"` : n.dashed || shape === "external" ? ` stroke-dasharray="5,3.5"` : "";
    const sw = tone === "focal" || tone === "warn" || tone === "link" ? "1.8" : "1.2";
    const rulesAttr = n.rules?.length ? ` data-rules="${escXml(n.rules.join(","))}"` : "";
    const badgesAttr = n.badges?.length ? ` data-badges="${escXml(n.badges.join(","))}"` : "";
    const isHealthyPhase =
      Boolean(n.phaseColor) &&
      (n.tone === undefined || n.tone === "default" || n.tone === "muted");
    const boxAttrs = `data-x="${n.x}" data-y="${n.y}" data-w="${n.w}" data-h="${n.h}"`;

    out.push(
      `<g class="node ${p.cssClass}" data-id="${escXml(n.id)}" data-shape="${escXml(shape)}"${rulesAttr}${badgesAttr}>`,
    );
    if (n.detail || n.label) {
      out.push(`  <title>${escXml(n.detail ? `${n.label} — ${n.detail}` : n.label)}</title>`);
    }

    if (shape === "database") {
      const ry = 8.5;
      const topY = n.y + ry;
      const botY = n.y + n.h - ry;
      const dBody = `M ${n.x} ${topY} A ${round4(n.w / 2)} ${ry} 0 0 1 ${n.x + n.w} ${topY} L ${n.x + n.w} ${botY} A ${round4(n.w / 2)} ${ry} 0 0 1 ${n.x} ${botY} Z`;
      out.push(
        `  <path class="node-bg" ${boxAttrs} d="${dBody}" fill="${p.fill}" stroke="${p.stroke}" stroke-width="${sw}"${dash} filter="url(#${mPrefix}shadow)"/>`,
        `  <path d="M ${n.x} ${topY} A ${round4(n.w / 2)} ${ry} 0 0 0 ${n.x + n.w} ${topY}" fill="none" stroke="${p.stroke}" stroke-width="${sw}" stroke-opacity="0.72"/>`,
      );
    } else if (shape === "queue") {
      const rx = 8;
      const leftX = n.x + rx;
      const rightX = n.x + n.w - rx;
      const dQueue = `M ${leftX} ${n.y} L ${rightX} ${n.y} A ${rx} ${round4(n.h / 2)} 0 0 1 ${rightX} ${n.y + n.h} L ${leftX} ${n.y + n.h} A ${rx} ${round4(n.h / 2)} 0 0 1 ${leftX} ${n.y} Z`;
      out.push(
        `  <path class="node-bg" ${boxAttrs} d="${dQueue}" fill="${p.fill}" stroke="${p.stroke}" stroke-width="${sw}"${dash} filter="url(#${mPrefix}shadow)"/>`,
        `  <ellipse cx="${rightX}" cy="${n.cy}" rx="${rx}" ry="${round4(n.h / 2)}" fill="${p.pillFill}" stroke="${p.stroke}" stroke-width="${sw}" stroke-opacity="0.82"/>`,
      );
    } else if (shape === "diamond") {
      const pts = `${n.cx},${n.y} ${n.x + n.w},${n.cy} ${n.cx},${n.y + n.h} ${n.x},${n.cy}`;
      out.push(
        `  <polygon class="node-bg" ${boxAttrs} points="${pts}" fill="${p.fill}" stroke="${p.stroke}" stroke-width="${sw}" stroke-linejoin="round"${dash} filter="url(#${mPrefix}shadow)"/>`,
      );
    } else if (shape === "hexagon") {
      const cut = 14;
      const pts = `${n.x + cut},${n.y} ${n.x + n.w - cut},${n.y} ${n.x + n.w},${n.cy} ${n.x + n.w - cut},${n.y + n.h} ${n.x + cut},${n.y + n.h} ${n.x},${n.cy}`;
      out.push(
        `  <polygon class="node-bg" ${boxAttrs} points="${pts}" fill="${p.fill}" stroke="${p.stroke}" stroke-width="${sw}" stroke-linejoin="round"${dash} filter="url(#${mPrefix}shadow)"/>`,
      );
    } else {
      const rx = shape === "circle" ? round4(Math.min(34, n.h / 2)) : 10;
      out.push(
        `  <rect class="node-bg" x="${n.x}" y="${n.y}" width="${n.w}" height="${n.h}" rx="${rx}" fill="${p.fill}" stroke="${p.stroke}" stroke-width="${sw}"${dash} filter="url(#${mPrefix}shadow)"/>`,
      );
      if (shape === "subroutine") {
        out.push(
          `  <line x1="${n.x + 11}" y1="${n.y + 4}" x2="${n.x + 11}" y2="${n.y + n.h - 4}" stroke="${p.stroke}" stroke-width="1.15" stroke-opacity="0.72"/>`,
          `  <line x1="${n.x + n.w - 11}" y1="${n.y + 4}" x2="${n.x + n.w - 11}" y2="${n.y + n.h - 4}" stroke="${p.stroke}" stroke-width="1.15" stroke-opacity="0.72"/>`,
        );
      } else if (shape === "box" || shape === "person") {
        out.push(
          `  <rect x="${n.x}" y="${n.y}" width="4.5" height="${n.h}" fill="${p.accent}" clip-path="url(#${mPrefix}clip-${ni})"/>`,
        );
      } else if (shape === "external" && !n.end) {
        out.push(
          `  <text x="${n.x + n.w - 12}" y="${n.y + 14}" fill="${p.subText}" font-size="10.5" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central">↗</text>`,
        );
      }
    }

    let tagStartX = n.x + (shape === "hexagon" || shape === "subroutine" || shape === "circle" ? 18 : 11);
    if (shape === "person") {
      const px = n.x + 17;
      const py = n.y + 11;
      out.push(
        `  <circle cx="${px}" cy="${py}" r="3.4" fill="none" stroke="${p.stroke}" stroke-width="1.25"/>`,
        `  <path d="M ${px - 5.5} ${py + 8.5} Q ${px} ${py + 3.5} ${px + 5.5} ${py + 8.5}" fill="none" stroke="${p.stroke}" stroke-width="1.25" stroke-linecap="round"/>`,
      );
      tagStartX = n.x + 28;
    }

    if (n.tag && shape !== "diamond") {
      const tw = ceil4(textWidth(n.tag, 7.5, true, 0.08) + 12);
      out.push(
        `  <rect x="${tagStartX}" y="${n.y + 7}" width="${tw}" height="14" rx="4" fill="var(--sc-tag-bg)" stroke="${p.tagStroke}" stroke-width="0.9"/>`,
      );
      out.push(
        `  <text x="${tagStartX + round4(tw / 2)}" y="${n.y + 14}" fill="${p.text}" font-size="7.5" font-weight="600" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central" letter-spacing="0.08em">${escXml(n.tag)}</text>`,
      );
    }

    if (n.badges?.length) {
      let rxCursor =
        n.x +
        n.w -
        (shape === "hexagon" || shape === "queue" || shape === "subroutine" ? 18 : shape === "diamond" ? 26 : 9) -
        (n.end ? 22 : 0);
      const badgeY = shape === "database" ? n.y + 17 : shape === "diamond" ? n.y + 16 : n.y + 7;
      for (let bi = n.badges.length - 1; bi >= 0; bi--) {
        const badge = n.badges[bi];
        const isRuleBadge = /^R\d+$/i.test(badge);
        const bw = Math.max(22, ceil4(textWidth(badge, 7.5, true, 0.06) + 10));
        const bx = shape === "diamond" ? round4(n.cx - bw / 2) : rxCursor - bw;
        const bStroke = isRuleBadge ? "var(--sc-badge-stroke)" : p.tagStroke;
        const bFill = isRuleBadge ? "var(--sc-badge-fill)" : "var(--sc-badge-neutral-fill)";
        const bText = isRuleBadge ? "var(--sc-badge-text)" : p.text;
        out.push(
          `  <rect x="${bx}" y="${badgeY}" width="${bw}" height="14" rx="4" fill="${bFill}" stroke="${bStroke}" stroke-width="0.9"/>`,
        );
        out.push(
          `  <text x="${bx + round4(bw / 2)}" y="${badgeY + 7}" fill="${bText}" font-size="7.5" font-family="${FONT_MONO}" font-weight="600" text-anchor="middle" dominant-baseline="central" letter-spacing="0.06em">${escXml(badge)}</text>`,
        );
        rxCursor = bx - 4;
      }
    }

    if (n.end) {
      const ex = n.x + n.w - (shape === "queue" || shape === "circle" ? 18 : 15);
      const ey = shape === "database" ? n.y + 22 : n.y + 14;
      out.push(
        `  <circle cx="${ex}" cy="${ey}" r="6.5" fill="none" stroke="${p.stroke}" stroke-width="1.2"/>`,
      );
      out.push(`  <circle cx="${ex}" cy="${ey}" r="3.5" fill="${p.stroke}"/>`);
    }

    const topPad = shape === "database" ? 18 : shape === "person" ? 26 : n.tag || n.badges?.length ? 28 : 10;
    const bodyTop = n.y + topPad;
    const totalTextH =
      n.titleLines.length * 17 +
      (n.subLines.length ? n.subLines.length * 14 + (isHealthyPhase ? 8 : 3) : 0);
    const availH = n.y + n.h - bodyTop - (shape === "database" ? 12 : 6);
    let ty = bodyTop + Math.max(11, Math.round((availH - totalTextH) / 2) + 12);
    const textCenterX = shape === "queue" ? n.cx - 4 : shape === "box" || shape === "person" ? n.cx + 2 : n.cx;

    for (const line of n.titleLines) {
      out.push(
        `  <text x="${textCenterX}" y="${ty}" fill="var(--sc-ink)" font-size="13" font-weight="600" font-family="${FONT_SANS}" text-anchor="middle">${escXml(line)}</text>`,
      );
      ty += 17;
    }
    if (n.subLines.length) {
      if (isHealthyPhase && n.subLines.length === 1) {
        const sline = n.subLines[0];
        const pw = Math.max(44, ceil4(textWidth(sline, 9.5, false, 0.02) + 18));
        const px = round4(textCenterX - pw / 2);
        const py = ty - 9;
        out.push(
          `  <rect class="phase-pill" x="${px}" y="${py}" width="${pw}" height="17" rx="8.5" fill="${p.pillFill}"/>`,
        );
        out.push(
          `  <text x="${textCenterX}" y="${py + 8.5}" fill="${p.subText}" font-size="9.5" font-weight="600" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(sline)}</text>`,
        );
      } else {
        ty += 2;
        for (const sline of n.subLines) {
          out.push(
            `  <text x="${textCenterX}" y="${ty}" fill="${p.subText}" font-size="10" font-weight="500" font-family="${FONT_SANS}" text-anchor="middle">${escXml(sline)}</text>`,
          );
          ty += 14;
        }
      }
    }
    out.push(`</g>`);
  }

  // Bottom footer legend strip (wrapping cleanly, never dropping items)
  if (legendRows.length) {
    const ly = contentBottom;
    out.push(
      `<line x1="20" y1="${ly}" x2="${svgW - 20}" y2="${ly}" stroke="var(--sc-paper-border)" stroke-width="1"/>`,
    );
    out.push(
      `<text x="28" y="${ly + 24}" fill="var(--sc-soft)" font-size="9" font-weight="600" font-family="${FONT_MONO}" letter-spacing="0.14em" dominant-baseline="central">LEGEND</text>`,
    );
    for (const entry of legendRows) {
      const { item, x, row } = entry;
      const ry = ly + 17 + row * 26;
      const p = resolveLegendPalette(item);
      if (item.kind === "start") {
        out.push(`<circle cx="${x + 11}" cy="${ry + 7}" r="7" fill="var(--sc-start-ring)"/>`);
        out.push(`<circle cx="${x + 11}" cy="${ry + 7}" r="4" fill="var(--sc-start)"/>`);
        out.push(
          `<text x="${x + 26}" y="${ry + 7}" fill="var(--sc-pill-text)" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(item.label)}</text>`,
        );
      } else if (item.kind === "end") {
        out.push(`<circle cx="${x + 11}" cy="${ry + 7}" r="6.5" fill="none" stroke="var(--sc-ink)" stroke-width="1.2"/>`);
        out.push(`<circle cx="${x + 11}" cy="${ry + 7}" r="3.5" fill="var(--sc-ink)"/>`);
        out.push(
          `<text x="${x + 26}" y="${ry + 7}" fill="var(--sc-pill-text)" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(item.label)}</text>`,
        );
      } else if (item.kind === "edge") {
        const stroke =
          item.tone === "focal"
            ? "var(--sc-tone-focal-stroke)"
            : item.tone === "link"
              ? "var(--sc-tone-link-stroke)"
              : item.tone === "warn"
                ? "var(--sc-tone-warn-stroke)"
                : "var(--sc-edge)";
        const marker =
          item.tone === "focal"
            ? `${mPrefix}arrow-focal`
            : item.tone === "link"
              ? `${mPrefix}arrow-link`
              : item.tone === "warn"
                ? `${mPrefix}arrow-warn`
                : `${mPrefix}arrow`;
        const dash = item.dotted ? ` stroke-dasharray="3,3"` : item.dashed ? ` stroke-dasharray="5,4"` : "";
        out.push(
          `<line x1="${x}" y1="${ry + 7}" x2="${x + 20}" y2="${ry + 7}" stroke="${stroke}" stroke-width="${item.thick ? "2.2" : "1.5"}"${dash} marker-end="url(#${marker})"/>`,
        );
        out.push(
          `<text x="${x + 28}" y="${ry + 7}" fill="${p.subText}" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(item.label)}</text>`,
        );
      } else {
        const dash = item.dotted ? ` stroke-dasharray="3,3"` : item.dashed ? ` stroke-dasharray="5,4"` : "";
        out.push(
          `<rect x="${x}" y="${ry}" width="22" height="14" rx="4" fill="${p.fill}" stroke="${p.stroke}" stroke-width="1.4"${dash}/>`,
        );
        out.push(
          `<text x="${x + 28}" y="${ry + 7}" fill="var(--sc-pill-text)" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(item.label)}</text>`,
        );
      }
    }
  }

  out.push(`</svg>`);
  return { svg: out.join("\n"), width: svgW, height: svgH };
}

/**
 * Render one or more sections as a standalone XML SVG document.
 * Stacks multiple regions vertically with a shared outer frame when >1 section is present.
 */
export function renderEditorialSvg(
  sections: EditorialSection[],
  slugPrefix = "statechart",
  options?: RenderOptions,
): { svg: string; width: number; height: number } {
  const { theme, profile: resolvedProfile, density, layout, edgeStyle } = resolveRenderOptions(options);
  const resolvedOpts = { theme, profile: resolvedProfile, density, layout, edgeStyle };
  const built = sections.map((sec, idx) => ({
    sec,
    ...buildSectionSvg(sec, idx, slugPrefix, resolvedOpts),
  }));

  if (built.length === 1) {
    return {
      svg: `<?xml version="1.0" encoding="UTF-8"?>\n${built[0].svg}`,
      width: built[0].width,
      height: built[0].height,
    };
  }

  const maxW = Math.max(760, ...built.map((b) => b.width));
  const gap = 24;
  const headerH = 28;
  let y = 0;
  const parts: string[] = [];
  for (const b of built) {
    if (b.sec.title) {
      parts.push(
        `<text x="4" y="${y + 18}" fill="#0f172a" font-size="13" font-weight="600" font-family="${FONT_SANS}">${escXml(b.sec.title)}</text>`,
      );
      y += headerH;
    }
    parts.push(`<g transform="translate(0,${y})">${b.svg}</g>`);
    y += b.height + gap;
  }
  const totalH = Math.max(120, y - gap);
  const svg = [
    `<?xml version="1.0" encoding="UTF-8"?>`,
    `<svg viewBox="0 0 ${maxW} ${totalH}" width="${maxW}" height="${totalH}" xmlns="http://www.w3.org/2000/svg">`,
    ...parts,
    `</svg>`,
  ].join("\n");
  return { svg, width: maxW, height: totalH };
}

export type HtmlDiagramBlock = {
  title: string;
  meta: string;
  svg: string;
};

export type HtmlShellPage = {
  title: string;
  eyebrow: string;
  subtitle: string;
  metrics: EditorialMetric[];
  blocks: HtmlDiagramBlock[];
  cardsHeading?: string;
  cardsMeta?: string;
  cards?: EditorialCard[];
  ledgerHeading?: string;
  ledgerMeta?: string;
  ledger?: EditorialLedgerEntry[];
  notesHeading?: string;
  notes?: string[];
  tableHeading?: string;
  tableHeaders?: string[];
  tableRows?: string[][];
  footerLeft: string;
  footerRight: string;
};

export function renderHtmlShell(page: HtmlShellPage, options?: RenderOptions): string {
  const { theme: themeMode, profile: resolvedProfile } = resolveRenderOptions(options);
  const htmlThemeAttr = themeMode === "light" || themeMode === "dark" ? ` data-theme="${themeMode}"` : "";
  const themeLabel = `Theme: ${themeMode[0].toUpperCase()}${themeMode.slice(1)}`;
  const profileHtmlCss = themeProfileHtmlCss(resolvedProfile);

  const cardGridClass =
    (page.cards?.length ?? 0) >= 3
      ? "cards-asymmetric"
      : (page.cards?.length ?? 0) === 2
        ? "cards-two"
        : "cards-one";

  return `<!doctype html>
<html lang="en"${htmlThemeAttr}>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>${escXml(page.title)}</title>
  <style>
    *, *::before, *::after { box-sizing: border-box; margin: 0; padding: 0; }
    :root {
      color-scheme: light dark;
      --color-paper:       #f8fafc;
      --color-paper-2:     #f1f5f9;
      --color-card:        #ffffff;
      --color-ink:         #0f172a;
      --color-muted:       #475569;
      --color-soft:        #64748b;
      --color-rule:        #e2e8f0;
      --color-accent:      #dc2626;
      --color-accent-tint: #fef2f2;
      --color-link:        #2563eb;
      --font-sans:         ${FONT_SANS};
      --font-serif:        'Instrument Serif', 'Georgia', serif;
      --font-mono:         ${FONT_MONO};
    }
    :root[data-theme="light"] {
      color-scheme: light;
    }
    @media (prefers-color-scheme: dark) {
      :root:not([data-theme="light"]) {
        --color-paper:       #0b1120;
        --color-paper-2:     #1e293b;
        --color-card:        #0f172a;
        --color-ink:         #f1f5f9;
        --color-muted:       #94a3b8;
        --color-soft:        #94a3b8;
        --color-rule:        #1e293b;
        --color-accent:      #f87171;
        --color-accent-tint: #351419;
        --color-link:        #60a5fa;
      }
    }
    :root[data-theme="dark"] {
      color-scheme: dark;
      --color-paper:       #0b1120;
      --color-paper-2:     #1e293b;
      --color-card:        #0f172a;
      --color-ink:         #f1f5f9;
      --color-muted:       #94a3b8;
      --color-soft:        #94a3b8;
      --color-rule:        #1e293b;
      --color-accent:      #f87171;
      --color-accent-tint: #351419;
      --color-link:        #60a5fa;
    }${profileHtmlCss ? `\n    ${profileHtmlCss}` : ""}

    body {
      font-family: var(--font-sans);
      background: var(--color-paper);
      color: var(--color-ink);
      line-height: 1.55;
      padding: 2rem 1.5rem 3rem;
    }

    .container {
      max-width: 1120px;
      margin: 0 auto;
      display: flex;
      flex-direction: column;
      gap: 1.5rem;
    }
    .container > * {
      min-width: 0;
      max-width: 100%;
    }

    .header {
      border-bottom: 1px solid var(--color-rule);
      padding-bottom: 1.25rem;
    }
    .eyebrow {
      font-family: var(--font-mono);
      font-size: 0.7rem;
      font-weight: 600;
      letter-spacing: 0.16em;
      text-transform: uppercase;
      color: var(--color-soft);
      margin-bottom: 0.45rem;
    }
    h1 {
      font-family: var(--font-serif);
      font-size: clamp(1.75rem, 2.8vw + 0.75rem, 2.4rem);
      font-weight: 400;
      letter-spacing: -0.02em;
      line-height: 1.1;
      color: var(--color-ink);
      margin-bottom: 0.45rem;
    }
    .subtitle {
      font-size: 0.95rem;
      color: var(--color-muted);
      max-width: 72ch;
      margin-bottom: 1rem;
    }

    .metrics {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
      gap: 0.75rem;
    }
    .metric {
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 8px;
      padding: 0.75rem 0.95rem;
    }
    .metric.focal {
      background: var(--color-accent-tint);
      border-color: rgba(220,38,38,0.45);
    }
    .metric-label {
      font-family: var(--font-mono);
      font-size: 0.68rem;
      letter-spacing: 0.12em;
      text-transform: uppercase;
      color: var(--color-soft);
      margin-bottom: 0.2rem;
    }
    .metric.focal .metric-label { color: var(--color-accent); }
    .metric-value {
      font-family: var(--font-serif);
      font-size: 1.5rem;
      line-height: 1.1;
      color: var(--color-ink);
    }
    .metric-note {
      font-size: 0.76rem;
      color: var(--color-muted);
      margin-top: 0.15rem;
    }

    .section-head {
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: baseline;
      gap: 0.75rem;
      margin-bottom: 0.75rem;
    }
    h2 {
      font-family: var(--font-serif);
      font-size: 1.4rem;
      font-weight: 400;
      letter-spacing: -0.015em;
      color: var(--color-ink);
    }
    .section-meta {
      font-family: var(--font-mono);
      font-size: 0.72rem;
      color: var(--color-soft);
    }
    .toolbar {
      display: inline-flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 0.45rem;
      margin-left: auto;
    }
    .tool-btn {
      font-family: var(--font-mono);
      font-size: 0.7rem;
      font-weight: 500;
      color: var(--color-muted);
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 6px;
      padding: 0.28rem 0.58rem;
      cursor: pointer;
      transition: border-color 0.15s ease, color 0.15s ease, background 0.15s ease;
    }
    .tool-btn:hover {
      color: var(--color-ink);
      border-color: var(--color-soft);
      background: var(--color-paper-2);
    }
    .tool-btn[hidden] { display: none; }
    .card.is-filterable { cursor: pointer; transition: box-shadow 0.15s ease, transform 0.12s ease; }
    .card.is-filterable:hover { transform: translateY(-1px); }
    .card.is-active { box-shadow: 0 0 0 2px var(--color-accent); }
    @media print { .toolbar { display: none; } }

    .diagram-frame {
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 10px;
      padding: 0.75rem;
    }
    .diagram-container {
      width: 100%;
      overflow-x: auto;
    }
    .diagram-container svg {
      width: 100%;
      height: auto;
      display: block;
    }
    .diagram-container svg .node {
      cursor: pointer;
      transition: opacity 0.15s ease;
    }
    .diagram-container svg .edge,
    .diagram-container svg .edge-label {
      cursor: pointer;
      transition: opacity 0.15s ease;
    }
    .diagram-container svg.is-hovering .edge:not(.is-dim) path.edge-stroke {
      stroke-width: 2.5px;
    }
    .diagram-container svg.is-hovering .node.is-dim,
    .diagram-container svg.is-hovering .edge.is-dim,
    .diagram-container svg.is-hovering .edge-label.is-dim {
      opacity: 0.22;
    }
    @media print {
      .diagram-container { overflow-x: visible; }
      .diagram-container svg { min-width: 0 !important; }
    }

    .cards-asymmetric {
      display: grid;
      grid-template-columns: 1.15fr 1fr 0.95fr;
      gap: 1rem;
    }
    .cards-two {
      display: grid;
      grid-template-columns: 1.15fr 0.85fr;
      gap: 1rem;
    }
    .cards-one {
      display: grid;
      grid-template-columns: 1fr;
      gap: 1rem;
    }
    @media (max-width: 900px) {
      .cards-asymmetric, .cards-two { grid-template-columns: 1fr; }
    }

    .card {
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 8px;
      padding: 1.1rem;
      display: flex;
      flex-direction: column;
      gap: 0.65rem;
    }
    .card.tone-focal { border-left: 3px solid var(--color-accent); }
    .card.tone-warn { border-left: 3px solid #d97706; }
    .card.tone-closed { border-left: 3px solid #059669; }
    .card-header {
      display: flex;
      align-items: center;
      gap: 0.55rem;
      padding-bottom: 0.6rem;
      border-bottom: 1px solid var(--color-rule);
    }
    .card-dot {
      width: 7px;
      height: 7px;
      border-radius: 50%;
      flex-shrink: 0;
      background: var(--color-muted);
    }
    .card-dot.focal { background: var(--color-accent); }
    .card-dot.warn { background: #d97706; }
    .card-dot.link { background: var(--color-link); }
    .card-dot.closed { background: #059669; }
    .card h3 {
      font-family: var(--font-mono);
      font-size: 0.84rem;
      font-weight: 600;
      color: var(--color-ink);
    }
    .card p, .card li {
      font-size: 0.84rem;
      color: var(--color-muted);
    }
    .card ol {
      padding-left: 1.25rem;
      display: grid;
      gap: 0.2rem;
    }
    .card ul {
      list-style: none;
      display: grid;
      gap: 0.3rem;
    }
    .card ul li {
      padding-left: 0.85rem;
      position: relative;
    }
    .card ul li::before {
      content: '—';
      position: absolute;
      left: 0;
      color: #cbd5e1;
    }
    code {
      font-family: var(--font-mono);
      font-size: 0.82em;
      background: var(--color-paper-2);
      padding: 1px 5px;
      border-radius: 3px;
    }

    .ledger-list {
      display: flex;
      flex-direction: column;
      gap: 0.75rem;
    }
    .ledger-entry {
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 8px;
      padding: 0.9rem 1.05rem;
      display: flex;
      flex-direction: column;
      gap: 0.5rem;
    }
    .ledger-entry.tone-focal { border-left: 3px solid var(--color-accent); }
    .ledger-entry.tone-warn { border-left: 3px solid #d97706; }
    .ledger-entry.tone-link { border-left: 3px solid var(--color-link); }
    .ledger-entry.tone-closed { border-left: 3px solid #059669; }
    .ledger-head {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 0.5rem;
    }
    .ledger-index {
      font-family: var(--font-mono);
      font-size: 0.72rem;
      font-weight: 600;
      padding: 1px 6px;
      border-radius: 4px;
      background: var(--color-paper-2);
      color: var(--color-ink);
    }
    .ledger-title {
      font-family: var(--font-mono);
      font-size: 0.84rem;
      font-weight: 600;
      color: var(--color-ink);
    }
    .ledger-kind {
      margin-left: auto;
      font-family: var(--font-mono);
      font-size: 0.68rem;
      letter-spacing: 0.1em;
      text-transform: uppercase;
      color: var(--color-soft);
      border: 1px solid var(--color-rule);
      padding: 1px 6px;
      border-radius: 4px;
    }
    .ledger-code {
      font-family: var(--font-mono);
      font-size: 0.76rem;
      line-height: 1.45;
      background: var(--color-paper);
      border: 1px solid var(--color-rule);
      border-radius: 6px;
      padding: 0.55rem 0.7rem;
      overflow-x: auto;
      white-space: pre-wrap;
      word-break: break-word;
      color: var(--color-ink);
    }
    .ledger-row {
      font-size: 0.8rem;
      color: var(--color-muted);
      display: flex;
      flex-wrap: wrap;
      gap: 0.35rem 0.6rem;
      align-items: baseline;
    }
    .ledger-key {
      font-family: var(--font-mono);
      font-size: 0.7rem;
      text-transform: uppercase;
      letter-spacing: 0.08em;
      color: var(--color-soft);
    }
    .ledger-details {
      background: var(--color-paper);
      padding: 0.45rem 0.65rem;
    }
    .ledger-details summary {
      font-size: 0.74rem;
      color: var(--color-muted);
    }
    .ledger-details pre {
      margin-top: 0.45rem;
    }

    details {
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 8px;
      padding: 0.9rem 1.1rem;
    }
    summary {
      cursor: pointer;
      font-family: var(--font-mono);
      font-size: 0.8rem;
      font-weight: 600;
      color: var(--color-ink);
    }
    table {
      width: 100%;
      border-collapse: collapse;
      margin-top: 0.75rem;
      font-size: 0.8rem;
    }
    th, td {
      text-align: left;
      padding: 0.5rem 0.65rem;
      border-bottom: 1px solid var(--color-rule);
      vertical-align: top;
    }
    th {
      font-family: var(--font-mono);
      font-size: 0.68rem;
      text-transform: uppercase;
      letter-spacing: 0.1em;
      color: var(--color-soft);
      background: var(--color-paper-2);
    }

    .footer {
      border-top: 1px solid var(--color-rule);
      padding-top: 1rem;
      font-family: var(--font-mono);
      font-size: 0.72rem;
      color: var(--color-soft);
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      gap: 0.75rem;
    }
  </style>
</head>
<body>
  <main class="container">
    <header class="header">
      <p class="eyebrow">${escXml(page.eyebrow)}</p>
      <h1>${escXml(page.title)}</h1>
      <p class="subtitle">${escXml(page.subtitle)}</p>
      <div class="metrics">
        ${page.metrics
          .map(
            (m) => `<div class="metric${m.focal ? " focal" : ""}">
          <div class="metric-label">${escXml(m.label)}</div>
          <div class="metric-value">${escXml(m.value)}</div>
          ${m.note ? `<div class="metric-note">${escXml(m.note)}</div>` : ""}
        </div>`,
          )
          .join("\n        ")}
      </div>
    </header>

    ${page.blocks
      .map(
        ({ title, meta, svg }, si) => `<section data-section="${si}">
      <div class="section-head">
        <div>
          <h2>${escXml(title || page.title)}</h2>
          <span class="section-meta">${escXml(meta)}</span>
        </div>
        <div class="toolbar">
          <button type="button" class="tool-btn" data-clear-focus hidden>Clear focus</button>
          <button type="button" class="tool-btn" data-download-svg="${si}">Download SVG</button>
          ${si === 0 ? `<button type="button" class="tool-btn" data-theme-toggle>${themeLabel}</button>` : ""}
        </div>
      </div>
      <div class="diagram-frame">
        <div class="diagram-container">
          ${svg}
        </div>
      </div>
    </section>`,
      )
      .join("\n\n    ")}

    ${
      page.cards?.length
        ? `<section>
      <div class="section-head">
        <h2>${escXml(page.cardsHeading || "Findings")}</h2>
        ${page.cardsMeta ? `<span class="section-meta">${escXml(page.cardsMeta)}</span>` : ""}
      </div>
      <div class="${cardGridClass}">
        ${page.cards
          .map((c) => {
            const tone = c.tone ?? "default";
            const ruleAttr = c.ruleName ? ` data-rule="${escXml(c.ruleName)}"` : "";
            const badgeMatch = c.title.match(/^(R\d+)\b/i);
            const badgeAttr = badgeMatch ? ` data-badge="${escXml(badgeMatch[1])}"` : "";
            return `<article class="card tone-${tone}${c.ruleName ? " is-filterable" : ""}"${ruleAttr}${badgeAttr}>
          <div class="card-header">
            <span class="card-dot ${tone}"></span>
            <h3>${escXml(c.title)}</h3>
          </div>
          <p>${escXml(c.summary)}</p>
          ${
            c.steps?.length
              ? `<ol start="0">${c.steps.map((st) => `<li>${escXml(st)}</li>`).join("")}</ol>`
              : ""
          }
          ${c.note ? `<p><code>${escXml(c.note)}</code></p>` : ""}
        </article>`;
          })
          .join("\n        ")}
      </div>
    </section>`
        : ""
    }

    ${
      page.ledger?.length
        ? `<section>
      <div class="section-head">
        <h2>${escXml(page.ledgerHeading || "Verification Ledger")}</h2>
        ${page.ledgerMeta ? `<span class="section-meta">${escXml(page.ledgerMeta)}</span>` : ""}
      </div>
      <div class="ledger-list">
        ${page.ledger
          .map((item) => {
            const tone = item.tone ?? "default";
            return `<article class="ledger-entry tone-${tone}">
          <div class="ledger-head">
            <span class="ledger-index">${escXml(item.index)}</span>
            <span class="ledger-title">${escXml(item.title)}</span>
            ${item.kind ? `<span class="ledger-kind">${escXml(item.kind)}</span>` : ""}
          </div>
          ${item.statement ? `<pre class="ledger-code">${escXml(item.statement)}</pre>` : ""}
          ${
            item.given?.length
              ? `<div class="ledger-row"><span class="ledger-key">Given</span>${item.given.map((g) => `<code>${escXml(g)}</code>`).join(" ")}</div>`
              : ""
          }
          ${
            item.uses?.length
              ? `<div class="ledger-row"><span class="ledger-key">Uses</span>${item.uses.map((u) => `<code>${escXml(u)}</code>`).join(" ")}</div>`
              : ""
          }
          ${item.note ? `<p>${escXml(item.note)}</p>` : ""}
          ${
            item.tactics?.length
              ? `<details class="ledger-details"><summary>Tactics (${item.tactics.length} step${item.tactics.length === 1 ? "" : "s"})</summary><pre class="ledger-code">${escXml(item.tactics.join("\n"))}</pre></details>`
              : ""
          }
        </article>`;
          })
          .join("\n        ")}
      </div>
    </section>`
        : ""
    }

    ${
      page.notes?.length
        ? `<section>
      <div class="card">
        <div class="card-header">
          <span class="card-dot muted"></span>
          <h3>${escXml(page.notesHeading || "Scope & Verification Notes")}</h3>
        </div>
        <ul>
          ${page.notes.map((n) => `<li>${escXml(n)}</li>`).join("\n          ")}
        </ul>
      </div>
    </section>`
        : ""
    }

    ${
      page.tableRows?.length
        ? `<details>
      <summary>${escXml(page.tableHeading || "Full diagram items")}</summary>
      <table>
        <thead>
          <tr>${(page.tableHeaders ?? ["Item", "Details"]).map((h) => `<th>${escXml(h)}</th>`).join("")}</tr>
        </thead>
        <tbody>
          ${page.tableRows
            .map((row) => `<tr>${row.map((cell, ci) => (ci === 2 ? `<td><code>${escXml(cell)}</code></td>` : `<td>${escXml(cell)}</td>`)).join("")}</tr>`)
            .join("\n          ")}
        </tbody>
      </table>
    </details>`
        : ""
    }

    <footer class="footer">
      <span>${escXml(page.footerLeft)}</span>
      <span>${escXml(page.footerRight)}</span>
    </footer>
  </main>
  <script>
    (() => {
      const root = document.documentElement;
      const svgs = [...document.querySelectorAll('.diagram-container svg')];
      const themeBtns = [...document.querySelectorAll('[data-theme-toggle]')];
      const clearBtns = [...document.querySelectorAll('[data-clear-focus]')];
      const cards = [...document.querySelectorAll('.card[data-rule]')];
      const modes = ['auto', 'light', 'dark'];
      let modeIdx = Math.max(0, modes.indexOf(root.getAttribute('data-theme') || 'auto'));
      const applyTheme = () => {
        const mode = modes[modeIdx];
        if (mode === 'auto') {
          root.removeAttribute('data-theme');
          for (const s of svgs) s.removeAttribute('data-theme');
        } else {
          root.setAttribute('data-theme', mode);
          for (const s of svgs) s.setAttribute('data-theme', mode);
        }
        const label = 'Theme: ' + mode[0].toUpperCase() + mode.slice(1);
        for (const b of themeBtns) b.textContent = label;
      };
      for (const b of themeBtns) {
        b.addEventListener('click', () => { modeIdx = (modeIdx + 1) % modes.length; applyTheme(); });
      }
      for (const b of document.querySelectorAll('[data-download-svg]')) {
        b.addEventListener('click', () => {
          const idx = Number(b.getAttribute('data-download-svg') || '0');
          const target = svgs[idx];
          if (!target) return;
          const xml = '<?xml version="1.0" encoding="UTF-8"?>\n' + new XMLSerializer().serializeToString(target);
          const blob = new Blob([xml], { type: 'image/svg+xml;charset=utf-8' });
          const url = URL.createObjectURL(blob);
          const a = document.createElement('a');
          a.href = url;
          a.download = (target.id || 'statechart') + '.svg';
          a.click();
          setTimeout(() => URL.revokeObjectURL(url), 1000);
        });
      }

      let pinned = null;
      const syncClear = () => {
        for (const b of clearBtns) b.hidden = !pinned;
      };
      const clearAll = () => {
        pinned = null;
        for (const c of cards) c.classList.remove('is-active');
        for (const svg of svgs) {
          svg.classList.remove('is-hovering');
          for (const el of svg.querySelectorAll('.node, .edge, .edge-label')) el.classList.remove('is-dim');
        }
        syncClear();
      };
      const focusNode = (svg, id) => {
        const nodes = [...svg.querySelectorAll('.node')];
        const edges = [...svg.querySelectorAll('.edge')];
        const labels = [...svg.querySelectorAll('.edge-label')];
        const related = new Set([id]);
        for (const e of edges) {
          const f = e.getAttribute('data-from');
          const t = e.getAttribute('data-to');
          if (f === id || t === id) {
            if (f) related.add(f);
            if (t) related.add(t);
          }
        }
        svg.classList.add('is-hovering');
        for (const other of nodes) other.classList.toggle('is-dim', !related.has(other.getAttribute('data-id')));
        for (const el of [...edges, ...labels]) {
          const f = el.getAttribute('data-from');
          const t = el.getAttribute('data-to');
          el.classList.toggle('is-dim', f !== id && t !== id);
        }
      };
      const focusRule = (rule, badge) => {
        const hasToken = (attr, token) => Boolean(token && attr && attr.split(',').includes(token));
        for (const svg of svgs) {
          const nodes = [...svg.querySelectorAll('.node')];
          const edges = [...svg.querySelectorAll('.edge')];
          const labels = [...svg.querySelectorAll('.edge-label')];
          const activeEdges = edges.filter((e) => hasToken(e.getAttribute('data-rules'), rule) || hasToken(e.getAttribute('data-badges'), badge));
          const activeNodes = new Set();
          for (const n of nodes) {
            if (hasToken(n.getAttribute('data-rules'), rule) || hasToken(n.getAttribute('data-badges'), badge)) {
              const nid = n.getAttribute('data-id');
              if (nid) activeNodes.add(nid);
            }
          }
          for (const e of activeEdges) {
            const f = e.getAttribute('data-from');
            const t = e.getAttribute('data-to');
            if (f) activeNodes.add(f);
            if (t) activeNodes.add(t);
          }
          svg.classList.add('is-hovering');
          for (const n of nodes) n.classList.toggle('is-dim', !activeNodes.has(n.getAttribute('data-id')));
          for (const el of [...edges, ...labels]) {
            const match = hasToken(el.getAttribute('data-rules'), rule) || hasToken(el.getAttribute('data-badges'), badge);
            el.classList.toggle('is-dim', !match);
          }
        }
      };

      const focusEdge = (svg, from, to) => {
        const nodes = [...svg.querySelectorAll('.node')];
        const edges = [...svg.querySelectorAll('.edge')];
        const labels = [...svg.querySelectorAll('.edge-label')];
        const activeNodes = new Set([from, to]);
        svg.classList.add('is-hovering');
        for (const other of nodes) other.classList.toggle('is-dim', !activeNodes.has(other.getAttribute('data-id')));
        for (const el of [...edges, ...labels]) {
          const match = el.getAttribute('data-from') === from && el.getAttribute('data-to') === to;
          el.classList.toggle('is-dim', !match);
        }
      };

      for (const b of clearBtns) b.addEventListener('click', clearAll);
      document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && pinned) clearAll(); });

      for (const svg of svgs) {
        svg.addEventListener('click', (e) => {
          if (pinned && (pinned.type === 'node' || pinned.type === 'edge') && !e.target.closest('.node, .edge, .edge-label')) clearAll();
        });
        for (const n of svg.querySelectorAll('.node')) {
          n.addEventListener('mouseenter', () => {
            if (pinned) return;
            const id = n.getAttribute('data-id');
            if (id) focusNode(svg, id);
          });
          n.addEventListener('mouseleave', () => {
            if (pinned) return;
            clearAll();
          });
          n.addEventListener('click', (ev) => {
            ev.stopPropagation();
            const id = n.getAttribute('data-id');
            if (!id) return;
            if (pinned && pinned.type === 'node' && pinned.id === id && pinned.svg === svg) {
              clearAll();
              return;
            }
            clearAll();
            pinned = { type: 'node', id, svg };
            focusNode(svg, id);
            syncClear();
          });
        }
        for (const el of svg.querySelectorAll('.edge, .edge-label')) {
          const from = el.getAttribute('data-from');
          const to = el.getAttribute('data-to');
          if (!from || !to) continue;
          el.addEventListener('mouseenter', () => {
            if (pinned) return;
            focusEdge(svg, from, to);
          });
          el.addEventListener('mouseleave', () => {
            if (pinned) return;
            clearAll();
          });
          el.addEventListener('click', (ev) => {
            ev.stopPropagation();
            if (pinned && pinned.type === 'edge' && pinned.from === from && pinned.to === to && pinned.svg === svg) {
              clearAll();
              return;
            }
            clearAll();
            pinned = { type: 'edge', from, to, svg };
            focusEdge(svg, from, to);
            syncClear();
          });
        }
      }

      for (const card of cards) {
        card.addEventListener('click', () => {
          const rule = card.getAttribute('data-rule') || '';
          const badge = card.getAttribute('data-badge') || '';
          if (pinned && pinned.type === 'rule' && pinned.rule === rule) {
            clearAll();
            return;
          }
          clearAll();
          pinned = { type: 'rule', rule };
          card.classList.add('is-active');
          focusRule(rule, badge);
          syncClear();
        });
      }
    })();
  </script>
</body>
</html>
`;
}

export function renderEditorialHtml(page: EditorialPage, options?: RenderOptions): string {
  const { theme: themeMode, profile: resolvedProfile, density, layout, edgeStyle } = resolveRenderOptions(options);
  const resolvedOpts = { theme: themeMode, profile: resolvedProfile, density, layout, edgeStyle };
  const slug =
    page.title
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/(^-|-$)/g, "") || "statechart";
  const blocks = page.sections.map((section, i) => {
    const { svg, width, height } = buildSectionSvg(section, i, slug, resolvedOpts);
    return {
      title: section.title || page.title,
      meta: section.subtitle || `${section.nodes.length} nodes · ${section.edges.length} edges · ${width}×${height}`,
      svg,
    };
  });
  const tableRows = page.sections.flatMap((sec) => {
    const nameOf = new Map(sec.nodes.map((n) => [n.id, n.label]));
    return sec.edges.map((e) => [
      sec.title || sec.id,
      nameOf.get(e.from) ?? e.from,
      e.label || "→",
      nameOf.get(e.to) ?? e.to,
    ]);
  });
  return renderHtmlShell(
    {
      title: page.title,
      eyebrow: page.eyebrow,
      subtitle: page.subtitle,
      metrics: page.metrics,
      blocks,
      cardsHeading: page.cardsHeading,
      cardsMeta: page.cardsMeta,
      cards: page.cards,
      ledgerHeading: page.ledgerHeading,
      ledgerMeta: page.ledgerMeta,
      ledger: page.ledger,
      notesHeading: page.notesHeading,
      notes: page.notes,
      tableHeading: page.transitionsHeading || "Full edge labels & node index",
      tableHeaders: ["Section", "From", "Edge / Relation", "To"],
      tableRows,
      footerLeft: page.footerLeft,
      footerRight: page.footerRight,
    },
    options,
  );
}
