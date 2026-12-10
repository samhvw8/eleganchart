export type ThemeMode = "auto" | "light" | "dark";
export type LayoutDensity = "compact" | "balanced" | "spacious";
export type LayoutMode = "flow" | "bands" | "columns";
export type LayoutOption = LayoutMode | "auto";
export type EdgeStyle = "rounded" | "sharp" | "curved";
export type PresentationTarget = "auto" | "report" | "slides" | "doc" | "print" | "wide" | "dark";

export type DiagramPreset = {
  name: string;
  description: string;
  bestFor: string;
  profile: string;
  theme: ThemeMode;
  density: LayoutDensity;
  layout?: LayoutMode;
  edgeStyle?: EdgeStyle;
};

export const LAYOUT_GUIDES: Record<LayoutMode | "auto", { summary: string; bestFor: string }> = {
  auto: {
    summary: "Analyzes graph width, rank count, and nested C4 depth to pick flow, bands, or columns.",
    bestFor: "Default choice when unsure which placement mode fits your medium",
  },
  flow: {
    summary: "2D hierarchical Sugiyama layout with nested L1/L2/L3 boundary envelopes.",
    bestFor: "Statecharts, nested C4 containers, and wide architecture posters",
  },
  bands: {
    summary: "Stacks ranked stages into uniform-width horizontal rows with inter-band corridors.",
    bestFor: "Narrow docs, READMEs, and vertical scroll reports needing <=1400px width",
  },
  columns: {
    summary: "Places stages as uniform-height vertical columns separated by sharp vertical corridors.",
    bestFor: "Side-by-side phase pipelines, widescreen 16:9 slides, and multi-column specs",
  },
};

export const EDGE_STYLE_GUIDES: Record<EdgeStyle, { summary: string; bestFor: string }> = {
  rounded: {
    summary: "Orthogonal routing with 10px quadratic corner arcs.",
    bestFor: "General architecture charts, statecharts, and editorial diagrams",
  },
  sharp: {
    summary: "Crisp 0px 90-degree Manhattan corners across every corridor turn.",
    bestFor: "Technical specs, stage columns/bands, and schematic PCB-style charts",
  },
  curved: {
    summary: "Smooth quadratic Q and cubic C splines on turns and Z-jogs.",
    bestFor: "Compact storytelling statecharts (<=12 nodes) and presentation visuals",
  },
};

export type ThemeTokens = {
  paper?: string;
  paperBorder?: string;
  grid?: string;
  card?: string;
  ink?: string;
  muted?: string;
  soft?: string;
  edge?: string;
  edgeBack?: string;
  edgeText?: string;
  accent?: string;
  accentTint?: string;
  link?: string;
  pillBg?: string;
  pillBorder?: string;
  pillText?: string;
  fontSans?: string;
  fontMono?: string;
};

export type ThemeProfile = {
  name: string;
  light?: ThemeTokens;
  dark?: ThemeTokens;
};

export type RenderOptions = {
  theme?: ThemeMode;
  profile?: ThemeProfile | string;
  density?: LayoutDensity;
  layout?: LayoutOption;
  edgeStyle?: EdgeStyle;
  target?: PresentationTarget;
  preset?: string;
};

