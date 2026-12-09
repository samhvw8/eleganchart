import type {
  EditorialEdge,
  EditorialLegendItem,
  EditorialNode,
  EditorialPhaseColor,
  EditorialSection,
  EditorialTone,
} from "../core/editorial-svg.ts";

export type MermaidParseOptions = {
  direction?: "LR" | "TD";
  title?: string;
};

const VALID_PHASES = new Set<EditorialPhaseColor>([
  "blue",
  "teal",
  "tan",
  "purple",
  "yellow",
  "orange",
  "pink",
]);

const VALID_TONES = new Set<EditorialTone>([
  "default",
  "muted",
  "focal",
  "warn",
  "link",
  "closed",
]);

function stripQuotes(s: string): string {
  const t = s.trim();
  if (t.length >= 2 && ((t.startsWith('"') && t.endsWith('"')) || (t.startsWith("'") && t.endsWith("'")))) {
    return t.slice(1, -1).trim();
  }
  return t;
}

function splitCommaItems(spec: string): string[] {
  const out: string[] = [];
  let cur = "";
  let quote: string | null = null;
  for (let i = 0; i < spec.length; i++) {
    const ch = spec[i];
    if (quote) {
      cur += ch;
      if (ch === quote) quote = null;
      continue;
    }
    if (ch === '"' || ch === "'") {
      quote = ch;
      cur += ch;
      continue;
    }
    if (ch === ",") {
      if (cur.trim()) out.push(cur.trim());
      cur = "";
      continue;
    }
    cur += ch;
  }
  if (cur.trim()) out.push(cur.trim());
  return out;
}

type NodeDraft = EditorialNode & { orderHint: number };

class GraphBuilder {
  readonly nodes = new Map<string, NodeDraft>();
  readonly edges: EditorialEdge[] = [];
  readonly phaseLabels = new Map<EditorialPhaseColor, string>();
  title?: string;
  direction: "LR" | "TD";

  constructor(direction: "LR" | "TD" = "LR") {
    this.direction = direction;
  }

  ensureNode(id: string, zone?: string): NodeDraft {
    const key = id.trim();
    let n = this.nodes.get(key);
    if (!n) {
      n = { id: key, label: key, orderHint: this.nodes.size, zone };
      this.nodes.set(key, n);
    } else if (zone && !n.zone) {
      n.zone = zone;
    }
    return n;
  }

  applyDirective(body: string, lineNo: number): void {
    const m = body.match(/^([a-zA-Z]+)\s*:\s*(.+)$/);
    if (!m) return;
    const key = m[1].toLowerCase();
    const val = m[2].trim();

    if (key === "title") {
      this.title = stripQuotes(val);
      return;
    }
    if (key === "start") {
      for (const id of splitCommaItems(val)) {
        this.ensureNode(id).start = true;
      }
      return;
    }
    if (key === "end" || key === "terminal") {
      for (const id of splitCommaItems(val)) {
        this.ensureNode(id).end = true;
      }
      return;
    }
    if (key === "phase") {
      for (const item of splitCommaItems(val)) {
        const eq = item.indexOf("=");
        if (eq <= 0) {
          throw new Error(`Line ${lineNo}: invalid %% phase directive "${item}" (expected id=color[:Label]).`);
        }
        const id = item.slice(0, eq).trim();
        const rhs = item.slice(eq + 1).trim();
        const colon = rhs.indexOf(":");
        const colorRaw = (colon >= 0 ? rhs.slice(0, colon) : rhs).trim().toLowerCase();
        const phaseLabel = colon >= 0 ? stripQuotes(rhs.slice(colon + 1)) : undefined;
        if (!VALID_PHASES.has(colorRaw as EditorialPhaseColor)) {
          throw new Error(
            `Line ${lineNo}: unknown phase color "${colorRaw}". Expected one of [${[...VALID_PHASES].join(", ")}].`,
          );
        }
        const color = colorRaw as EditorialPhaseColor;
        const n = this.ensureNode(id);
        n.phaseColor = color;
        if (phaseLabel) {
          this.phaseLabels.set(color, phaseLabel);
          if (!n.sublabel && !n.sublabelLines?.length) n.sublabel = phaseLabel;
        }
      }
      return;
    }
    if (key === "tone") {
      for (const item of splitCommaItems(val)) {
        const eq = item.indexOf("=");
        if (eq <= 0) {
          throw new Error(`Line ${lineNo}: invalid %% tone directive "${item}" (expected id=tone).`);
        }
        const id = item.slice(0, eq).trim();
        const toneRaw = item.slice(eq + 1).trim().toLowerCase();
        if (!VALID_TONES.has(toneRaw as EditorialTone)) {
          throw new Error(
            `Line ${lineNo}: unknown tone "${toneRaw}". Expected one of [${[...VALID_TONES].join(", ")}].`,
          );
        }
        this.ensureNode(id).tone = toneRaw as EditorialTone;
      }
      return;
    }
    if (key === "tag") {
      for (const item of splitCommaItems(val)) {
        const eq = item.indexOf("=");
        if (eq <= 0) {
          throw new Error(`Line ${lineNo}: invalid %% tag directive "${item}" (expected id=TAG).`);
        }
        const id = item.slice(0, eq).trim();
        const tag = stripQuotes(item.slice(eq + 1));
        this.ensureNode(id).tag = tag;
      }
      return;
    }
    if (key === "badge" || key === "badges") {
      for (const item of splitCommaItems(val)) {
        const eq = item.indexOf("=");
        if (eq <= 0) {
          throw new Error(`Line ${lineNo}: invalid %% badge directive "${item}" (expected id=R1|R2).`);
        }
        const id = item.slice(0, eq).trim();
        const badges = item
          .slice(eq + 1)
          .split(/[|+]/)
          .map((s) => s.trim())
          .filter(Boolean);
        this.ensureNode(id).badges = badges;
      }
    }
  }

