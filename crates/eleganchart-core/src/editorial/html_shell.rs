use crate::profiles::{resolve_render_options, theme_profile_html_css, RenderOptions, ThemeMode};

use super::geometry::{esc_xml, FONT_MONO, FONT_SANS};
use super::types::{EditorialTone, HtmlShellPage};

fn match_rule_badge(title: &str) -> Option<&str> {
    let bytes = title.as_bytes();
    if bytes.len() < 2 || (bytes[0] != b'r' && bytes[0] != b'R') || !bytes[1].is_ascii_digit() {
        return None;
    }
    let mut end = 2;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == bytes.len() || (!bytes[end].is_ascii_alphanumeric() && bytes[end] != b'_') {
        Some(&title[..end])
    } else {
        None
    }
}

pub fn render_html_shell(
    page: &HtmlShellPage,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let resolved = resolve_render_options(options)?;
    let theme_mode = resolved.theme;
    let resolved_profile = resolved.profile.as_ref();
    let html_theme_attr = match theme_mode {
        ThemeMode::Light => " data-theme=\"light\"",
        ThemeMode::Dark => " data-theme=\"dark\"",
        ThemeMode::Auto => "",
    };
    let theme_str = theme_mode.as_str();
    let mut chars = theme_str.chars();
    let theme_label = match chars.next() {
        Some(first) => format!("Theme: {}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => "Theme: Auto".to_string(),
    };
    let profile_html_css = theme_profile_html_css(resolved_profile);
    let profile_css_block = if profile_html_css.is_empty() {
        String::new()
    } else {
        format!("\n    {profile_html_css}")
    };

    let card_count = page.cards.as_ref().map_or(0, Vec::len);
    let card_grid_class = if card_count >= 3 {
        "cards-asymmetric"
    } else if card_count == 2 {
        "cards-two"
    } else {
        "cards-one"
    };

    let metrics_html = page
        .metrics
        .iter()
        .map(|m| {
            let focal_cls = if m.focal == Some(true) { " focal" } else { "" };
            let note_html = m
                .note
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(|n| format!("<div class=\"metric-note\">{}</div>", esc_xml(n)))
                .unwrap_or_default();
            format!(
                "<div class=\"metric{focal_cls}\">\n          <div class=\"metric-label\">{}</div>\n          <div class=\"metric-value\">{}</div>\n          {note_html}\n        </div>",
                esc_xml(&m.label),
                esc_xml(&m.value),
            )
        })
        .collect::<Vec<_>>()
        .join("\n        ");

    let blocks_html = page
        .blocks
        .iter()
        .enumerate()
        .map(|(si, blk)| {
            let title = if blk.title.is_empty() {
                &page.title
            } else {
                &blk.title
            };
            let theme_btn = if si == 0 {
                format!("<button type=\"button\" class=\"tool-btn\" data-theme-toggle>{theme_label}</button>")
            } else {
                String::new()
            };
            format!(
                "<section data-section=\"{si}\">\n      <div class=\"section-head\">\n        <div>\n          <h2>{}</h2>\n          <span class=\"section-meta\">{}</span>\n        </div>\n        <div class=\"toolbar\">\n          <button type=\"button\" class=\"tool-btn\" data-clear-focus hidden>Clear focus</button>\n          <button type=\"button\" class=\"tool-btn\" data-download-svg=\"{si}\">Download SVG</button>\n          {theme_btn}\n        </div>\n      </div>\n      <div class=\"diagram-frame\">\n        <div class=\"diagram-container\">\n          {}\n        </div>\n      </div>\n    </section>",
                esc_xml(title),
                esc_xml(&blk.meta),
                blk.svg
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n    ");

    let cards_html = if let Some(cards) = page.cards.as_ref().filter(|c| !c.is_empty()) {
        let heading = page.cards_heading.as_deref().unwrap_or("Findings");
        let meta_html = page
            .cards_meta
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|m| format!("<span class=\"section-meta\">{}</span>", esc_xml(m)))
            .unwrap_or_default();
        let items = cards
            .iter()
            .map(|c| {
                let tone = c.tone.unwrap_or(EditorialTone::Default).as_str();
                let rule_attr = c
                    .rule_name
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|r| format!(" data-rule=\"{}\"", esc_xml(r)))
                    .unwrap_or_default();
                let filter_cls = if c.rule_name.as_deref().is_some_and(|s| !s.is_empty()) {
                    " is-filterable"
                } else {
                    ""
                };
                let badge_attr = match_rule_badge(&c.title)
                    .map(|b| format!(" data-badge=\"{}\"", esc_xml(b)))
                    .unwrap_or_default();
                let steps_html = c
                    .steps
                    .as_ref()
                    .filter(|s| !s.is_empty())
                    .map(|steps| {
                        let lis = steps
                            .iter()
                            .map(|st| format!("<li>{}</li>", esc_xml(st)))
                            .collect::<Vec<_>>()
                            .join("");
                        format!("<ol start=\"0\">{lis}</ol>")
                    })
                    .unwrap_or_default();
                let note_html = c
                    .note
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|n| format!("<p><code>{}</code></p>", esc_xml(n)))
                    .unwrap_or_default();
                format!(
                    "<article class=\"card tone-{tone}{filter_cls}\"{rule_attr}{badge_attr}>\n          <div class=\"card-header\">\n            <span class=\"card-dot {tone}\"></span>\n            <h3>{}</h3>\n          </div>\n          <p>{}</p>\n          {steps_html}\n          {note_html}\n        </article>",
                    esc_xml(&c.title),
                    esc_xml(&c.summary),
                )
            })
            .collect::<Vec<_>>()
            .join("\n        ");
        format!(
            "<section>\n      <div class=\"section-head\">\n        <h2>{}</h2>\n        {meta_html}\n      </div>\n      <div class=\"{card_grid_class}\">\n        {items}\n      </div>\n    </section>",
            esc_xml(heading),
        )
    } else {
        String::new()
    };

    let ledger_html = if let Some(ledger) = page.ledger.as_ref().filter(|l| !l.is_empty()) {
        let heading = page
            .ledger_heading
            .as_deref()
            .unwrap_or("Verification Ledger");
        let meta_html = page
            .ledger_meta
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|m| format!("<span class=\"section-meta\">{}</span>", esc_xml(m)))
            .unwrap_or_default();
        let items = ledger
            .iter()
            .map(|item| {
                let tone = item.tone.unwrap_or(EditorialTone::Default).as_str();
                let kind_html = item
                    .kind
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|k| format!("<span class=\"ledger-kind\">{}</span>", esc_xml(k)))
                    .unwrap_or_default();
                let stmt_html = item
                    .statement
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|st| format!("<pre class=\"ledger-code\">{}</pre>", esc_xml(st)))
                    .unwrap_or_default();
                let given_html = item
                    .given
                    .as_ref()
                    .filter(|g| !g.is_empty())
                    .map(|gs| {
                        let codes = gs
                            .iter()
                            .map(|g| format!("<code>{}</code>", esc_xml(g)))
                            .collect::<Vec<_>>()
                            .join(" ");
                        format!("<div class=\"ledger-row\"><span class=\"ledger-key\">Given</span>{codes}</div>")
                    })
                    .unwrap_or_default();
                let uses_html = item
                    .uses
                    .as_ref()
                    .filter(|u| !u.is_empty())
                    .map(|us| {
                        let codes = us
                            .iter()
                            .map(|u| format!("<code>{}</code>", esc_xml(u)))
                            .collect::<Vec<_>>()
                            .join(" ");
                        format!("<div class=\"ledger-row\"><span class=\"ledger-key\">Uses</span>{codes}</div>")
                    })
                    .unwrap_or_default();
                let note_html = item
                    .note
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|n| format!("<p>{}</p>", esc_xml(n)))
                    .unwrap_or_default();
                let tactics_html = item
                    .tactics
                    .as_ref()
                    .filter(|t| !t.is_empty())
                    .map(|ts| {
                        let plural = if ts.len() == 1 { "" } else { "s" };
                        format!(
                            "<details class=\"ledger-details\"><summary>Tactics ({} step{plural})</summary><pre class=\"ledger-code\">{}</pre></details>",
                            ts.len(),
                            esc_xml(&ts.join("\n"))
                        )
                    })
                    .unwrap_or_default();
                format!(
                    "<article class=\"ledger-entry tone-{tone}\">\n          <div class=\"ledger-head\">\n            <span class=\"ledger-index\">{}</span>\n            <span class=\"ledger-title\">{}</span>\n            {kind_html}\n          </div>\n          {stmt_html}\n          {given_html}\n          {uses_html}\n          {note_html}\n          {tactics_html}\n        </article>",
                    esc_xml(&item.index),
                    esc_xml(&item.title),
                )
            })
            .collect::<Vec<_>>()
            .join("\n        ");
        format!(
            "<section>\n      <div class=\"section-head\">\n        <h2>{}</h2>\n        {meta_html}\n      </div>\n      <div class=\"ledger-list\">\n        {items}\n      </div>\n    </section>",
            esc_xml(heading),
        )
    } else {
        String::new()
    };

    let notes_html = if let Some(notes) = page.notes.as_ref().filter(|n| !n.is_empty()) {
        let heading = page
            .notes_heading
            .as_deref()
            .unwrap_or("Scope & Verification Notes");
        let lis = notes
            .iter()
            .map(|n| format!("<li>{}</li>", esc_xml(n)))
            .collect::<Vec<_>>()
            .join("\n          ");
        format!(
            "<section>\n      <div class=\"card\">\n        <div class=\"card-header\">\n          <span class=\"card-dot muted\"></span>\n          <h3>{}</h3>\n        </div>\n        <ul>\n          {lis}\n        </ul>\n      </div>\n    </section>",
            esc_xml(heading),
        )
    } else {
        String::new()
    };

    let table_html = if let Some(rows) = page.table_rows.as_ref().filter(|r| !r.is_empty()) {
        let heading = page
            .table_heading
            .as_deref()
            .unwrap_or("Full diagram items");
        let default_headers = ["Item".to_string(), "Details".to_string()];
        let headers = page
            .table_headers
            .as_deref()
            .unwrap_or(&default_headers);
        let ths = headers
            .iter()
            .map(|h| format!("<th>{}</th>", esc_xml(h)))
            .collect::<Vec<_>>()
            .join("");
        let trs = rows
            .iter()
            .map(|row| {
                let tds = row
                    .iter()
                    .enumerate()
                    .map(|(ci, cell)| {
                        if ci == 2 {
                            format!("<td><code>{}</code></td>", esc_xml(cell))
                        } else {
                            format!("<td>{}</td>", esc_xml(cell))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("");
                format!("<tr>{tds}</tr>")
            })
            .collect::<Vec<_>>()
            .join("\n          ");
        format!(
            "<details>\n      <summary>{}</summary>\n      <table>\n        <thead>\n          <tr>{ths}</tr>\n        </thead>\n        <tbody>\n          {trs}\n        </tbody>\n      </table>\n    </details>",
            esc_xml(heading),
        )
    } else {
        String::new()
    };

    Ok(format!(
        r#"<!doctype html>
<html lang="en"{html_theme_attr}>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>{title}</title>
  <style>
    *, *::before, *::after {{ box-sizing: border-box; margin: 0; padding: 0; }}
    :root {{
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
      --font-sans:         {FONT_SANS};
      --font-serif:        'Instrument Serif', 'Georgia', serif;
      --font-mono:         {FONT_MONO};
    }}
    :root[data-theme="light"] {{
      color-scheme: light;
    }}
    @media (prefers-color-scheme: dark) {{
      :root:not([data-theme="light"]) {{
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
      }}
    }}
    :root[data-theme="dark"] {{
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
    }}{profile_css_block}

    body {{
      font-family: var(--font-sans);
      background: var(--color-paper);
      color: var(--color-ink);
      line-height: 1.55;
      padding: 2rem 1.5rem 3rem;
    }}

    .container {{
      max-width: 1120px;
      margin: 0 auto;
      display: flex;
      flex-direction: column;
      gap: 1.5rem;
    }}
    .container > * {{
      min-width: 0;
      max-width: 100%;
    }}

    .header {{
      border-bottom: 1px solid var(--color-rule);
      padding-bottom: 1.25rem;
    }}
    .eyebrow {{
      font-family: var(--font-mono);
      font-size: 0.7rem;
      font-weight: 600;
      letter-spacing: 0.16em;
      text-transform: uppercase;
      color: var(--color-soft);
      margin-bottom: 0.45rem;
    }}
    h1 {{
      font-family: var(--font-serif);
      font-size: clamp(1.75rem, 2.8vw + 0.75rem, 2.4rem);
      font-weight: 400;
      letter-spacing: -0.02em;
      line-height: 1.1;
      color: var(--color-ink);
      margin-bottom: 0.45rem;
    }}
    .subtitle {{
      font-size: 0.95rem;
      color: var(--color-muted);
      max-width: 72ch;
      margin-bottom: 1rem;
    }}

    .metrics {{
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
      gap: 0.75rem;
    }}
    .metric {{
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 8px;
      padding: 0.75rem 0.95rem;
    }}
    .metric.focal {{
      background: var(--color-accent-tint);
      border-color: rgba(220,38,38,0.45);
    }}
    .metric-label {{
      font-family: var(--font-mono);
      font-size: 0.68rem;
      letter-spacing: 0.12em;
      text-transform: uppercase;
      color: var(--color-soft);
      margin-bottom: 0.2rem;
    }}
    .metric.focal .metric-label {{ color: var(--color-accent); }}
    .metric-value {{
      font-family: var(--font-serif);
      font-size: 1.5rem;
      line-height: 1.1;
      color: var(--color-ink);
    }}
    .metric-note {{
      font-size: 0.76rem;
      color: var(--color-muted);
      margin-top: 0.15rem;
    }}

    .section-head {{
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: baseline;
      gap: 0.75rem;
      margin-bottom: 0.75rem;
    }}
    h2 {{
      font-family: var(--font-serif);
      font-size: 1.4rem;
      font-weight: 400;
      letter-spacing: -0.015em;
      color: var(--color-ink);
    }}
    .section-meta {{
      font-family: var(--font-mono);
      font-size: 0.72rem;
      color: var(--color-soft);
    }}
    .toolbar {{
      display: inline-flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 0.45rem;
      margin-left: auto;
    }}
    .tool-btn {{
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
    }}
    .tool-btn:hover {{
      color: var(--color-ink);
      border-color: var(--color-soft);
      background: var(--color-paper-2);
    }}
    .tool-btn[hidden] {{ display: none; }}
    .card.is-filterable {{ cursor: pointer; transition: box-shadow 0.15s ease, transform 0.12s ease; }}
    .card.is-filterable:hover {{ transform: translateY(-1px); }}
    .card.is-active {{ box-shadow: 0 0 0 2px var(--color-accent); }}
    @media print {{ .toolbar {{ display: none; }} }}

    .diagram-frame {{
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 10px;
      padding: 0.75rem;
    }}
    .diagram-container {{
      width: 100%;
      overflow-x: auto;
    }}
    .diagram-container svg {{
      width: 100%;
      height: auto;
      display: block;
    }}
    .diagram-container svg .node {{
      cursor: pointer;
      transition: opacity 0.15s ease;
    }}
    .diagram-container svg .edge,
    .diagram-container svg .edge-label {{
      cursor: pointer;
      transition: opacity 0.15s ease;
    }}
    .diagram-container svg.is-hovering .edge:not(.is-dim) path.edge-stroke {{
      stroke-width: 2.5px;
    }}
    .diagram-container svg.is-hovering .node.is-dim,
    .diagram-container svg.is-hovering .edge.is-dim,
    .diagram-container svg.is-hovering .edge-label.is-dim {{
      opacity: 0.22;
    }}
    @media print {{
      .diagram-container {{ overflow-x: visible; }}
      .diagram-container svg {{ min-width: 0 !important; }}
    }}

    .cards-asymmetric {{
      display: grid;
      grid-template-columns: 1.15fr 1fr 0.95fr;
      gap: 1rem;
    }}
    .cards-two {{
      display: grid;
      grid-template-columns: 1.15fr 0.85fr;
      gap: 1rem;
    }}
    .cards-one {{
      display: grid;
      grid-template-columns: 1fr;
      gap: 1rem;
    }}
    @media (max-width: 900px) {{
      .cards-asymmetric, .cards-two {{ grid-template-columns: 1fr; }}
    }}

    .card {{
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 8px;
      padding: 1.1rem;
      display: flex;
      flex-direction: column;
      gap: 0.65rem;
    }}
    .card.tone-focal {{ border-left: 3px solid var(--color-accent); }}
    .card.tone-warn {{ border-left: 3px solid #d97706; }}
    .card.tone-closed {{ border-left: 3px solid #059669; }}
    .card-header {{
      display: flex;
      align-items: center;
      gap: 0.55rem;
      padding-bottom: 0.6rem;
      border-bottom: 1px solid var(--color-rule);
    }}
    .card-dot {{
      width: 7px;
      height: 7px;
      border-radius: 50%;
      flex-shrink: 0;
      background: var(--color-muted);
    }}
    .card-dot.focal {{ background: var(--color-accent); }}
    .card-dot.warn {{ background: #d97706; }}
    .card-dot.link {{ background: var(--color-link); }}
    .card-dot.closed {{ background: #059669; }}
    .card h3 {{
      font-family: var(--font-mono);
      font-size: 0.84rem;
      font-weight: 600;
      color: var(--color-ink);
    }}
    .card p, .card li {{
      font-size: 0.84rem;
      color: var(--color-muted);
    }}
    .card ol {{
      padding-left: 1.25rem;
      display: grid;
      gap: 0.2rem;
    }}
    .card ul {{
      list-style: none;
      display: grid;
      gap: 0.3rem;
    }}
    .card ul li {{
      padding-left: 0.85rem;
      position: relative;
    }}
    .card ul li::before {{
      content: '—';
      position: absolute;
      left: 0;
      color: #cbd5e1;
    }}
    code {{
      font-family: var(--font-mono);
      font-size: 0.82em;
      background: var(--color-paper-2);
      padding: 1px 5px;
      border-radius: 3px;
    }}

    .ledger-list {{
      display: flex;
      flex-direction: column;
      gap: 0.75rem;
    }}
    .ledger-entry {{
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 8px;
      padding: 0.9rem 1.05rem;
      display: flex;
      flex-direction: column;
      gap: 0.5rem;
    }}
    .ledger-entry.tone-focal {{ border-left: 3px solid var(--color-accent); }}
    .ledger-entry.tone-warn {{ border-left: 3px solid #d97706; }}
    .ledger-entry.tone-link {{ border-left: 3px solid var(--color-link); }}
    .ledger-entry.tone-closed {{ border-left: 3px solid #059669; }}
    .ledger-head {{
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 0.5rem;
    }}
    .ledger-index {{
      font-family: var(--font-mono);
      font-size: 0.72rem;
      font-weight: 600;
      padding: 1px 6px;
      border-radius: 4px;
      background: var(--color-paper-2);
      color: var(--color-ink);
    }}
    .ledger-title {{
      font-family: var(--font-mono);
      font-size: 0.84rem;
      font-weight: 600;
      color: var(--color-ink);
    }}
    .ledger-kind {{
      margin-left: auto;
      font-family: var(--font-mono);
      font-size: 0.68rem;
      letter-spacing: 0.1em;
      text-transform: uppercase;
      color: var(--color-soft);
      border: 1px solid var(--color-rule);
      padding: 1px 6px;
      border-radius: 4px;
    }}
    .ledger-code {{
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
    }}
    .ledger-row {{
      font-size: 0.8rem;
      color: var(--color-muted);
      display: flex;
      flex-wrap: wrap;
      gap: 0.35rem 0.6rem;
      align-items: baseline;
    }}
    .ledger-key {{
      font-family: var(--font-mono);
      font-size: 0.7rem;
      text-transform: uppercase;
      letter-spacing: 0.08em;
      color: var(--color-soft);
    }}
    .ledger-details {{
      background: var(--color-paper);
      padding: 0.45rem 0.65rem;
    }}
    .ledger-details summary {{
      font-size: 0.74rem;
      color: var(--color-muted);
    }}
    .ledger-details pre {{
      margin-top: 0.45rem;
    }}

    details {{
      background: var(--color-card);
      border: 1px solid var(--color-rule);
      border-radius: 8px;
      padding: 0.9rem 1.1rem;
    }}
    summary {{
      cursor: pointer;
      font-family: var(--font-mono);
      font-size: 0.8rem;
      font-weight: 600;
      color: var(--color-ink);
    }}
    table {{
      width: 100%;
      border-collapse: collapse;
      margin-top: 0.75rem;
      font-size: 0.8rem;
    }}
    th, td {{
      text-align: left;
      padding: 0.5rem 0.65rem;
      border-bottom: 1px solid var(--color-rule);
      vertical-align: top;
    }}
    th {{
      font-family: var(--font-mono);
      font-size: 0.68rem;
      text-transform: uppercase;
      letter-spacing: 0.1em;
      color: var(--color-soft);
      background: var(--color-paper-2);
    }}

    .footer {{
      border-top: 1px solid var(--color-rule);
      padding-top: 1rem;
      font-family: var(--font-mono);
      font-size: 0.72rem;
      color: var(--color-soft);
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      gap: 0.75rem;
    }}
  </style>
</head>
<body>
  <main class="container">
    <header class="header">
      <p class="eyebrow">{eyebrow}</p>
      <h1>{title}</h1>
      <p class="subtitle">{subtitle}</p>
      <div class="metrics">
        {metrics_html}
      </div>
    </header>

    {blocks_html}

    {cards_html}

    {ledger_html}

    {notes_html}

    {table_html}

    <footer class="footer">
      <span>{footer_left}</span>
      <span>{footer_right}</span>
    </footer>
  </main>
  <script>
    (() => {{
      const root = document.documentElement;
      const svgs = [...document.querySelectorAll('.diagram-container svg')];
      const themeBtns = [...document.querySelectorAll('[data-theme-toggle]')];
      const clearBtns = [...document.querySelectorAll('[data-clear-focus]')];
      const cards = [...document.querySelectorAll('.card[data-rule]')];
      const modes = ['auto', 'light', 'dark'];
      let modeIdx = Math.max(0, modes.indexOf(root.getAttribute('data-theme') || 'auto'));
      const applyTheme = () => {{
        const mode = modes[modeIdx];
        if (mode === 'auto') {{
          root.removeAttribute('data-theme');
          for (const s of svgs) s.removeAttribute('data-theme');
        }} else {{
          root.setAttribute('data-theme', mode);
          for (const s of svgs) s.setAttribute('data-theme', mode);
        }}
        const label = 'Theme: ' + mode[0].toUpperCase() + mode.slice(1);
        for (const b of themeBtns) b.textContent = label;
      }};
      for (const b of themeBtns) {{
        b.addEventListener('click', () => {{ modeIdx = (modeIdx + 1) % modes.length; applyTheme(); }});
      }}
      for (const b of document.querySelectorAll('[data-download-svg]')) {{
        b.addEventListener('click', () => {{
          const idx = Number(b.getAttribute('data-download-svg') || '0');
          const target = svgs[idx];
          if (!target) return;
          const xml = '<?xml version="1.0" encoding="UTF-8"?>\n' + new XMLSerializer().serializeToString(target);
          const blob = new Blob([xml], {{ type: 'image/svg+xml;charset=utf-8' }});
          const url = URL.createObjectURL(blob);
          const a = document.createElement('a');
          a.href = url;
          a.download = (target.id || 'statechart') + '.svg';
          a.click();
          setTimeout(() => URL.revokeObjectURL(url), 1000);
        }});
      }}

      let pinned = null;
      const syncClear = () => {{
        for (const b of clearBtns) b.hidden = !pinned;
      }};
      const clearAll = () => {{
        pinned = null;
        for (const c of cards) c.classList.remove('is-active');
        for (const svg of svgs) {{
          svg.classList.remove('is-hovering');
          for (const el of svg.querySelectorAll('.node, .edge, .edge-label')) el.classList.remove('is-dim');
        }}
        syncClear();
      }};
      const focusNode = (svg, id) => {{
        const nodes = [...svg.querySelectorAll('.node')];
        const edges = [...svg.querySelectorAll('.edge')];
        const labels = [...svg.querySelectorAll('.edge-label')];
        const related = new Set([id]);
        for (const e of edges) {{
          const f = e.getAttribute('data-from');
          const t = e.getAttribute('data-to');
          if (f === id || t === id) {{
            if (f) related.add(f);
            if (t) related.add(t);
          }}
        }}
        svg.classList.add('is-hovering');
        for (const other of nodes) other.classList.toggle('is-dim', !related.has(other.getAttribute('data-id')));
        for (const el of [...edges, ...labels]) {{
          const f = el.getAttribute('data-from');
          const t = el.getAttribute('data-to');
          el.classList.toggle('is-dim', f !== id && t !== id);
        }}
      }};
      const focusRule = (rule, badge) => {{
        const hasToken = (attr, token) => Boolean(token && attr && attr.split(',').includes(token));
        for (const svg of svgs) {{
          const nodes = [...svg.querySelectorAll('.node')];
          const edges = [...svg.querySelectorAll('.edge')];
          const labels = [...svg.querySelectorAll('.edge-label')];
          const activeEdges = edges.filter((e) => hasToken(e.getAttribute('data-rules'), rule) || hasToken(e.getAttribute('data-badges'), badge));
          const activeNodes = new Set();
          for (const n of nodes) {{
            if (hasToken(n.getAttribute('data-rules'), rule) || hasToken(n.getAttribute('data-badges'), badge)) {{
              const nid = n.getAttribute('data-id');
              if (nid) activeNodes.add(nid);
            }}
          }}
          for (const e of activeEdges) {{
            const f = e.getAttribute('data-from');
            const t = e.getAttribute('data-to');
            if (f) activeNodes.add(f);
            if (t) activeNodes.add(t);
          }}
          svg.classList.add('is-hovering');
          for (const n of nodes) n.classList.toggle('is-dim', !activeNodes.has(n.getAttribute('data-id')));
          for (const el of [...edges, ...labels]) {{
            const match = hasToken(el.getAttribute('data-rules'), rule) || hasToken(el.getAttribute('data-badges'), badge);
            el.classList.toggle('is-dim', !match);
          }}
        }}
      }};

      const focusEdge = (svg, from, to) => {{
        const nodes = [...svg.querySelectorAll('.node')];
        const edges = [...svg.querySelectorAll('.edge')];
        const labels = [...svg.querySelectorAll('.edge-label')];
        const activeNodes = new Set([from, to]);
        svg.classList.add('is-hovering');
        for (const other of nodes) other.classList.toggle('is-dim', !activeNodes.has(other.getAttribute('data-id')));
        for (const el of [...edges, ...labels]) {{
          const match = el.getAttribute('data-from') === from && el.getAttribute('data-to') === to;
          el.classList.toggle('is-dim', !match);
        }}
      }};

      for (const b of clearBtns) b.addEventListener('click', clearAll);
      document.addEventListener('keydown', (e) => {{ if (e.key === 'Escape' && pinned) clearAll(); }});

      for (const svg of svgs) {{
        svg.addEventListener('click', (e) => {{
          if (pinned && (pinned.type === 'node' || pinned.type === 'edge') && !e.target.closest('.node, .edge, .edge-label')) clearAll();
        }});
        for (const n of svg.querySelectorAll('.node')) {{
          n.addEventListener('mouseenter', () => {{
            if (pinned) return;
            const id = n.getAttribute('data-id');
            if (id) focusNode(svg, id);
          }});
          n.addEventListener('mouseleave', () => {{
            if (pinned) return;
            clearAll();
          }});
          n.addEventListener('click', (ev) => {{
            ev.stopPropagation();
            const id = n.getAttribute('data-id');
            if (!id) return;
            if (pinned && pinned.type === 'node' && pinned.id === id && pinned.svg === svg) {{
              clearAll();
              return;
            }}
            clearAll();
            pinned = {{ type: 'node', id, svg }};
            focusNode(svg, id);
            syncClear();
          }});
        }}
        for (const el of svg.querySelectorAll('.edge, .edge-label')) {{
          const from = el.getAttribute('data-from');
          const to = el.getAttribute('data-to');
          if (!from || !to) continue;
          el.addEventListener('mouseenter', () => {{
            if (pinned) return;
            focusEdge(svg, from, to);
          }});
          el.addEventListener('mouseleave', () => {{
            if (pinned) return;
            clearAll();
          }});
          el.addEventListener('click', (ev) => {{
            ev.stopPropagation();
            if (pinned && pinned.type === 'edge' && pinned.from === from && pinned.to === to && pinned.svg === svg) {{
              clearAll();
              return;
            }}
            clearAll();
            pinned = {{ type: 'edge', from, to, svg }};
            focusEdge(svg, from, to);
            syncClear();
          }});
        }}
      }}

      for (const card of cards) {{
        card.addEventListener('click', () => {{
          const rule = card.getAttribute('data-rule') || '';
          const badge = card.getAttribute('data-badge') || '';
          if (pinned && pinned.type === 'rule' && pinned.rule === rule) {{
            clearAll();
            return;
          }}
          clearAll();
          pinned = {{ type: 'rule', rule }};
          card.classList.add('is-active');
          focusRule(rule, badge);
          syncClear();
        }});
      }}
    }})();
  </script>
</body>
</html>
"#,
        title = esc_xml(&page.title),
        eyebrow = esc_xml(&page.eyebrow),
        subtitle = esc_xml(&page.subtitle),
        footer_left = esc_xml(&page.footer_left),
        footer_right = esc_xml(&page.footer_right),
    ))
}