export const BUILTIN_PROFILES: Record<string, ThemeProfile> = {
  default: { name: "default" },
  "editorial-warm": {
    name: "editorial-warm",
    light: {
      paper: "#f5f5f5",
      paperBorder: "#dcd9d2",
      grid: "#dedbd4",
      card: "#faf9f6",
      ink: "#2d3142",
      muted: "#5c6274",
      soft: "#767b8d",
      edge: "#556070",
      edgeBack: "#848c9a",
      accent: "#bf4520",
      accentTint: "#fdf0ec",
      link: "#1d5fa7",
      pillBg: "#ffffff",
      pillBorder: "#d2cec6",
      pillText: "#2d3142",
    },
    dark: {
      paper: "#14151a",
      paperBorder: "#2b2d36",
      grid: "#22242d",
      card: "#1b1d24",
      ink: "#edeae2",
      muted: "#a9a69d",
      soft: "#8f8d85",
      edge: "#9ca3af",
      edgeBack: "#6b7280",
      accent: "#e06c47",
      accentTint: "#351c14",
      link: "#60a5fa",
      pillBg: "#1b1d24",
      pillBorder: "#3a3d49",
      pillText: "#edeae2",
    },
  },
  blueprint: {
    name: "blueprint",
    light: {
      paper: "#f4f7fb",
      paperBorder: "#cbd5e1",
      grid: "#dce6f2",
      card: "#ffffff",
      ink: "#0c1e35",
      muted: "#3b526b",
      soft: "#5a718a",
      edge: "#2c4c7e",
      edgeBack: "#6b85ab",
      accent: "#1d4ed8",
      accentTint: "#eff6ff",
      link: "#0369a1",
      pillBg: "#ffffff",
      pillBorder: "#bfcde0",
      pillText: "#0c1e35",
    },
    dark: {
      paper: "#081426",
      paperBorder: "#1d3557",
      grid: "#13294b",
      card: "#0d1f38",
      ink: "#e2edf8",
      muted: "#95b2d4",
      soft: "#7b9ac0",
      edge: "#7aa2d4",
      edgeBack: "#5278a8",
      accent: "#60a5fa",
      accentTint: "#102a4c",
      link: "#38bdf8",
      pillBg: "#0d1f38",
      pillBorder: "#264673",
      pillText: "#e2edf8",
    },
  },
  "c4-classic": {
    name: "c4-classic",
    light: {
      paper: "#f7f9fc",
      paperBorder: "#c7d4e6",
      grid: "#dde6f2",
      card: "#ffffff",
      ink: "#102a43",
      muted: "#486581",
      soft: "#627d98",
      edge: "#334e68",
      edgeBack: "#829ab1",
      accent: "#b45309",
      accentTint: "#fef3c7",
      link: "#1168bd",
      pillBg: "#ffffff",
      pillBorder: "#bcccdc",
      pillText: "#102a43",
    },
    dark: {
      paper: "#0b1523",
      paperBorder: "#243b53",
      grid: "#15263a",
      card: "#102a43",
      ink: "#f0f4f8",
      muted: "#9fb3c8",
      soft: "#829ab1",
      edge: "#627d98",
      edgeBack: "#486581",
      accent: "#f59e0b",
      accentTint: "#3a2507",
      link: "#4ea8de",
      pillBg: "#102a43",
      pillBorder: "#334e68",
      pillText: "#f0f4f8",
    },
  },
  "paper-mono": {
    name: "paper-mono",
    light: {
      paper: "#ffffff",
      paperBorder: "#d4d4d8",
      grid: "#e4e4e7",
      card: "#fafafa",
      ink: "#18181b",
      muted: "#52525b",
      soft: "#71717a",
      edge: "#27272a",
      edgeBack: "#71717a",
      accent: "#18181b",
      accentTint: "#f4f4f5",
      link: "#3f3f46",
      pillBg: "#ffffff",
      pillBorder: "#a1a1aa",
      pillText: "#18181b",
    },
    dark: {
      paper: "#111113",
      paperBorder: "#27272a",
      grid: "#1d1d20",
      card: "#18181b",
      ink: "#f4f4f5",
      muted: "#a1a1aa",
      soft: "#71717a",
      edge: "#d4d4d8",
      edgeBack: "#71717a",
      accent: "#f4f4f5",
      accentTint: "#27272a",
      link: "#e4e4e7",
      pillBg: "#18181b",
      pillBorder: "#3f3f46",
      pillText: "#f4f4f5",
    },
  },
  "nord-frost": {
    name: "nord-frost",
    light: {
      paper: "#eceff4",
      paperBorder: "#cbd5e1",
      grid: "#dce3ed",
      card: "#f8fafc",
      ink: "#2e3440",
      muted: "#4c566a",
      soft: "#677691",
      edge: "#434c5e",
      edgeBack: "#7b88a1",
      accent: "#bf616a",
      accentTint: "#f9ebec",
      link: "#5e81ac",
      pillBg: "#ffffff",
      pillBorder: "#c5d0df",
      pillText: "#2e3440",
    },
    dark: {
      paper: "#242933",
      paperBorder: "#3b4252",
      grid: "#2e3440",
      card: "#2e3440",
      ink: "#eceff4",
      muted: "#d8dee9",
      soft: "#9aa5b8",
      edge: "#88c0d0",
      edgeBack: "#5e81ac",
      accent: "#ebcb8b",
      accentTint: "#3c3526",
      link: "#81a1c1",
      pillBg: "#2e3440",
      pillBorder: "#4c566a",
      pillText: "#eceff4",
    },
  },
  "forest-sage": {
    name: "forest-sage",
    light: {
      paper: "#f5f7f2",
      paperBorder: "#d2dbc8",
      grid: "#e3eadc",
      card: "#fcfdf9",
      ink: "#1c2b21",
      muted: "#4b6151",
      soft: "#687f6e",
      edge: "#2f523a",
      edgeBack: "#6d8b74",
      accent: "#b45309",
      accentTint: "#fef3c7",
      link: "#166534",
      pillBg: "#ffffff",
      pillBorder: "#c3d1b7",
      pillText: "#1c2b21",
    },
    dark: {
      paper: "#0f1912",
      paperBorder: "#243829",
      grid: "#18281c",
      card: "#152219",
      ink: "#e6efe8",
      muted: "#a5bea9",
      soft: "#7a9980",
      edge: "#6eb583",
      edgeBack: "#447353",
      accent: "#f59e0b",
      accentTint: "#332509",
      link: "#4ade80",
      pillBg: "#152219",
      pillBorder: "#2d4a34",
      pillText: "#e6efe8",
    },
  },
  "midnight-neon": {
    name: "midnight-neon",
    light: {
      paper: "#faf9ff",
      paperBorder: "#ddd6fe",
      grid: "#ede9fe",
      card: "#ffffff",
      ink: "#1e1b4b",
      muted: "#4c1d95",
      soft: "#6d28d9",
      edge: "#4338ca",
      edgeBack: "#818cf8",
      accent: "#e11d48",
      accentTint: "#ffe4e6",
      link: "#0284c7",
      pillBg: "#ffffff",
      pillBorder: "#c4b5fd",
      pillText: "#1e1b4b",
    },
    dark: {
      paper: "#09090f",
      paperBorder: "#272740",
      grid: "#151526",
      card: "#111120",
      ink: "#f1f5f9",
      muted: "#a5b4fc",
      soft: "#818cf8",
      edge: "#38bdf8",
      edgeBack: "#6366f1",
      accent: "#fb7185",
      accentTint: "#3b1121",
      link: "#22d3ee",
      pillBg: "#111120",
      pillBorder: "#312e81",
      pillText: "#f1f5f9",
    },
  },
};

