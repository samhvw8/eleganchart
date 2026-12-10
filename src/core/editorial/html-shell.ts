import { resolveRenderOptions, themeProfileHtmlCss, type RenderOptions } from "../profiles.ts";
import { FONT_MONO, FONT_SANS, escXml } from "./geometry.ts";
import type { HtmlShellPage } from "./types.ts";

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

