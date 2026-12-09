import fs from "node:fs";
import path from "node:path";

export type ThemeMode = "auto" | "light" | "dark";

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
};

export function resolveThemeProfile(spec: string | ThemeProfile | undefined): ThemeProfile | undefined {
  if (!spec) return undefined;
  if (typeof spec !== "string") return spec;
  const key = spec.trim();
  if (!key || key === "default") return BUILTIN_PROFILES.default;
  if (key in BUILTIN_PROFILES) return BUILTIN_PROFILES[key];
  const looksLikePath = key.endsWith(".json") || key.includes("/") || key.includes("\\");
  if (!looksLikePath || !fs.existsSync(key)) {
    throw new Error(
      `Unknown theme profile "${key}". Use one of [${Object.keys(BUILTIN_PROFILES).join(", ")}] or a path to a .json profile file.`,
    );
  }
  const abs = path.resolve(key);
  let parsed: unknown;
  try {
    parsed = JSON.parse(fs.readFileSync(abs, "utf8"));
  } catch (error) {
    throw new Error(`Invalid JSON in theme profile ${abs}: ${(error as Error).message}`);
  }
  if (!parsed || typeof parsed !== "object" || typeof (parsed as { name?: unknown }).name !== "string") {
    throw new Error(`Theme profile ${abs} must be a JSON object with a string "name" field.`);
  }
  return parsed as ThemeProfile;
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

export function themeProfileSvgCss(rootId: string, profile?: ThemeProfile): string {
  if (!profile || (!profile.light && !profile.dark)) return "";
  const lines: string[] = [];
  const lightDecls = svgVarsBlock(profile.light);
  if (lightDecls.length) {
    lines.push(`#${rootId} { ${lightDecls.join(" ")} }`);
    lines.push(`#${rootId}[data-theme="light"] { ${lightDecls.join(" ")} }`);
  }
  const darkDecls = svgVarsBlock(profile.dark);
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