export const BUILTIN_PRESETS: Record<string, DiagramPreset> = {
  c4: {
    name: "c4",
    description: "Classic C4 architecture palette in space-saving compact light layout",
    bestFor: "Wide C4 container diagrams with nested L1/L2/L3 boundaries",
    profile: "c4-classic",
    theme: "light",
    density: "compact",
  },
  "c4-dark": {
    name: "c4-dark",
    description: "Classic C4 architecture palette in dark compact layout",
    bestFor: "Dark-mode nested C4 architecture reviews and wide screens",
    profile: "c4-classic",
    theme: "dark",
    density: "compact",
  },
  compact: {
    name: "compact",
    description: "Default crisp palette with compact spacing for large complex graphs",
    bestFor: "Tight medium graphs when preserving classic left-to-right flow",
    profile: "default",
    theme: "auto",
    density: "compact",
  },
  report: {
    name: "report",
    description: "Editorial warm light palette with balanced spacing for HTML/PDF reports",
    bestFor: "Long-form HTML reports and readable written engineering postmortems",
    profile: "editorial-warm",
    theme: "light",
    density: "balanced",
  },
  slides: {
    name: "slides",
    description: "Nord Frost dark compact look sized cleanly for presentation slides",
    bestFor: "Keynotes, technical decks, and high-contrast projection on dark backgrounds",
    profile: "nord-frost",
    theme: "dark",
    density: "compact",
  },
  print: {
    name: "print",
    description: "High-contrast monochrome print palette on pure white with compact layout",
    bestFor: "Black-and-white printouts, PDF exports, and ink-only academic papers",
    profile: "paper-mono",
    theme: "light",
    density: "compact",
  },
  formal: {
    name: "formal",
    description: "Blueprint dark precision look for TLA+ specs and Lean 4 proof trees",
    bestFor: "TLA+ state graphs and Lean 4 formal theorem proof trees",
    profile: "blueprint",
    theme: "dark",
    density: "balanced",
  },
  executive: {
    name: "executive",
    description: "Forest sage botanical light palette for strategy and architecture docs",
    bestFor: "Product roadmaps, timelines, and calm strategy review decks",
    profile: "forest-sage",
    theme: "light",
    density: "balanced",
  },
  neon: {
    name: "neon",
    description: "Midnight Neon high-contrast dark compact style for developer demos",
    bestFor: "Developer blog demos and vivid dark terminal/product showcases",
    profile: "midnight-neon",
    theme: "dark",
    density: "compact",
  },
  "spec-bands": {
    name: "spec-bands",
    description: "Horizontal stacked stage bands with sharp 90-degree corridor elbows for wide systems",
    bestFor: "Narrow docs, READMEs, and vertical-scroll specs of wide multi-rank graphs",
    profile: "default",
    theme: "light",
    density: "compact",
    layout: "bands",
    edgeStyle: "sharp",
  },
  "spec-columns": {
    name: "spec-columns",
    description: "Vertical side-by-side stage columns with sharp 90-degree inter-column corridor elbows",
    bestFor: "Widescreen phase-by-phase comparisons and crisp multi-column architecture views",
    profile: "default",
    theme: "light",
    density: "compact",
    layout: "columns",
    edgeStyle: "sharp",
  },
  circuit: {
    name: "circuit",
    description: "Blueprint dark PCB-trace style with sharp 90-degree elbows and horizontal stage bands",
    bestFor: "Dark PCB/schematic architecture specs that still fit single-screen width",
    profile: "blueprint",
    theme: "dark",
    density: "compact",
    layout: "bands",
    edgeStyle: "sharp",
  },
};

