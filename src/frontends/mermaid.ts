import type {
  EditorialEdge,
  EditorialLegendItem,
  EditorialNode,
  EditorialNodeShape,
  EditorialPhaseColor,
  EditorialSection,
  EditorialTone,
} from "../core/editorial-svg.ts";
import type { ErDiagram, ErEntity, ErField, ErRelation } from "../core/er-svg.ts";
import type { SequenceDiagram, SequenceEvent, SequenceParticipant } from "../core/sequence-svg.ts";
import type { TimelineDiagram, TimelineSection } from "../core/timeline-svg.ts";

export type ParsedMermaidDiagram =
  | { family: "graph"; section: EditorialSection }
  | { family: "sequence"; diagram: SequenceDiagram }
  | { family: "er"; diagram: ErDiagram }
  | { family: "timeline"; diagram: TimelineDiagram };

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

const VALID_SHAPES = new Set<EditorialNodeShape>([
  "box",
  "person",
  "database",
  "queue",
  "diamond",
  "hexagon",
  "subroutine",
  "circle",
  "external",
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
      return;
    }
    if (key === "shape") {
      for (const item of splitCommaItems(val)) {
        const eq = item.indexOf("=");
        if (eq <= 0) {
          throw new Error(`Line ${lineNo}: invalid %% shape directive "${item}" (expected id=shape).`);
        }
        const id = item.slice(0, eq).trim();
        const shapeRaw = item.slice(eq + 1).trim().toLowerCase();
        if (!VALID_SHAPES.has(shapeRaw as EditorialNodeShape)) {
          throw new Error(
            `Line ${lineNo}: unknown shape "${shapeRaw}". Expected one of [${[...VALID_SHAPES].join(", ")}].`,
          );
        }
        this.ensureNode(id).shape = shapeRaw as EditorialNodeShape;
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
  const patterns: Array<{ re: RegExp; shape?: EditorialNodeShape }> = [
    { re: /^([A-Za-z_][A-Za-z0-9_.-]*)\(\[(.+)\]\)$/, shape: "queue" }, // id([pill/queue])
    { re: /^([A-Za-z_][A-Za-z0-9_.-]*)\(\((.+)\)\)$/, shape: "circle" }, // id((circle))
    { re: /^([A-Za-z_][A-Za-z0-9_.-]*)\[\[(.+)\]\]$/, shape: "subroutine" }, // id[[subroutine]]
    { re: /^([A-Za-z_][A-Za-z0-9_.-]*)\[\((.+)\)\]$/, shape: "database" }, // id[(db)]
    { re: /^([A-Za-z_][A-Za-z0-9_.-]*)\{\{(.+)\}\}$/, shape: "hexagon" }, // id{{hexagon}}
    { re: /^([A-Za-z_][A-Za-z0-9_.-]*)\[(.+)\]$/ }, // id[box]
    { re: /^([A-Za-z_][A-Za-z0-9_.-]*)\((.+)\)$/ }, // id(round)
    { re: /^([A-Za-z_][A-Za-z0-9_.-]*)\{(.+)\}$/, shape: "diamond" }, // id{diamond}
  ];
  for (const { re, shape } of patterns) {
    const m = t.match(re);
    if (m) {
      const id = m[1];
      const lbl = stripQuotes(m[2]);
      const n = builder.ensureNode(id, zone);
      if (lbl) n.label = lbl;
      if (shape && !n.shape) n.shape = shape;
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
  const curZone = () => (zoneStack.length ? zoneStack.join(" / ") : undefined);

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
  const curZone = () => (zoneStack.length ? zoneStack.join(" / ") : undefined);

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

function parseMetaCommentDirectives(
  leadingDirectives: Array<{ body: string; lineNo: number }>,
): {
  title?: string;
  phases: Map<string, { color: EditorialPhaseColor; sublabel?: string }>;
} {
  let title: string | undefined;
  const phases = new Map<string, { color: EditorialPhaseColor; sublabel?: string }>();
  for (const { body, lineNo } of leadingDirectives) {
    const m = body.match(/^([a-zA-Z]+)\s*:\s*(.+)$/);
    if (!m) continue;
    const key = m[1].toLowerCase();
    const val = m[2].trim();
    if (key === "title") title = stripQuotes(val);
    if (key === "phase") {
      for (const item of splitCommaItems(val)) {
        const eq = item.indexOf("=");
        if (eq <= 0) throw new Error(`Line ${lineNo}: invalid %% phase directive "${item}".`);
        const id = item.slice(0, eq).trim();
        const rhs = item.slice(eq + 1).trim();
        const colon = rhs.indexOf(":");
        const colorRaw = (colon >= 0 ? rhs.slice(0, colon) : rhs).trim().toLowerCase();
        const sublabel = colon >= 0 ? stripQuotes(rhs.slice(colon + 1)) : undefined;
        if (!VALID_PHASES.has(colorRaw as EditorialPhaseColor)) {
          throw new Error(`Line ${lineNo}: unknown phase color "${colorRaw}".`);
        }
        phases.set(id, { color: colorRaw as EditorialPhaseColor, sublabel });
      }
    }
  }
  return { title, phases };
}

function parseSequenceDiagram(
  lines: string[],
  startLineIdx: number,
  leadingDirectives: Array<{ body: string; lineNo: number }>,
  opts?: MermaidParseOptions,
): SequenceDiagram {
  const directives = [...leadingDirectives];
  const participants = new Map<string, SequenceParticipant>();
  const events: SequenceEvent[] = [];
  let titleOverride: string | undefined;

  const ensurePart = (id: string, kind: "participant" | "actor" = "participant", label?: string) => {
    const key = id.trim();
    let p = participants.get(key);
    if (!p) {
      p = { id: key, label: label ?? key, kind };
      participants.set(key, p);
    } else if (label) {
      p.label = label;
      if (kind === "actor") p.kind = "actor";
    }
    return p;
  };

  let blockDepth = 0;
  for (let i = startLineIdx; i < lines.length; i++) {
    const lineNo = i + 1;
    const raw = lines[i].trim();
    if (!raw) continue;
    if (raw.startsWith("%%")) {
      directives.push({ body: raw.slice(2).trim(), lineNo });
      continue;
    }
    const clean = raw.replace(/\s+%%.*$/, "").trim();
    if (!clean) continue;

    const titleM = clean.match(/^title\s*:?\s+(.+)$/i);
    if (titleM) {
      titleOverride = stripQuotes(titleM[1]);
      continue;
    }
    if (/^autonumber$/i.test(clean)) continue;
    if (/^(?:activate|deactivate)\s+[A-Za-z_][A-Za-z0-9_.-]*$/i.test(clean)) continue;

    const partM = clean.match(/^(participant|actor)\s+([A-Za-z_][A-Za-z0-9_.-]*)(?:\s+as\s+(.+))?$/i);
    if (partM) {
      const kind = partM[1].toLowerCase() === "actor" ? "actor" : "participant";
      ensurePart(partM[2], kind, partM[3] ? stripQuotes(partM[3]) : undefined);
      continue;
    }

    const blockM = clean.match(/^(alt|opt|loop|par|critical)(?:\s+(.+))?$/i);
    if (blockM) {
      blockDepth++;
      events.push({
        kind: "blockStart",
        blockKind: blockM[1].toLowerCase() as "alt" | "opt" | "loop" | "par" | "critical",
        label: blockM[2] ? stripQuotes(blockM[2]) : undefined,
      });
      continue;
    }
    const elseM = clean.match(/^(?:else|and)(?:\s+(.+))?$/i);
    if (elseM && blockDepth > 0) {
      events.push({ kind: "blockElse", label: elseM[1] ? stripQuotes(elseM[1]) : undefined });
      continue;
    }
    if (/^end$/i.test(clean)) {
      if (blockDepth <= 0) throw new Error(`Line ${lineNo}: unmatched "end" outside any sequence block.`);
      blockDepth--;
      events.push({ kind: "blockEnd" });
      continue;
    }

    const noteM = clean.match(/^Note\s+(left of|right of|over)\s+([^:]+):\s*(.+)$/i);
    if (noteM) {
      const placeRaw = noteM[1].toLowerCase();
      const placement = placeRaw.startsWith("left") ? "left" : placeRaw.startsWith("right") ? "right" : "over";
      const targets = noteM[2].split(",").map((s) => s.trim()).filter(Boolean);
      for (const t of targets) ensurePart(t);
      events.push({ kind: "note", placement, targets, text: stripQuotes(noteM[3]) });
      continue;
    }

    const msgM = clean.match(
      /^([A-Za-z_][A-Za-z0-9_.]*)\s*(-->>|->>|-->|->|==>|--x|-x|--\)|-\))\s*([+-]?)([A-Za-z_][A-Za-z0-9_.]*)\s*:\s*(.*)$/i,
    );
    if (msgM) {
      const [, from, op, , to, lbl] = msgM;
      ensurePart(from);
      ensurePart(to);
      events.push({
        kind: "message",
        from,
        to,
        label: stripQuotes(lbl),
        dashed: op.startsWith("--"),
        thick: op === "==>",
        tone: op === "==>" ? "link" : undefined,
      });
      continue;
    }

    throw new Error(`Line ${lineNo}: unsupported sequenceDiagram syntax "${clean}".`);
  }

  if (blockDepth > 0) throw new Error('Unclosed sequence block (missing "end").');
  const meta = parseMetaCommentDirectives(directives);
  for (const [id, info] of meta.phases) {
    const p = participants.get(id);
    if (p) {
      p.phaseColor = info.color;
      if (info.sublabel && !p.sublabel) p.sublabel = info.sublabel;
    }
  }
  const partList = [...participants.values()];
  if (!partList.length) throw new Error("sequenceDiagram contains zero participants.");
  return {
    kind: "sequence",
    id: "sequence",
    title: opts?.title ?? titleOverride ?? meta.title,
    participants: partList,
    events,
  };
}

function mapCrowFoot(tok: string): string {
  const s = tok.trim();
  if (s === "||") return "1";
  if (s === "|o" || s === "o|") return "0..1";
  if (s === "|{" || s === "}|" || s === "}|" || s === "|{") return "1..*";
  if (s === "}o" || s === "o{" || s === "o{") return "0..*";
  return s;
}

function parseErDiagram(
  lines: string[],
  startLineIdx: number,
  leadingDirectives: Array<{ body: string; lineNo: number }>,
  opts?: MermaidParseOptions,
): ErDiagram {
  const directives = [...leadingDirectives];
  const entities = new Map<string, ErEntity>();
  const relations: ErRelation[] = [];
  let titleOverride: string | undefined;
  let openEntity: ErEntity | null = null;

  const ensureEnt = (id: string, label?: string) => {
    const key = id.trim();
    let e = entities.get(key);
    if (!e) {
      e = { id: key, label: label ?? key, fields: [] };
      entities.set(key, e);
    } else if (label) {
      e.label = label;
    }
    return e;
  };

  for (let i = startLineIdx; i < lines.length; i++) {
    const lineNo = i + 1;
    const raw = lines[i].trim();
    if (!raw) continue;
    if (raw.startsWith("%%")) {
      directives.push({ body: raw.slice(2).trim(), lineNo });
      continue;
    }
    const clean = raw.replace(/\s+%%.*$/, "").trim();
    if (!clean) continue;

    if (openEntity) {
      if (clean === "}") {
        openEntity = null;
        continue;
      }
      // field row: <type> <name> [PK|FK|UK] ["comment"]
      const noComment = clean.replace(/"[^"]*"$/, "").trim();
      const parts = noComment.split(/\s+/);
      if (parts.length < 2) {
        throw new Error(`Line ${lineNo}: expected "<type> <name> [PK|FK|UK]" inside ${openEntity.id} { ... }.`);
      }
      const [type, name, ...restKeys] = parts;
      const keys = restKeys.flatMap((k) => k.split(",").map((x) => x.trim()).filter(Boolean));
      openEntity.fields.push({ name, type, keys: keys.length ? keys : undefined });
      continue;
    }

    const titleM = clean.match(/^title\s*:?\s+(.+)$/i);
    if (titleM) {
      titleOverride = stripQuotes(titleM[1]);
      continue;
    }

    const openM = clean.match(/^([A-Za-z_][A-Za-z0-9_.-]*)(?:\s*\[([^\]]+)\])?\s*\{$/);
    if (openM) {
      openEntity = ensureEnt(openM[1], openM[2] ? stripQuotes(openM[2]) : undefined);
      continue;
    }

    const relM = clean.match(
      /^([A-Za-z_][A-Za-z0-9_.-]*)\s+(\|\||\|o|o\||\}\||\|\{|\}o|o\{)(--|\.\.)(\|\||\|o|o\||\}\||\|\{|\}o|o\{)\s+([A-Za-z_][A-Za-z0-9_.-]*)\s*:\s*(.+)$/,
    );
    if (relM) {
      const [, from, leftCard, linkStyle, rightCard, to, lbl] = relM;
      ensureEnt(from);
      ensureEnt(to);
      relations.push({
        from,
        to,
        fromCard: mapCrowFoot(leftCard),
        toCard: mapCrowFoot(rightCard),
        dashed: linkStyle === "..",
        label: stripQuotes(lbl),
        kind: "er",
      });
      continue;
    }

    const bareM = clean.match(/^([A-Za-z_][A-Za-z0-9_.-]*)$/);
    if (bareM) {
      ensureEnt(bareM[1]);
      continue;
    }

    throw new Error(`Line ${lineNo}: unsupported erDiagram syntax "${clean}".`);
  }

  if (openEntity) throw new Error(`Unclosed entity block "${openEntity.id}" (missing "}").`);
  const meta = parseMetaCommentDirectives(directives);
  for (const [id, info] of meta.phases) {
    const ent = entities.get(id);
    if (ent) {
      ent.phaseColor = info.color;
      if (info.sublabel && !ent.subtitle) ent.subtitle = info.sublabel;
    }
  }
  const entList = [...entities.values()];
  if (!entList.length) throw new Error("erDiagram contains zero entities.");
  return {
    kind: "er",
    id: "er",
    mode: "er",
    direction: opts?.direction ?? "LR",
    title: opts?.title ?? titleOverride ?? meta.title,
    entities: entList,
    relations,
  };
}

function parseClassDiagram(
  lines: string[],
  startLineIdx: number,
  leadingDirectives: Array<{ body: string; lineNo: number }>,
  opts?: MermaidParseOptions,
): ErDiagram {
  const directives = [...leadingDirectives];
  const entities = new Map<string, ErEntity>();
  const relations: ErRelation[] = [];
  let direction: "LR" | "TD" = "LR";
  let titleOverride: string | undefined;
  let openClass: ErEntity | null = null;

  const ensureCls = (id: string, label?: string) => {
    const key = id.trim();
    let e = entities.get(key);
    if (!e) {
      e = { id: key, label: label ?? key, fields: [] };
      entities.set(key, e);
    } else if (label) {
      e.label = label;
    }
    return e;
  };

  for (let i = startLineIdx; i < lines.length; i++) {
    const lineNo = i + 1;
    const raw = lines[i].trim();
    if (!raw) continue;
    if (raw.startsWith("%%")) {
      directives.push({ body: raw.slice(2).trim(), lineNo });
      continue;
    }
    const clean = raw.replace(/\s+%%.*$/, "").trim();
    if (!clean) continue;

    if (openClass) {
      if (clean === "}") {
        openClass = null;
        continue;
      }
      const stereo = clean.match(/^<<(.+)>>$/);
      if (stereo) {
        openClass.subtitle = stereo[1].trim();
        continue;
      }
      const visMatch = clean.match(/^([+\-#~])?\s*(.+)$/);
      const vis = visMatch?.[1];
      const body = (visMatch?.[2] ?? clean).trim();
      const fieldSplit = body.match(/^([^\s(]+)\s+([^\s(]+)$/);
      if (fieldSplit) {
        openClass.fields.push({ name: fieldSplit[2], type: fieldSplit[1], visibility: vis });
      } else {
        openClass.fields.push({ name: body, visibility: vis });
      }
      continue;
    }

    const dirM = clean.match(/^direction\s+(LR|TD|TB|RL)$/i);
    if (dirM) {
      direction = dirM[1].toUpperCase() === "TD" || dirM[1].toUpperCase() === "TB" ? "TD" : "LR";
      continue;
    }
    const titleM = clean.match(/^title\s*:?\s+(.+)$/i);
    if (titleM) {
      titleOverride = stripQuotes(titleM[1]);
      continue;
    }

    const clsOpenM = clean.match(/^class\s+([A-Za-z_][A-Za-z0-9_.-]*)(?:\s*\["([^"]+)"\])?\s*\{$/);
    if (clsOpenM) {
      openClass = ensureCls(clsOpenM[1], clsOpenM[2]);
      continue;
    }
    const clsSoloM = clean.match(/^class\s+([A-Za-z_][A-Za-z0-9_.-]*)(?:\s*\["([^"]+)"\])?$/);
    if (clsSoloM) {
      ensureCls(clsSoloM[1], clsSoloM[2]);
      continue;
    }
    const memberInline = clean.match(/^([A-Za-z_][A-Za-z0-9_.-]*)\s*:\s*([+\-#~]?\s*.+)$/);
    if (memberInline) {
      const cls = ensureCls(memberInline[1]);
      cls.fields.push({ name: memberInline[2].trim() });
      continue;
    }

    const relM = clean.match(
      /^([A-Za-z_][A-Za-z0-9_.-]*)\s*(<\|--|--\|>|<\|\.\.|\.\.\|>|\*--|--\*|o--|--o|-->|<--|\.\.>|<\.\.)\s*([A-Za-z_][A-Za-z0-9_.-]*)(?:\s*:\s*(.+))?$/,
    );
    if (relM) {
      const [, lhs, op, rhs, lblRaw] = relM;
      ensureCls(lhs);
      ensureCls(rhs);
      const label = lblRaw ? stripQuotes(lblRaw) : undefined;
      if (op === "<|--" || op === "<|..") {
        relations.push({
          from: rhs,
          to: lhs,
          label,
          dashed: op === "<|..",
          kind: op === "<|.." ? "implements" : "extends",
        });
      } else if (op === "--|>" || op === "..|>") {
        relations.push({
          from: lhs,
          to: rhs,
          label,
          dashed: op === "..|>",
          kind: op === "..|>" ? "implements" : "extends",
        });
      } else if (op.startsWith("<")) {
        relations.push({ from: rhs, to: lhs, label, dashed: op.includes(".."), kind: "association" as unknown as ErRelation["kind"] });
      } else {
        relations.push({
          from: lhs,
          to: rhs,
          label,
          dashed: op.includes(".."),
          kind: op.includes("*") ? "composition" : op.includes("o") ? "aggregation" : "er",
        });
      }
      continue;
    }

    throw new Error(`Line ${lineNo}: unsupported classDiagram syntax "${clean}".`);
  }

  if (openClass) throw new Error(`Unclosed class block "${openClass.id}" (missing "}").`);
  const meta = parseMetaCommentDirectives(directives);
  for (const [id, info] of meta.phases) {
    const cls = entities.get(id);
    if (cls) {
      cls.phaseColor = info.color;
      if (info.sublabel && !cls.subtitle) cls.subtitle = info.sublabel;
    }
  }
  const entList = [...entities.values()];
  if (!entList.length) throw new Error("classDiagram contains zero classes.");
  return {
    kind: "er",
    id: "class",
    mode: "class",
    direction: opts?.direction ?? direction,
    title: opts?.title ?? titleOverride ?? meta.title,
    entities: entList,
    relations,
  };
}

function parseTimelineDiagram(
  lines: string[],
  startLineIdx: number,
  leadingDirectives: Array<{ body: string; lineNo: number }>,
  opts?: MermaidParseOptions,
): TimelineDiagram {
  const directives = [...leadingDirectives];
  const sections: TimelineSection[] = [];
  let curSection: TimelineSection = { label: "Timeline", items: [] };
  let titleOverride: string | undefined;

  for (let i = startLineIdx; i < lines.length; i++) {
    const lineNo = i + 1;
    const raw = lines[i].trim();
    if (!raw) continue;
    if (raw.startsWith("%%")) {
      directives.push({ body: raw.slice(2).trim(), lineNo });
      continue;
    }
    const clean = raw.replace(/\s+%%.*$/, "").trim();
    if (!clean) continue;

    const titleM = clean.match(/^title\s+(.+)$/i);
    if (titleM) {
      titleOverride = stripQuotes(titleM[1]);
      continue;
    }
    const secM = clean.match(/^section\s+(.+)$/i);
    if (secM) {
      if (curSection.items.length) sections.push(curSection);
      curSection = { label: stripQuotes(secM[1]), items: [] };
      continue;
    }
    if (clean.startsWith(":")) {
      const ev = clean.slice(1).split(":").map((s) => s.trim()).filter(Boolean);
      const last = curSection.items.at(-1);
      if (!last) throw new Error(`Line ${lineNo}: continuation ": event" before any period entry.`);
      last.events.push(...ev);
      continue;
    }
    const parts = clean.split(":").map((s) => s.trim());
    if (parts.length < 2 || !parts[0]) {
      throw new Error(`Line ${lineNo}: expected "Period : Event" in timeline syntax, got "${clean}".`);
    }
    curSection.items.push({
      period: parts[0],
      events: parts.slice(1).filter(Boolean),
    });
  }
  if (curSection.items.length) sections.push(curSection);
  if (!sections.length) throw new Error("timeline diagram contains zero milestones.");

  const meta = parseMetaCommentDirectives(directives);
  for (const sec of sections) {
    const p = meta.phases.get(sec.label);
    if (p) sec.phaseColor = p.color;
  }

  return {
    kind: "timeline",
    id: "timeline",
    title: opts?.title ?? titleOverride ?? meta.title,
    sections,
  };
}

export function parseMermaidAny(input: string, opts?: MermaidParseOptions): ParsedMermaidDiagram {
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
    throw new Error(
      "Mermaid input is empty (expected stateDiagram-v2, flowchart LR|TD, sequenceDiagram, erDiagram, classDiagram, or timeline).",
    );
  }

  const header = lines[headerIdx].trim();
  const headerLower = header.toLowerCase();

  if (headerLower === "sequencediagram") {
    return {
      family: "sequence",
      diagram: parseSequenceDiagram(lines, headerIdx + 1, leadingDirectives, opts),
    };
  }
  if (headerLower === "erdiagram") {
    return {
      family: "er",
      diagram: parseErDiagram(lines, headerIdx + 1, leadingDirectives, opts),
    };
  }
  if (headerLower === "classdiagram") {
    return {
      family: "er",
      diagram: parseClassDiagram(lines, headerIdx + 1, leadingDirectives, opts),
    };
  }
  if (headerLower === "timeline") {
    return {
      family: "timeline",
      diagram: parseTimelineDiagram(lines, headerIdx + 1, leadingDirectives, opts),
    };
  }

  const futureTypes = ["gantt", "gitGraph", "journey", "pie", "quadrantChart", "sankey-beta"];
  const matchedFuture = futureTypes.find((ft) => headerLower.startsWith(ft.toLowerCase()));
  if (matchedFuture) {
    throw new Error(
      `Line ${headerIdx + 1}: "${matchedFuture}" is not yet supported. Supported headers: stateDiagram-v2, flowchart LR|TD, sequenceDiagram, erDiagram, classDiagram, timeline.`,
    );
  }

  let section: EditorialSection;
  if (/^stateDiagram(?:-v2)?$/i.test(header)) {
    section = parseStateDiagram(lines, headerIdx + 1, opts);
  } else {
    const flowMatch = header.match(/^(?:flowchart|graph)(?:\s+(LR|TD|TB|RL))?$/i);
    if (!flowMatch) {
      throw new Error(
        `Line ${headerIdx + 1}: unsupported Mermaid header "${header}". Use stateDiagram-v2, flowchart LR|TD, sequenceDiagram, erDiagram, classDiagram, or timeline.`,
      );
    }
    const rawDir = (flowMatch[1] ?? "TD").toUpperCase();
    const dir: "LR" | "TD" = rawDir === "TD" || rawDir === "TB" ? "TD" : "LR";
    section = parseFlowchart(lines, headerIdx + 1, dir, opts);
  }

  if (leadingDirectives.length) {
    const replay = new GraphBuilder(section.direction);
    replay.title = section.title;
    for (const n of section.nodes) {
      replay.nodes.set(n.id, { ...n, orderHint: replay.nodes.size });
    }
    replay.edges.push(...section.edges);
    for (const d of leadingDirectives) replay.applyDirective(d.body, d.lineNo);
    return { family: "graph", section: replay.build(opts) };
  }

  return { family: "graph", section };
}

export function parseMermaid(input: string, opts?: MermaidParseOptions): EditorialSection {
  const parsed = parseMermaidAny(input, opts);
  if (parsed.family !== "graph") {
    throw new Error(
      `parseMermaid() only returns layered graph sections; got "${parsed.family}". Call parseMermaidAny() for sequence/er/timeline diagrams.`,
    );
  }
  return parsed.section;
}
