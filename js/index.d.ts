export type InputFormat = "auto" | "mermaid" | "json" | "dot" | "d2" | "puml" | "excalidraw";
export type OutputFormat = "svg" | "html" | "excalidraw" | "drafftink" | "drawio" | "text" | "ascii";
export type LayoutMode = "auto" | "flow" | "bands" | "columns" | "atlas" | "organic";
export type EdgeStyle = "rounded" | "sharp" | "curved";
export type MotionMode = "off" | "hover" | "flow";
export type LayoutDensity = "compact" | "balanced" | "spacious";
export type ThemeMode = "auto" | "light" | "dark";
export type PresentationTarget = "auto" | "report" | "slides" | "doc" | "print" | "wide" | "dark";

export interface RenderOptions {
  from?: InputFormat;
  format?: OutputFormat;
  preset?: string;
  layout?: LayoutMode;
  edgeStyle?: EdgeStyle;
  density?: LayoutDensity;
  motion?: MotionMode;
  theme?: ThemeMode;
  target?: PresentationTarget;
  profile?: string | Record<string, unknown>;
}

export interface Diagnostic {
  line: number | null;
  column: number | null;
  severity: "error" | "warning";
  message: string;
  snippet: string | null;
}

export interface ResilientRenderResult {
  ok: boolean;
  recovered: boolean;
  cached?: boolean;
  family: string | null;
  title: string | null;
  output: string | null;
  diagnostics: Diagnostic[];
  durationMs: number;
}

export interface PresetCatalog {
  presets: Array<Record<string, unknown>>;
  profiles: string[];
  densities: LayoutDensity[];
  layouts: LayoutMode[];
  edgeStyles: EdgeStyle[];
  motions: MotionMode[];
  targets: PresentationTarget[];
}

export interface IncrementalRenderer {
  render(input: string, options?: RenderOptions): Promise<ResilientRenderResult>;
  clearCache(): void;
  dispose(): void;
}

export function init(wasmInput?: RequestInfo | URL | Response | BufferSource | WebAssembly.Module): Promise<unknown>;
export function render(input: string, options?: RenderOptions): Promise<string>;
export function renderSvg(input: string, options?: Omit<RenderOptions, "format">): Promise<string>;
export function renderHtml(input: string, options?: Omit<RenderOptions, "format">): Promise<string>;
export function renderResilient(input: string, options?: RenderOptions): Promise<ResilientRenderResult>;
export function recommend(input: string, target?: PresentationTarget): Promise<Record<string, unknown>>;
export function compareHtml(input: string, target?: PresentationTarget): Promise<string>;
export function listPresets(): Promise<PresetCatalog>;
export function createIncrementalRenderer(): Promise<IncrementalRenderer>;