export function resolveLayoutDensity(val?: string): LayoutDensity {
  if (!val) return "balanced";
  const key = val.trim().toLowerCase();
  if (key === "compact" || key === "balanced" || key === "spacious") {
    return key;
  }
  throw new Error(`Unsupported --density "${val}". Use compact, balanced, or spacious.`);
}

export function resolveLayoutMode(val?: string): LayoutMode {
  if (!val) return "flow";
  const key = val.trim().toLowerCase();
  if (key === "flow" || key === "bands" || key === "columns") {
    return key;
  }
  throw new Error(`Unsupported --layout "${val}". Use flow, bands, or columns.`);
}

export function resolveLayoutOption(val?: string): LayoutOption {
  if (!val) return "flow";
  const key = val.trim().toLowerCase();
  if (key === "auto") return "auto";
  if (key === "flow" || key === "bands" || key === "columns") {
    return key;
  }
  throw new Error(`Unsupported --layout "${val}". Use auto, flow, bands, or columns.`);
}

export function resolvePresentationTarget(val?: string): PresentationTarget {
  if (!val) return "auto";
  const key = val.trim().toLowerCase();
  if (
    key === "auto" ||
    key === "report" ||
    key === "slides" ||
    key === "doc" ||
    key === "print" ||
    key === "wide" ||
    key === "dark"
  ) {
    return key;
  }
  throw new Error(
    `Unsupported --target "${val}". Use auto, report, slides, doc, print, wide, or dark.`,
  );
}

export function resolveEdgeStyle(val?: string): EdgeStyle {
  if (!val) return "rounded";
  const key = val.trim().toLowerCase();
  if (key === "rounded" || key === "sharp" || key === "curved") {
    return key;
  }
  throw new Error(`Unsupported --edge-style "${val}". Use rounded, sharp, or curved.`);
}

export function resolveRenderOptions(options?: RenderOptions): {
  theme: ThemeMode;
  profile?: ThemeProfile;
  density: LayoutDensity;
  layout: LayoutMode;
  layoutAuto: boolean;
  edgeStyle: EdgeStyle;
  target: PresentationTarget;
  presetName?: string;
} {
  let preset: DiagramPreset | undefined;
  if (options?.preset !== undefined) {
    const key = options.preset.trim();
    if (!(key in BUILTIN_PRESETS)) {
      throw new Error(
        `Unknown preset "${key}". Use one of [${Object.keys(BUILTIN_PRESETS).join(", ")}].`,
      );
    }
    preset = BUILTIN_PRESETS[key];
  }

  const themeRaw = options?.theme ?? preset?.theme ?? "auto";
  if (themeRaw !== "auto" && themeRaw !== "light" && themeRaw !== "dark") {
    throw new Error(`Unsupported --theme "${themeRaw}". Use auto, light, or dark.`);
  }
  const density = resolveLayoutDensity(options?.density ?? preset?.density ?? "balanced");
  const layoutOpt = resolveLayoutOption(options?.layout ?? preset?.layout ?? "flow");
  const layoutAuto = layoutOpt === "auto";
  const layout: LayoutMode = layoutAuto ? "flow" : layoutOpt;
  const edgeStyle = resolveEdgeStyle(options?.edgeStyle ?? preset?.edgeStyle ?? "rounded");
  const target = resolvePresentationTarget(options?.target ?? "auto");
  const profile = resolveThemeProfile(options?.profile ?? preset?.profile);

  return {
    theme: themeRaw,
    profile,
    density,
    layout,
    layoutAuto,
    edgeStyle,
    target,
    presetName: preset?.name,
  };
}

