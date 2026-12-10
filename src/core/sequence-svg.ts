import {
  type EditorialPhaseColor,
  type EditorialTone,
  FONT_MONO,
  FONT_SANS,
  PHASE_PALETTE,
  TONES,
  ceil4,
  escXml,
  renderHtmlShell,
  round4,
  svgThemeStyle,
  textWidth,
  wrapText,
} from "./editorial-svg.ts";
import { type RenderOptions, resolveRenderOptions } from "./profiles.ts";

export type SequenceParticipant = {
  id: string;
  label: string;
  kind?: "participant" | "actor";
  phaseColor?: EditorialPhaseColor;
  tone?: EditorialTone;
  sublabel?: string;
};

export type SequenceEvent =
  | {
      kind: "message";
      from: string;
      to: string;
      label: string;
      dashed?: boolean;
      thick?: boolean;
      tone?: EditorialTone;
    }
  | {
      kind: "note";
      placement: "left" | "right" | "over";
      targets: string[];
      text: string;
    }
  | {
      kind: "blockStart";
      blockKind: "alt" | "opt" | "loop" | "par" | "critical";
      label?: string;
    }
  | {
      kind: "blockElse";
      label?: string;
    }
  | {
      kind: "blockEnd";
    };

export type SequenceDiagram = {
  kind: "sequence";
  id?: string;
  title?: string;
  subtitle?: string;
  participants: SequenceParticipant[];
  events: SequenceEvent[];
};

function paletteOf(p: SequenceParticipant) {
  if (p.phaseColor && (!p.tone || p.tone === "default" || p.tone === "muted")) {
    return PHASE_PALETTE[p.phaseColor];
  }
  return TONES[p.tone ?? "default"];
}

