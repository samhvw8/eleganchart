import type {
  EditorialEdge,
  EditorialLegendItem,
  EditorialNode,
  EditorialPage,
  EditorialPhaseColor,
  EditorialSection,
  EditorialTone,
} from "../core/editorial-svg.ts";

export type ParsedJsonInput =
  | { kind: "section"; section: EditorialSection }
  | { kind: "page"; page: EditorialPage };

const PHASE_LABEL_FALLBACK: Record<EditorialPhaseColor, string> = {
  tan: "Phase A",
  blue: "Phase B",
  teal: "Phase C",
  purple: "Phase D",
  yellow: "Phase E",
  orange: "Phase F",
  pink: "Phase G",
};

export function inferSectionLegend(section: EditorialSection): EditorialLegendItem[] {
  const legend: EditorialLegendItem[] = [];
  if (section.nodes.some((n) => n.start)) {
    legend.push({ label: "Initial state", tone: "default", kind: "start" });
  }
  if (section.nodes.some((n) => n.end)) {
    legend.push({ label: "Terminal state", tone: "default", kind: "end" });
  }
  const seenPhases = new Set<EditorialPhaseColor>();
  let hasUncoloredDefault = false;
  for (const n of section.nodes) {
    const isHealthy = n.tone === undefined || n.tone === "default" || n.tone === "muted";
    if (n.phaseColor && isHealthy) {
      if (!seenPhases.has(n.phaseColor)) {
        seenPhases.add(n.phaseColor);
        const subLabel = n.sublabel ?? n.sublabelLines?.[0];
        legend.push({
          label: subLabel || PHASE_LABEL_FALLBACK[n.phaseColor],
          tone: "default",
          phaseColor: n.phaseColor,
        });
      }
    } else if (isHealthy) {
      hasUncoloredDefault = true;
    }
  }
  if (hasUncoloredDefault || (!seenPhases.size && section.nodes.some((n) => !n.tone || n.tone === "default"))) {
    legend.push({ label: "State", tone: "default" });
  }
  if (section.edges.some((e) => e.tone === "link")) {
    legend.push({ label: "Highlighted path", tone: "link", kind: "edge", thick: true });
  }
  if (section.nodes.some((n) => n.tone === "warn")) {
    legend.push({ label: "Warning", tone: "warn" });
  }
  if (section.nodes.some((n) => n.tone === "focal")) {
    legend.push({ label: "Focal / error", tone: "focal" });
  }
  if (section.nodes.some((n) => n.tone === "closed")) {
    legend.push({ label: "Closed / verified", tone: "closed" });
  }
  return legend;
}

function normalizeSection(raw: Record<string, unknown>, label: string): EditorialSection {
  if (!Array.isArray(raw.nodes)) {
    throw new Error(`${label}: expected a "nodes" array.`);
  }
  if (!Array.isArray(raw.edges)) {
    throw new Error(`${label}: expected an "edges" array.`);
  }
  const nodes: EditorialNode[] = raw.nodes.map((item, idx) => {
    if (!item || typeof item !== "object") {
      throw new Error(`${label}: nodes[${idx}] must be an object.`);
    }
    const n = item as Record<string, unknown>;
    if (typeof n.id !== "string" || !n.id.trim()) {
      throw new Error(`${label}: nodes[${idx}].id must be a non-empty string.`);
    }
    return {
      ...(n as EditorialNode),
      label: typeof n.label === "string" && n.label.trim() ? n.label : n.id,
    };
  });

  const nodeIds = new Set(nodes.map((n) => n.id));
  const edges: EditorialEdge[] = raw.edges.map((item, idx) => {
    if (!item || typeof item !== "object") {
      throw new Error(`${label}: edges[${idx}] must be an object.`);
    }
    const e = item as Record<string, unknown>;
    if (typeof e.from !== "string" || typeof e.to !== "string") {
      throw new Error(`${label}: edges[${idx}] must have string "from" and "to".`);
    }
    if (!nodeIds.has(e.from) || !nodeIds.has(e.to)) {
      throw new Error(
        `${label}: edges[${idx}] (${e.from} -> ${e.to}) references an undeclared node id.`,
      );
    }
    return e as EditorialEdge;
  });

  const dir = raw.direction === "TD" ? "TD" : "LR";
  const sec: EditorialSection = {
    id: typeof raw.id === "string" && raw.id ? raw.id : "diagram",
    title: typeof raw.title === "string" ? raw.title : undefined,
    subtitle: typeof raw.subtitle === "string" ? raw.subtitle : undefined,
    direction: dir,
    nodes,
    edges,
    legend: Array.isArray(raw.legend) ? (raw.legend as EditorialLegendItem[]) : [],
  };
  if (!Array.isArray(raw.legend)) {
    sec.legend = inferSectionLegend(sec);
  }
  return sec;
}

export function parseJsonInput(raw: string): ParsedJsonInput {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (error) {
    throw new Error(`Invalid JSON input: ${(error as Error).message}`);
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw new Error("JSON input must be an object describing either a section ({ nodes, edges }) or a page ({ sections, metrics, ... }).");
  }
  const obj = parsed as Record<string, unknown>;
  if (Array.isArray(obj.sections)) {
    if (!obj.sections.length) {
      throw new Error('JSON page input: "sections" array must not be empty.');
    }
    const sections = obj.sections.map((s, i) => {
      if (!s || typeof s !== "object" || Array.isArray(s)) {
        throw new Error(`JSON page input: sections[${i}] must be an object.`);
      }
      return normalizeSection(s as Record<string, unknown>, `sections[${i}]`);
    });
    const page: EditorialPage = {
      title: typeof obj.title === "string" && obj.title ? obj.title : "Diagram",
      eyebrow: typeof obj.eyebrow === "string" ? obj.eyebrow : "ELEGANCHART",
      subtitle: typeof obj.subtitle === "string" ? obj.subtitle : "",
      metrics: Array.isArray(obj.metrics) ? (obj.metrics as EditorialPage["metrics"]) : [],
      sections,
      cardsHeading: typeof obj.cardsHeading === "string" ? obj.cardsHeading : undefined,
      cardsMeta: typeof obj.cardsMeta === "string" ? obj.cardsMeta : undefined,
      cards: Array.isArray(obj.cards) ? (obj.cards as EditorialPage["cards"]) : undefined,
      ledgerHeading: typeof obj.ledgerHeading === "string" ? obj.ledgerHeading : undefined,
      ledgerMeta: typeof obj.ledgerMeta === "string" ? obj.ledgerMeta : undefined,
      ledger: Array.isArray(obj.ledger) ? (obj.ledger as EditorialPage["ledger"]) : undefined,
      notesHeading: typeof obj.notesHeading === "string" ? obj.notesHeading : undefined,
      notes: Array.isArray(obj.notes) ? (obj.notes as string[]) : undefined,
      transitionsHeading:
        typeof obj.transitionsHeading === "string" ? obj.transitionsHeading : undefined,
      footerLeft: typeof obj.footerLeft === "string" ? obj.footerLeft : "Generated by eleganchart",
      footerRight: typeof obj.footerRight === "string" ? obj.footerRight : "Offline self-contained",
    };
    return { kind: "page", page };
  }

  return {
    kind: "section",
    section: normalizeSection(obj, "JSON diagram"),
  };
}