export function parseThemeProfileJson(raw: string, sourceLabel = "profile.json"): ThemeProfile {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (error) {
    throw new Error(`Invalid JSON in theme profile ${sourceLabel}: ${(error as Error).message}`);
  }
  if (!parsed || typeof parsed !== "object" || typeof (parsed as { name?: unknown }).name !== "string") {
    throw new Error(`Theme profile ${sourceLabel} must be a JSON object with a string "name" field.`);
  }
  return parsed as ThemeProfile;
}

export function resolveThemeProfile(spec: string | ThemeProfile | undefined): ThemeProfile | undefined {
  if (!spec) return undefined;
  if (typeof spec !== "string") return spec;
  const key = spec.trim();
  if (!key || key === "default") return BUILTIN_PROFILES.default;
  if (key in BUILTIN_PROFILES) return BUILTIN_PROFILES[key];
  const looksLikePath = key.endsWith(".json") || key.includes("/") || key.includes("\\");
  if (looksLikePath) {
    throw new Error(
      `Unknown theme profile "${key}". File paths require the Node entrypoint or parseThemeProfileJson(); built-in profiles are [${Object.keys(BUILTIN_PROFILES).join(", ")}].`,
    );
  }
  throw new Error(
    `Unknown theme profile "${key}". Use one of [${Object.keys(BUILTIN_PROFILES).join(", ")}] or a parsed ThemeProfile object.`,
  );
}

function svgVarsBlock(t: ThemeTokens | undefined): string[] {
  if (!t) return [];
  const decls: string[] = [];
  if (t.paper) {
    decls.push(`--sc-paper: ${t.paper};`);
    decls.push(`--sc-pill-zone-bg: ${t.paper};`);
  }
  if (t.paperBorder) decls.push(`--sc-paper-border: ${t.paperBorder};`);
  if (t.grid) decls.push(`--sc-grid: ${t.grid};`);
  if (t.ink) {
    decls.push(`--sc-ink: ${t.ink};`);
    decls.push(`--sc-start: ${t.ink};`);
  }
  if (t.muted) decls.push(`--sc-muted: ${t.muted};`);
  if (t.soft) decls.push(`--sc-soft: ${t.soft};`);
  if (t.edge) {
    decls.push(`--sc-edge: ${t.edge};`);
    decls.push(`--sc-arrow: ${t.edge};`);
  }
  if (t.edgeBack) decls.push(`--sc-edge-back: ${t.edgeBack};`);
  if (t.accent) {
    decls.push(`--sc-tone-focal-stroke: ${t.accent};`);
    decls.push(`--sc-tone-focal-accent: ${t.accent};`);
    decls.push(`--sc-tone-focal-text: ${t.accent};`);
  }
  if (t.accentTint) decls.push(`--sc-tone-focal-fill: ${t.accentTint};`);
  if (t.link) {
    decls.push(`--sc-tone-link-stroke: ${t.link};`);
    decls.push(`--sc-tone-link-accent: ${t.link};`);
    decls.push(`--sc-tone-link-text: ${t.link};`);
  }
  if (t.pillBg) decls.push(`--sc-pill-bg: ${t.pillBg};`);
  if (t.pillBorder) decls.push(`--sc-pill-border: ${t.pillBorder};`);
  if (t.pillText) decls.push(`--sc-pill-text: ${t.pillText};`);
  return decls;
}