export function renderSequenceSvg(
  diagram: SequenceDiagram,
  slugPrefix = "sequence",
  options?: RenderOptions,
): { svg: string; width: number; height: number } {
  const { theme, profile, density } = resolveRenderOptions(options);
  const participants = diagram.participants;
  if (!participants.length) {
    throw new Error("Sequence diagram must define at least one participant.");
  }

  const colMinW = density === "compact" ? 112 : density === "spacious" ? 148 : 132;
  const colGapPad = density === "compact" ? 30 : density === "spacious" ? 68 : 52;
  const msgPadNeed = density === "compact" ? 28 : density === "spacious" ? 56 : 44;
  const rowStepMsg = density === "compact" ? 25 : density === "spacious" ? 42 : 34;
  const rowPreMsg = density === "compact" ? 10 : density === "spacious" ? 18 : 14;
  const blockStartPad = density === "compact" ? 26 : density === "spacious" ? 40 : 34;
  const selfStepY = density === "compact" ? 44 : density === "spacious" ? 64 : 56;
  const marginX = density === "compact" ? 28 : density === "spacious" ? 48 : 40;
  const marginTop = density === "compact" ? 20 : density === "spacious" ? 34 : 28;

  const colIndex = new Map<string, number>();
  participants.forEach((p, idx) => colIndex.set(p.id, idx));

  const boxSpecs = participants.map((p) => {
    const titleLines = wrapText(p.label, density === "compact" ? 18 : 22, 2);
    const subLines = p.sublabel ? wrapText(p.sublabel, 24, 1) : [];
    const maxTitleW = Math.max(...titleLines.map((l) => textWidth(l, 12.5, false, 0)));
    const maxSubW = subLines.length ? textWidth(subLines[0], 9.5, false, 0) + 18 : 0;
    const actorPad = p.kind === "actor" ? 18 : 0;
    const w = ceil4(Math.max(colMinW, maxTitleW + 28 + actorPad, maxSubW + 22));
    const h = ceil4(22 + titleLines.length * 16 + (subLines.length ? 22 : 0));
    return { p, titleLines, subLines, w, h };
  });

  const headH = Math.max(density === "compact" ? 50 : 56, ...boxSpecs.map((b) => b.h));
  const colCount = participants.length;
  const gaps: number[] = Array.from({ length: Math.max(0, colCount - 1) }, (_, i) =>
    ceil4(boxSpecs[i].w / 2 + boxSpecs[i + 1].w / 2 + colGapPad),
  );

  // Expand adjacent column gaps to fit message pills cleanly without touching lifelines
  let rightSelfPad = 0;
  for (const ev of diagram.events) {
    if (ev.kind !== "message") continue;
    const fi = colIndex.get(ev.from);
    const ti = colIndex.get(ev.to);
    if (fi === undefined || ti === undefined) continue;
    const clean = ev.label.replace(/\s+/g, " ").trim();
    const pillW = Math.max(54, ceil4(textWidth(clean, 10.5, false, 0) + 22));
    if (fi === ti) {
      const needRight = ceil4(46 + 10 + pillW + 24);
      if (fi === colCount - 1) {
        rightSelfPad = Math.max(rightSelfPad, needRight);
      } else {
        gaps[fi] = Math.max(gaps[fi], needRight + 16);
      }
      continue;
    }
    const lo = Math.min(fi, ti);
    const hi = Math.max(fi, ti);
    const curSpan = gaps.slice(lo, hi).reduce((s, g) => s + g, 0);
    const need = pillW + msgPadNeed;
    if (curSpan < need) {
      const extra = Math.ceil((need - curSpan) / (hi - lo));
      for (let k = lo; k < hi; k++) gaps[k] = ceil4(gaps[k] + extra);
    }
  }

  // Reserve note widths on outer edges AND inner columns so notes never collide with adjacent lifelines
  let leftNotePad = 0;
  let rightNotePad = 0;
  for (const ev of diagram.events) {
    if (ev.kind !== "note") continue;
    const ti = ev.targets.map((id) => colIndex.get(id)).filter((v): v is number => v !== undefined);
    if (!ti.length) continue;
    const lines = wrapText(ev.text, 26, 3);
    const nw = ceil4(Math.max(112, Math.max(...lines.map((l) => textWidth(l, 10, false, 0))) + 24));
    if (ev.placement === "left") {
      if (ti[0] === 0) leftNotePad = Math.max(leftNotePad, nw + 24);
      else gaps[ti[0] - 1] = Math.max(gaps[ti[0] - 1], ceil4(nw + 40));
    } else if (ev.placement === "right") {
      if (ti[0] === colCount - 1) rightNotePad = Math.max(rightNotePad, nw + 24);
      else gaps[ti[0]] = Math.max(gaps[ti[0]], ceil4(nw + 40));
    }
  }

  const firstCx = marginX + Math.max(ceil4(boxSpecs[0].w / 2), leftNotePad);
  const colCx: number[] = [firstCx];
  for (let i = 0; i < gaps.length; i++) {
    colCx.push(colCx[i] + gaps[i]);
  }

  // Layout vertical timeline rows
  const topBoxY = marginTop;
  let y = topBoxY + headH + (density === "compact" ? 20 : 26);

  type PlacedBlock = {
    blockKind: string;
    label?: string;
    yStart: number;
    yEnd: number;
    depth: number;
    dividers: { y: number; label?: string }[];
  };
  type OpenBlock = PlacedBlock;
  const blockStack: OpenBlock[] = [];
  const blocks: PlacedBlock[] = [];
  const placedMsgs: Array<{
    fromIdx: number;
    toIdx: number;
    fromId: string;
    toId: string;
    label: string;
    y: number;
    dashed?: boolean;
    thick?: boolean;
    tone?: EditorialTone;
    pillW: number;
  }> = [];
  const placedNotes: Array<{
    x: number;
    y: number;
    w: number;
    h: number;
    lines: string[];
  }> = [];

  for (const ev of diagram.events) {
    if (ev.kind === "blockStart") {
      y += density === "compact" ? 8 : 12;
      const b: OpenBlock = {
        blockKind: ev.blockKind.toUpperCase(),
        label: ev.label,
        yStart: y,
        yEnd: y + 38,
        depth: blockStack.length,
        dividers: [],
      };
      blockStack.push(b);
      y += blockStartPad;
    } else if (ev.kind === "blockElse") {
      const top = blockStack.at(-1);
      if (top) {
        y += density === "compact" ? 6 : 8;
        top.dividers.push({ y, label: ev.label });
        y += density === "compact" ? 24 : 28;
      }
    } else if (ev.kind === "blockEnd") {
      const done = blockStack.pop();
      if (done) {
        y += density === "compact" ? 8 : 10;
        done.yEnd = y;
        blocks.push(done);
        y += density === "compact" ? 10 : 14;
      }
    } else if (ev.kind === "message") {
      const fi = colIndex.get(ev.from);
      const ti = colIndex.get(ev.to);
      if (fi === undefined || ti === undefined) continue;
      const clean = ev.label.replace(/\s+/g, " ").trim();
      const pillW = Math.max(54, ceil4(textWidth(clean, 10.5, false, 0) + 22));
      if (fi === ti) {
        y += 6;
        placedMsgs.push({
          fromIdx: fi,
          toIdx: ti,
          fromId: ev.from,
          toId: ev.to,
          label: clean,
          y,
          dashed: ev.dashed,
          thick: ev.thick,
          tone: ev.tone,
          pillW,
        });
        y += selfStepY;
      } else {
        y += rowPreMsg;
        placedMsgs.push({
          fromIdx: fi,
          toIdx: ti,
          fromId: ev.from,
          toId: ev.to,
          label: clean,
          y,
          dashed: ev.dashed,
          thick: ev.thick,
          tone: ev.tone,
          pillW,
        });
        y += rowStepMsg;
      }
    } else if (ev.kind === "note") {
      const indices = ev.targets.map((id) => colIndex.get(id)).filter((v): v is number => v !== undefined);
      if (!indices.length) continue;
      const lines = wrapText(ev.text, 28, 4);
      const maxLw = Math.max(...lines.map((l) => textWidth(l, 10, false, 0)));
      const w = ceil4(Math.max(112, maxLw + 24));
      const h = ceil4(lines.length * 14 + 14);
      let nx: number;
      if (ev.placement === "left") {
        nx = round4(colCx[indices[0]] - w - 16);
      } else if (ev.placement === "right") {
        nx = round4(colCx[indices[0]] + 16);
      } else {
        const minC = Math.min(...indices);
        const maxC = Math.max(...indices);
        const midX = (colCx[minC] + colCx[maxC]) / 2;
        nx = round4(midX - w / 2);
      }
      placedNotes.push({ x: nx, y, w, h, lines });
      y += h + 16;
    }
  }

  // Close any unclosed block gracefully
  while (blockStack.length) {
    const done = blockStack.pop()!;
    y += 8;
    done.yEnd = y;
    blocks.push(done);
    y += 12;
  }

  const botBoxY = y + (density === "compact" ? 12 : 18);
  const maxBoxRight = Math.max(...boxSpecs.map((b, i) => colCx[i] + b.w / 2));
  const maxNoteRight = placedNotes.length ? Math.max(...placedNotes.map((n) => n.x + n.w)) : 0;
  const maxSelfRight = colCx[colCount - 1] + rightSelfPad;
  const contentRight = ceil4(Math.max(maxBoxRight, maxNoteRight, maxSelfRight, colCx[colCount - 1] + rightNotePad) + marginX);
  const svgW = Math.max(720, contentRight);
  const svgH = ceil4(botBoxY + headH + marginTop);

  const rootId = `${slugPrefix}-0-svg`;
  const titleId = `${slugPrefix}-0-title`;
  const descId = `${slugPrefix}-0-desc`;
  const mPrefix = `${slugPrefix}-0-`;
  const themeAttr =
    theme === "light" || theme === "dark" ? ` data-theme="${theme}"` : "";

  const out: string[] = [];
  out.push(
    `<?xml version="1.0" encoding="UTF-8"?>`,
    `<svg id="${rootId}"${themeAttr} viewBox="0 0 ${svgW} ${svgH}" width="${svgW}" height="${svgH}" style="min-width:min(100%,${svgW}px)" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="${titleId} ${descId}">`,
    `<title id="${titleId}">${escXml(diagram.title || "Sequence diagram")}</title>`,
    `<desc id="${descId}">${escXml(diagram.subtitle || "Editorial sequence diagram rendered deterministically.")}</desc>`,
    `<defs>`,
    `  <style>${svgThemeStyle(rootId, profile)}</style>`,
    `  <pattern id="${mPrefix}grid" width="20" height="20" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r="0.85" fill="var(--sc-grid)" opacity="0.45"/></pattern>`,
    `  <filter id="${mPrefix}shadow" x="-6%" y="-8%" width="112%" height="122%"><feDropShadow dx="0" dy="1.5" stdDeviation="2.2" flood-color="#000000" flood-opacity="0.10"/></filter>`,
    `  <marker id="${mPrefix}arrow" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-arrow)"/></marker>`,
    `  <marker id="${mPrefix}arrow-link" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-tone-link-stroke)"/></marker>`,
    `  <marker id="${mPrefix}arrow-focal" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-tone-focal-stroke)"/></marker>`,
    `</defs>`,
    `<rect class="svg-paper" width="100%" height="100%" rx="10" fill="var(--sc-paper)" stroke="var(--sc-paper-border)" stroke-width="1"/>`,
    `<rect width="${svgW}" height="${svgH}" fill="url(#${mPrefix}grid)"/>`,
  );

  // Draw structural blocks sorted outer -> inner so nested inner blocks stack cleanly on top
  blocks.sort((a, b) => a.depth - b.depth);
  const frameLeftBase = Math.max(20, colCx[0] - boxSpecs[0].w / 2 - 16);
  const frameRightBase = Math.min(svgW - 20, colCx[colCount - 1] + boxSpecs[colCount - 1].w / 2 + 16);
  for (const b of blocks) {
    const bx = frameLeftBase + b.depth * 12;
    const bw = Math.max(120, frameRightBase - b.depth * 12 - bx);
    const bh = Math.max(36, b.yEnd - b.yStart);
    const bgFill = b.depth > 0 ? "var(--sc-paper)" : "var(--sc-zone-fill)";
    const bgOp = b.depth > 0 ? ` fill-opacity="0.72"` : "";
    out.push(
      `<g class="seq-block"><rect x="${bx}" y="${b.yStart}" width="${bw}" height="${bh}" rx="8" fill="${bgFill}"${bgOp} stroke="var(--sc-zone-stroke)" stroke-width="${b.depth > 0 ? "1.15" : "1"}"/>`,
    );
    for (const d of b.dividers) {
      out.push(
        `  <line x1="${bx}" y1="${d.y}" x2="${bx + bw}" y2="${d.y}" stroke="var(--sc-zone-stroke)" stroke-width="1" stroke-dasharray="4,3"/>`,
      );
    }
    out.push(`</g>`);
  }

  // Vertical lifelines
  for (let i = 0; i < colCount; i++) {
    const cx = colCx[i];
    out.push(
      `<line x1="${cx}" y1="${topBoxY + headH}" x2="${cx}" y2="${botBoxY}" stroke="var(--sc-paper-border)" stroke-width="1.5" stroke-dasharray="5,4"/>`,
    );
  }

  // Block badges & condition labels painted ABOVE lifelines with solid pill backdrops
  for (const b of blocks) {
    const bx = frameLeftBase + b.depth * 12;
    const kw = ceil4(textWidth(b.blockKind, 8, true, 0.1) + 14);
    out.push(`<g class="seq-block-labels">`);
    out.push(
      `  <rect x="${bx}" y="${b.yStart}" width="${kw}" height="18" rx="6" fill="var(--sc-pill-bg)" stroke="var(--sc-zone-stroke)" stroke-width="1"/>`,
      `  <text x="${bx + round4(kw / 2)}" y="${b.yStart + 9}" fill="var(--sc-ink)" font-size="8" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central" letter-spacing="0.08em">${escXml(b.blockKind)}</text>`,
    );
    if (b.label) {
      const condText = `[${b.label}]`;
      const cw = ceil4(textWidth(condText, 10, true, 0) + 14);
      const cx = bx + kw + 6;
      const cy = b.yStart + 2;
      out.push(
        `  <rect x="${cx}" y="${cy}" width="${cw}" height="16" rx="5" fill="var(--sc-paper)" fill-opacity="0.96" stroke="var(--sc-zone-stroke)" stroke-opacity="0.55" stroke-width="0.7"/>`,
        `  <text x="${cx + 7}" y="${cy + 8}" fill="var(--sc-muted)" font-size="10" font-weight="600" font-family="${FONT_MONO}" dominant-baseline="central">${escXml(condText)}</text>`,
      );
    }
    for (const d of b.dividers) {
      if (d.label) {
        const condText = `[${d.label}]`;
        const cw = ceil4(textWidth(condText, 9.5, true, 0) + 14);
        const cx = bx + 10;
        const cy = d.y + 4;
        out.push(
          `  <rect x="${cx}" y="${cy}" width="${cw}" height="16" rx="5" fill="var(--sc-paper)" fill-opacity="0.96" stroke="var(--sc-zone-stroke)" stroke-opacity="0.55" stroke-width="0.7"/>`,
          `  <text x="${cx + 7}" y="${cy + 8}" fill="var(--sc-muted)" font-size="9.5" font-weight="600" font-family="${FONT_MONO}" dominant-baseline="central">${escXml(condText)}</text>`,
        );
      }
    }
    out.push(`</g>`);
  }

  // Notes
  for (const note of placedNotes) {
    out.push(
      `<g class="seq-note"><rect x="${note.x}" y="${note.y}" width="${note.w}" height="${note.h}" rx="7" fill="var(--sc-tone-warn-fill)" stroke="var(--sc-tone-warn-stroke)" stroke-width="1.1"/>`,
    );
    let ny = note.y + 15;
    for (const line of note.lines) {
      out.push(
        `  <text x="${note.x + round4(note.w / 2)}" y="${ny}" fill="var(--sc-tone-warn-text)" font-size="10" font-weight="500" font-family="${FONT_SANS}" text-anchor="middle">${escXml(line)}</text>`,
      );
      ny += 14;
    }
    out.push(`</g>`);
  }

  // Messages + labels
  for (const m of placedMsgs) {
    const stroke =
      m.tone === "focal"
        ? "var(--sc-tone-focal-stroke)"
        : m.tone === "link"
          ? "var(--sc-tone-link-stroke)"
          : "var(--sc-edge)";
    const marker =
      m.tone === "focal"
        ? `${mPrefix}arrow-focal`
        : m.tone === "link"
          ? `${mPrefix}arrow-link`
          : `${mPrefix}arrow`;
    const sw = m.thick ? "2.1" : "1.5";
    const dash = m.dashed ? ` stroke-dasharray="5,4"` : "";

    if (m.fromIdx === m.toIdx) {
      const cx = colCx[m.fromIdx];
      const loopW = 46;
      const loopH = 30;
      const d = `M ${cx} ${m.y} L ${cx + loopW - 10} ${m.y} Q ${cx + loopW} ${m.y} ${cx + loopW} ${m.y + 10} L ${cx + loopW} ${m.y + loopH - 10} Q ${cx + loopW} ${m.y + loopH} ${cx + loopW - 10} ${m.y + loopH} L ${cx + 2} ${m.y + loopH}`;
      out.push(
        `<g class="edge" data-from="${escXml(m.fromId)}" data-to="${escXml(m.toId)}"><path d="${d}" fill="none" stroke="var(--sc-paper)" stroke-width="5"/><path d="${d}" fill="none" stroke="${stroke}" stroke-width="${sw}"${dash} marker-end="url(#${marker})"/></g>`,
      );
      if (m.label) {
        const px = round4(cx + loopW + 10);
        const py = round4(m.y + loopH / 2 - 11);
        out.push(
          `<g class="edge-label" data-from="${escXml(m.fromId)}" data-to="${escXml(m.toId)}"><rect class="pill-bg" x="${px}" y="${py}" width="${m.pillW}" height="22" rx="11" fill="var(--sc-pill-bg)" stroke="var(--sc-pill-border)" stroke-width="1"/><text x="${px + round4(m.pillW / 2)}" y="${py + 11}" fill="var(--sc-pill-text)" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(m.label)}</text></g>`,
        );
      }
      continue;
    }

    const x1 = colCx[m.fromIdx];
    const x2 = colCx[m.toIdx] + (m.toIdx > m.fromIdx ? -2 : 2);
    out.push(
      `<g class="edge" data-from="${escXml(m.fromId)}" data-to="${escXml(m.toId)}"><line x1="${x1}" y1="${m.y}" x2="${x2}" y2="${m.y}" stroke="var(--sc-paper)" stroke-width="5"/><line x1="${x1}" y1="${m.y}" x2="${x2}" y2="${m.y}" stroke="${stroke}" stroke-width="${sw}"${dash} marker-end="url(#${marker})"/></g>`,
    );
    if (m.label) {
      const midX = round4((x1 + x2) / 2);
      const px = round4(midX - m.pillW / 2);
      const py = round4(m.y - 11);
      out.push(
        `<g class="edge-label" data-from="${escXml(m.fromId)}" data-to="${escXml(m.toId)}"><rect class="pill-bg" x="${px}" y="${py}" width="${m.pillW}" height="22" rx="11" fill="var(--sc-pill-bg)" stroke="var(--sc-pill-border)" stroke-width="1"/><text x="${midX}" y="${m.y}" fill="var(--sc-pill-text)" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(m.label)}</text></g>`,
      );
    }
  }

  // Top & Bottom participant headers
  const drawParticipantCard = (spec: (typeof boxSpecs)[number], i: number, by: number, cloneIdx: number) => {
    const pal = paletteOf(spec.p);
    const bx = round4(colCx[i] - spec.w / 2);
    const clipId = `${mPrefix}pclip-${i}-${cloneIdx}`;
    out.push(`<defs><clipPath id="${clipId}"><rect x="${bx}" y="${by}" width="${spec.w}" height="${headH}" rx="10"/></clipPath></defs>`);
    out.push(`<g class="node ${pal.cssClass}" data-id="${escXml(spec.p.id)}">`);
    out.push(
      `  <rect class="node-bg" x="${bx}" y="${by}" width="${spec.w}" height="${headH}" rx="10" fill="${pal.fill}" stroke="${pal.stroke}" stroke-width="1.3" filter="url(#${mPrefix}shadow)"/>`,
      `  <rect x="${bx}" y="${by}" width="4.5" height="${headH}" fill="${pal.accent}" clip-path="url(#${clipId})"/>`,
    );
    if (spec.p.kind === "actor") {
      const ax = bx + 16;
      const ay = by + round4(headH / 2) - 6;
      out.push(
        `  <circle cx="${ax}" cy="${ay}" r="4" fill="none" stroke="${pal.stroke}" stroke-width="1.3"/>`,
        `  <path d="M ${ax - 6} ${ay + 12} Q ${ax} ${ay + 6} ${ax + 6} ${ay + 12}" fill="none" stroke="${pal.stroke}" stroke-width="1.3"/>`,
      );
    }
    const textCx = colCx[i] + (spec.p.kind === "actor" ? 8 : 2);
    const totalH = spec.titleLines.length * 16 + (spec.subLines.length ? 20 : 0);
    let ty = by + Math.max(18, Math.round((headH - totalH) / 2) + 12);
    for (const line of spec.titleLines) {
      out.push(
        `  <text x="${textCx}" y="${ty}" fill="var(--sc-ink)" font-size="12.5" font-weight="600" font-family="${FONT_SANS}" text-anchor="middle">${escXml(line)}</text>`,
      );
      ty += 16;
    }
    if (spec.subLines.length) {
      const s = spec.subLines[0];
      const pw = Math.max(44, ceil4(textWidth(s, 9.5, false, 0.02) + 18));
      const px = round4(textCx - pw / 2);
      const py = ty - 9;
      out.push(
        `  <rect class="phase-pill" x="${px}" y="${py}" width="${pw}" height="17" rx="8.5" fill="${pal.pillFill}"/>`,
        `  <text x="${textCx}" y="${py + 8.5}" fill="${pal.subText}" font-size="9.5" font-weight="600" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(s)}</text>`,
      );
    }
    out.push(`</g>`);
  };

  for (let i = 0; i < boxSpecs.length; i++) {
    drawParticipantCard(boxSpecs[i], i, topBoxY, 0);
    drawParticipantCard(boxSpecs[i], i, botBoxY, 1);
  }

  out.push(`</svg>`);
  return { svg: out.join("\n"), width: svgW, height: svgH };
}