  build(opts?: MermaidParseOptions): EditorialSection {
    const dir = opts?.direction ?? this.direction;
    const title = opts?.title ?? this.title;
    const nodes: EditorialNode[] = [...this.nodes.values()]
      .sort((a, b) => a.orderHint - b.orderHint)
      .map(({ orderHint: _oh, ...rest }) => rest);

    if (!nodes.length) {
      throw new Error("Mermaid diagram contains zero nodes.");
    }

    const legend: EditorialLegendItem[] = [];
    if (nodes.some((n) => n.start)) {
      legend.push({ label: "Initial state", tone: "default", kind: "start" });
    }
    if (nodes.some((n) => n.end)) {
      legend.push({ label: "Terminal state", tone: "default", kind: "end" });
    }

    const usedPhases = new Set<EditorialPhaseColor>();
    let hasPlainState = false;
    for (const n of nodes) {
      const healthy = !n.tone || n.tone === "default" || n.tone === "muted";
      if (n.phaseColor && healthy) {
        if (!usedPhases.has(n.phaseColor)) {
          usedPhases.add(n.phaseColor);
          legend.push({
            label:
              this.phaseLabels.get(n.phaseColor) ??
              n.sublabel ??
              `${n.phaseColor[0].toUpperCase()}${n.phaseColor.slice(1)} phase`,
            tone: "default",
            phaseColor: n.phaseColor,
          });
        }
      } else if (healthy) {
        hasPlainState = true;
      }
    }
    if (hasPlainState || !usedPhases.size) {
      legend.push({ label: "State", tone: "default" });
    }
    if (this.edges.some((e) => e.tone === "link")) {
      legend.push({ label: "Critical path", tone: "link", kind: "edge", thick: true });
    }
    if (nodes.some((n) => n.tone === "warn")) {
      legend.push({ label: "Warning", tone: "warn" });
    }
    if (nodes.some((n) => n.tone === "focal")) {
      legend.push({ label: "Error / focal", tone: "focal" });
    }
    if (nodes.some((n) => n.tone === "closed")) {
      legend.push({ label: "Verified / closed", tone: "closed" });
    }

    return {
      id: "mermaid",
      title,
      subtitle: `${nodes.length} nodes · ${this.edges.length} edges · Mermaid`,
      direction: dir,
      nodes,
      edges: this.edges,
      legend,
    };
  }
}

