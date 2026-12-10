export type { EdgeStyle, LayoutDensity, LayoutMode, RenderOptions, ThemeProfile, ThemeTokens, ThemeMode } from "../profiles.ts";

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

export type Rect = { x: number; y: number; w: number; h: number };
export type Seg = { x1: number; y1: number; x2: number; y2: number };
export type Side = "left" | "right" | "top" | "bottom";

export type LayoutNode = EditorialNode & {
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

export type EdgeKind =
  | "self"
  | "sameRankAdjacent"
  | "sameRankNonAdjacent"
  | "adjacent"
  | "bus";

export type ClassEdge = {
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

export type EdgeRoute = {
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

export type PaletteEntry = {
  fill: string;
  stroke: string;
  text: string;
  accent: string;
  subText: string;
  pillFill: string;
  tagStroke: string;
  cssClass: string;
};

export type SectionTopology = {
  nodeCount: number;
  edgeCount: number;
  maxRank: number;
  zoneCount: number;
  maxZoneDepth: number;
  backEdgeCount: number;
};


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