function monoSvgOverrides(dark: boolean): string[] {
  const phases = ["tan", "blue", "teal", "purple", "yellow", "orange", "pink"] as const;
  const ink = dark ? "#f4f4f5" : "#18181b";
  const mid = dark ? "#d4d4d8" : "#3f3f46";
  const soft = dark ? "#a1a1aa" : "#52525b";
  const fill = dark ? "#18181b" : "#ffffff";
  const pill = dark ? "#27272a" : "#f4f4f5";
  const tag = dark ? "rgba(244,244,245,0.38)" : "rgba(24,24,27,0.34)";
  const decls = [
    `--sc-bus-0: ${ink};`,
    `--sc-bus-1: ${mid};`,
    `--sc-bus-2: ${soft};`,
    `--sc-bus-3: ${ink};`,
    `--sc-bus-4: ${mid};`,
    `--sc-bus-5: ${soft};`,
    `--sc-tone-warn-fill: ${pill};`,
    `--sc-tone-warn-stroke: ${ink};`,
    `--sc-tone-warn-text: ${ink};`,
    `--sc-tone-warn-pill: ${pill};`,
    `--sc-tone-warn-tag: ${tag};`,
    `--sc-tone-closed-fill: ${fill};`,
    `--sc-tone-closed-stroke: ${mid};`,
    `--sc-tone-closed-text: ${mid};`,
    `--sc-tone-closed-pill: ${pill};`,
    `--sc-tone-closed-tag: ${tag};`,
    `--sc-badge-fill: ${pill};`,
    `--sc-badge-stroke: ${mid};`,
    `--sc-badge-text: ${ink};`,
  ];
  for (let i = 0; i < phases.length; i++) {
    const p = phases[i];
    const stroke = i % 2 === 0 ? ink : mid;
    const pFill = i % 2 === 0 ? fill : dark ? "#202024" : "#fafafa";
    decls.push(
      `--sc-phase-${p}-fill: ${pFill};`,
      `--sc-phase-${p}-stroke: ${stroke};`,
      `--sc-phase-${p}-sub: ${soft};`,
      `--sc-phase-${p}-pill: ${pill};`,
      `--sc-phase-${p}-tag: ${tag};`,
    );
  }
  return decls;
}

export function themeProfileSvgCss(rootId: string, profile?: ThemeProfile): string {
  if (!profile || (!profile.light && !profile.dark)) return "";
  const lines: string[] = [];
  const isMono = profile.name === "paper-mono";
  const lightDecls = [...svgVarsBlock(profile.light), ...(isMono ? monoSvgOverrides(false) : [])];
  if (lightDecls.length) {
    lines.push(`#${rootId} { ${lightDecls.join(" ")} }`);
    lines.push(`#${rootId}[data-theme="light"] { ${lightDecls.join(" ")} }`);
  }
  const darkDecls = [...svgVarsBlock(profile.dark), ...(isMono ? monoSvgOverrides(true) : [])];
  if (darkDecls.length) {
    lines.push(`@media (prefers-color-scheme: dark) { #${rootId}:not([data-theme="light"]) { ${darkDecls.join(" ")} } }`);
    lines.push(`#${rootId}[data-theme="dark"] { ${darkDecls.join(" ")} }`);
  }
  return lines.join("\n");
}

function htmlVarsBlock(t: ThemeTokens | undefined): string[] {
  if (!t) return [];
  const decls: string[] = [];
  if (t.paper) decls.push(`--color-paper: ${t.paper};`);
  if (t.paperBorder) decls.push(`--color-rule: ${t.paperBorder};`);
  if (t.grid) decls.push(`--color-paper-2: ${t.grid};`);
  if (t.card) decls.push(`--color-card: ${t.card};`);
  if (t.ink) decls.push(`--color-ink: ${t.ink};`);
  if (t.muted) decls.push(`--color-muted: ${t.muted};`);
  if (t.soft) decls.push(`--color-soft: ${t.soft};`);
  if (t.accent) decls.push(`--color-accent: ${t.accent};`);
  if (t.accentTint) decls.push(`--color-accent-tint: ${t.accentTint};`);
  if (t.link) decls.push(`--color-link: ${t.link};`);
  if (t.fontSans) decls.push(`--font-sans: ${t.fontSans};`);
  if (t.fontMono) decls.push(`--font-mono: ${t.fontMono};`);
  return decls;
}

export function themeProfileHtmlCss(profile?: ThemeProfile): string {
  if (!profile || (!profile.light && !profile.dark)) return "";
  const lines: string[] = [];
  const lightDecls = htmlVarsBlock(profile.light);
  if (lightDecls.length) {
    lines.push(`:root, :root[data-theme="light"] { ${lightDecls.join(" ")} }`);
  }
  const darkDecls = htmlVarsBlock(profile.dark);
  if (darkDecls.length) {
    lines.push(`@media (prefers-color-scheme: dark) { :root:not([data-theme="light"]) { ${darkDecls.join(" ")} } }`);
    lines.push(`:root[data-theme="dark"] { ${darkDecls.join(" ")} }`);
  }
  return lines.join("\n    ");
}