function parseFlowNodeToken(
  rawToken: string,
  builder: GraphBuilder,
  zone?: string,
  lineNo = 0,
): string {
  const t = rawToken.trim();
  if (!t) {
    throw new Error(`Line ${lineNo}: empty node reference.`);
  }
  const patterns: RegExp[] = [
    /^([A-Za-z_][A-Za-z0-9_.-]*)\(\[(.+)\]\)$/, // id([pill])
    /^([A-Za-z_][A-Za-z0-9_.-]*)\(\((.+)\)\)$/, // id((circle))
    /^([A-Za-z_][A-Za-z0-9_.-]*)\[\[(.+)\]\]$/, // id[[subroutine]]
    /^([A-Za-z_][A-Za-z0-9_.-]*)\[\((.+)\)\]$/, // id[(db)]
    /^([A-Za-z_][A-Za-z0-9_.-]*)\[(.+)\]$/, // id[box]
    /^([A-Za-z_][A-Za-z0-9_.-]*)\((.+)\)$/, // id(round)
    /^([A-Za-z_][A-Za-z0-9_.-]*)\{(.+)\}$/, // id{diamond}
  ];
  for (const re of patterns) {
    const m = t.match(re);
    if (m) {
      const id = m[1];
      const lbl = stripQuotes(m[2]);
      const n = builder.ensureNode(id, zone);
      if (lbl) n.label = lbl;
      return id;
    }
  }
  const bare = t.match(/^([A-Za-z_][A-Za-z0-9_.-]*)$/);
  if (bare) {
    builder.ensureNode(bare[1], zone);
    return bare[1];
  }
  throw new Error(`Line ${lineNo}: unsupported flowchart node syntax "${t}".`);
}

function splitFlowEdgeChain(
  line: string,
  lineNo: number,
): Array<{ left: string; op: string; label?: string }> & { tail?: string } {
  // Parse chains like: A[Start] --> B(Next) -->|ok| C{Done} or A -- step --> B
  const re =
    /\s+(?:(-->|-.->|==>)(?:\|([^|]+)\|)?|--\s+([^>]+?)\s+-->|-\.\s+([^>]+?)\s+\.->|==\s+([^>]+?)\s+==>)\s+/g;
  const parts: Array<{ left: string; op: string; label?: string }> & { tail?: string } = [];
  let lastIndex = 0;
  for (const m of line.matchAll(re)) {
    const idx = m.index ?? 0;
    const left = line.slice(lastIndex, idx).trim();
    const rawOp = m[1] ?? (m[4] ? "-.->" : m[5] ? "==>" : "-->");
    const label = m[2] ?? m[3] ?? m[4] ?? m[5];
    parts.push({ left, op: rawOp, label: label ? stripQuotes(label) : undefined });
    lastIndex = idx + m[0].length;
  }
  if (!parts.length) return parts;
  parts.tail = line.slice(lastIndex).trim();
  if (!parts.tail) {
    throw new Error(`Line ${lineNo}: trailing arrow with missing target node in "${line}".`);
  }
  return parts;
}