export function renderSequenceHtml(diagram: SequenceDiagram, options?: RenderOptions): string {
  const { svg, width, height } = renderSequenceSvg(diagram, diagram.id || "sequence", options);
  const nameOf = new Map(diagram.participants.map((p) => [p.id, p.label]));
  const msgs = diagram.events.filter((e): e is Extract<SequenceEvent, { kind: "message" }> => e.kind === "message");
  const blocks = diagram.events.filter((e) => e.kind === "blockStart").length;
  return renderHtmlShell(
    {
      title: diagram.title || "Sequence Diagram",
      eyebrow: "ELEGANCHART · SEQUENCE",
      subtitle: diagram.subtitle || `${diagram.participants.length} participants · ${msgs.length} messages`,
      metrics: [
        { label: "Participants", value: String(diagram.participants.length) },
        { label: "Messages", value: String(msgs.length) },
        { label: "Control Blocks", value: String(blocks) },
      ],
      blocks: [
        {
          title: diagram.title || "Message Sequence",
          meta: `${diagram.participants.length} lifelines · ${msgs.length} messages · ${width}×${height}`,
          svg,
        },
      ],
      tableHeading: "Full message trace",
      tableHeaders: ["#", "From", "Message", "To"],
      tableRows: msgs.map((m, idx) => [
        String(idx + 1),
        nameOf.get(m.from) ?? m.from,
        m.label || "→",
        nameOf.get(m.to) ?? m.to,
      ]),
      footerLeft: "eleganchart · sequence family",
      footerRight: "Offline self-contained",
    },
    options,
  );
}