function parseStateDiagram(
  lines: string[],
  startLineIdx: number,
  opts?: MermaidParseOptions,
): EditorialSection {
  const b = new GraphBuilder("LR");
  const zoneStack: string[] = [];
  const curZone = () => (zoneStack.length ? zoneStack[zoneStack.length - 1] : undefined);

  for (let i = startLineIdx; i < lines.length; i++) {
    const lineNo = i + 1;
    const raw = lines[i].trim();
    if (!raw) continue;
    if (raw.startsWith("%%")) {
      b.applyDirective(raw.slice(2).trim(), lineNo);
      continue;
    }

    // Inline trailing %% comment
    const commentCut = raw.replace(/\s+%%.*$/, "").trim();
    if (!commentCut) continue;

    if (commentCut === "}") {
      if (!zoneStack.length) {
        throw new Error(`Line ${lineNo}: unmatched closing brace "}".`);
      }
      zoneStack.pop();
      continue;
    }

    const dirMatch = commentCut.match(/^direction\s+(LR|TD|TB|RL)$/i);
    if (dirMatch) {
      const d = dirMatch[1].toUpperCase();
      b.direction = d === "TD" || d === "TB" ? "TD" : "LR";
      continue;
    }

    // state "Label" as id {   OR   state id {
    const zoneAsMatch = commentCut.match(/^state\s+"([^"]+)"\s+as\s+[A-Za-z_][A-Za-z0-9_.-]*\s*\{$/);
    if (zoneAsMatch) {
      zoneStack.push(zoneAsMatch[1].trim());
      continue;
    }
    const zoneSimpleMatch = commentCut.match(/^state\s+(.+?)\s*\{$/);
    if (zoneSimpleMatch) {
      zoneStack.push(stripQuotes(zoneSimpleMatch[1]));
      continue;
    }

    // state "Display Label" as id
    const stateAsMatch = commentCut.match(/^state\s+(.+?)\s+as\s+([A-Za-z_][A-Za-z0-9_.-]*)$/i);
    if (stateAsMatch) {
      const label = stripQuotes(stateAsMatch[1]);
      const id = stateAsMatch[2];
      const n = b.ensureNode(id, curZone());
      n.label = label;
      continue;
    }

    // Edge: u --> v [: label]   OR   u -.-> v [: label]   OR   u ==> v [: label]
    const edgeMatch = commentCut.match(
      /^(\[\*\]|[A-Za-z_][A-Za-z0-9_.-]*)\s+(-->|-.->|==>)\s+(\[\*\]|[A-Za-z_][A-Za-z0-9_.-]*)(?:\s*:\s*(.+))?$/,
    );
    if (edgeMatch) {
      const [, fromTok, op, toTok, lblRaw] = edgeMatch;
      const lbl = lblRaw ? stripQuotes(lblRaw) : undefined;
      if (fromTok === "[*]" && toTok === "[*]") {
        throw new Error(`Line ${lineNo}: invalid transition "[*] --> [*]".`);
      }
      if (fromTok === "[*]") {
        b.ensureNode(toTok, curZone()).start = true;
        continue;
      }
      if (toTok === "[*]") {
        b.ensureNode(fromTok, curZone()).end = true;
        continue;
      }
      b.ensureNode(fromTok, curZone());
      b.ensureNode(toTok, curZone());
      b.edges.push({
        from: fromTok,
        to: toTok,
        label: lbl,
        dashed: op === "-.->",
        thick: op === "==>",
        tone: op === "==>" ? "link" : undefined,
      });
      continue;
    }

    // State subtitle / description: id : subtitle
    const descMatch = commentCut.match(/^([A-Za-z_][A-Za-z0-9_.-]*)\s*:\s*(.+)$/);
    if (descMatch) {
      const [, id, sub] = descMatch;
      const n = b.ensureNode(id, curZone());
      const cleanSub = stripQuotes(sub);
      if (cleanSub) {
        n.sublabelLines = [...(n.sublabelLines ?? []), cleanSub];
      }
      continue;
    }

    throw new Error(
      `Line ${lineNo}: unsupported stateDiagram syntax "${commentCut}". Check node IDs, arrows (-->, -.->, ==>), or %% directives.`,
    );
  }

  if (zoneStack.length) {
    throw new Error(`Unclosed state block "${zoneStack[zoneStack.length - 1]}" (missing "}").`);
  }
  return b.build(opts);
}

function parseFlowchart(
  lines: string[],
  startLineIdx: number,
  headerDir: "LR" | "TD",
  opts?: MermaidParseOptions,
): EditorialSection {
  const b = new GraphBuilder(headerDir);
  const zoneStack: string[] = [];
  const curZone = () => (zoneStack.length ? zoneStack[zoneStack.length - 1] : undefined);

  for (let i = startLineIdx; i < lines.length; i++) {
    const lineNo = i + 1;
    const raw = lines[i].trim();
    if (!raw) continue;
    if (raw.startsWith("%%")) {
      b.applyDirective(raw.slice(2).trim(), lineNo);
      continue;
    }
    const clean = raw.replace(/\s+%%.*$/, "").trim();
    if (!clean) continue;

    if (/^end$/i.test(clean)) {
      if (!zoneStack.length) {
        throw new Error(`Line ${lineNo}: unmatched "end" outside any subgraph.`);
      }
      zoneStack.pop();
      continue;
    }

    const sgBracket = clean.match(/^subgraph\s+[A-Za-z_][A-Za-z0-9_.-]*\s*\[(.+)\]$/i);
    if (sgBracket) {
      zoneStack.push(stripQuotes(sgBracket[1]));
      continue;
    }
    const sgPlain = clean.match(/^subgraph\s+(.+)$/i);
    if (sgPlain) {
      zoneStack.push(stripQuotes(sgPlain[1]));
      continue;
    }

    const dirMatch = clean.match(/^direction\s+(LR|TD|TB|RL)$/i);
    if (dirMatch) {
      const d = dirMatch[1].toUpperCase();
      b.direction = d === "TD" || d === "TB" ? "TD" : "LR";
      continue;
    }

    const chain = splitFlowEdgeChain(clean, lineNo);
    if (chain.length && chain.tail) {
      const ids: string[] = [];
      for (const step of chain) {
        ids.push(parseFlowNodeToken(step.left, b, curZone(), lineNo));
      }
      ids.push(parseFlowNodeToken(chain.tail, b, curZone(), lineNo));

      for (let k = 0; k < chain.length; k++) {
        const op = chain[k].op;
        b.edges.push({
          from: ids[k],
          to: ids[k + 1],
          label: chain[k].label,
          dashed: op === "-.->",
          thick: op === "==>",
          tone: op === "==>" ? "link" : undefined,
        });
      }
      continue;
    }

    // Standalone node declaration: id[Label] or id(Label)
    parseFlowNodeToken(clean, b, curZone(), lineNo);
  }

  if (zoneStack.length) {
    throw new Error(`Unclosed subgraph "${zoneStack[zoneStack.length - 1]}" (missing "end").`);
  }
  return b.build(opts);
}

export function parseMermaid(input: string, opts?: MermaidParseOptions): EditorialSection {
  const lines = input.replace(/\r\n?/g, "\n").split("\n");
  let headerIdx = -1;
  const leadingDirectives: Array<{ body: string; lineNo: number }> = [];

  for (let i = 0; i < lines.length; i++) {
    const trimmed = lines[i].trim();
    if (!trimmed) continue;
    if (trimmed.startsWith("%%")) {
      leadingDirectives.push({ body: trimmed.slice(2).trim(), lineNo: i + 1 });
      continue;
    }
    headerIdx = i;
    break;
  }

  if (headerIdx < 0) {
    throw new Error("Mermaid input is empty (expected stateDiagram-v2 or flowchart LR|TD header).");
  }

  const header = lines[headerIdx].trim();
  const futureTypes = [
    "sequenceDiagram",
    "erDiagram",
    "classDiagram",
    "gantt",
    "gitGraph",
    "journey",
    "pie",
    "quadrantChart",
  ];
  const matchedFuture = futureTypes.find((ft) => header.toLowerCase().startsWith(ft.toLowerCase()));
  if (matchedFuture) {
    throw new Error(
      `Line ${headerIdx + 1}: "${matchedFuture}" is not yet supported in Phase 1. Currently supported headers: stateDiagram-v2, stateDiagram, flowchart LR|TD, graph LR|TD.`,
    );
  }

  let section: EditorialSection;
  if (/^stateDiagram(?:-v2)?$/i.test(header)) {
    section = parseStateDiagram(lines, headerIdx + 1, opts);
  } else {
    const flowMatch = header.match(/^(?:flowchart|graph)(?:\s+(LR|TD|TB|RL))?$/i);
    if (!flowMatch) {
      throw new Error(
        `Line ${headerIdx + 1}: unsupported Mermaid header "${header}". Use stateDiagram-v2 or flowchart LR|TD.`,
      );
    }
    const rawDir = (flowMatch[1] ?? "TD").toUpperCase();
    const dir: "LR" | "TD" = rawDir === "TD" || rawDir === "TB" ? "TD" : "LR";
    section = parseFlowchart(lines, headerIdx + 1, dir, opts);
  }

  // Apply any %% directives written above the header
  if (leadingDirectives.length) {
    const replay = new GraphBuilder(section.direction);
    replay.title = section.title;
    for (const n of section.nodes) {
      replay.nodes.set(n.id, { ...n, orderHint: replay.nodes.size });
    }
    replay.edges.push(...section.edges);
    for (const d of leadingDirectives) replay.applyDirective(d.body, d.lineNo);
    return replay.build(opts);
  }

  return section;
}
