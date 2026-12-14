use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;

use crate::charts::{
    HeatmapDiagram, HeatmapMode, RadarDiagram, TreemapFunnelDiagram, WaterfallDiagram,
    WaterfallStepKind,
};
use crate::delta::DeltaDiagram;
use crate::document::DiagramDocument;
use crate::editorial::types::{
    Direction, EditorialNode, EditorialNodeShape, EditorialPage, EditorialSection,
};
use crate::er::{ErDiagram, ErRelationKind};
use crate::gantt::{GanttDiagram, GanttStatus};
use crate::gitgraph::{GitCommitType, GitGraphDiagram};
use crate::packet::PacketDiagram;
use crate::process::{
    FishboneDiagram, KanbanDiagram, LoopDiagram, SecurityMatrixDiagram, TraceabilityDiagram,
};
use crate::quadrant::QuadrantDiagram;
use crate::sankey::SankeyDiagram;
use crate::sequence::{
    SequenceArrowKind, SequenceDiagram, SequenceEvent, SequenceNotePlacement,
};
use crate::swimlane::{SwimlaneDiagram, SwimlaneNodeShape};
use crate::systems::{EventModelDiagram, ServiceBlueprintDiagram, WardleyDiagram, WardleyStage};
use crate::timeline::{LayerStackDiagram, TimelineDiagram};
use crate::xychart::{PieChartDiagram, XyChartDiagram, XySeriesKind};

#[derive(Clone, Copy)]
struct Glyphs {
    tl: char,
    tr: char,
    bl: char,
    br: char,
    h: char,
    v: char,
    lt: char,
    rt: char,
    cross: char,
    rule: char,
    arrow_r_head: char,
    arrow_l_head: char,
    arrow_d_head: char,
    bullet: char,
    diamond: char,
    circle_open: char,
    cross_x: char,
    bar_done: char,
    bar_active: char,
    bar_norm: char,
    bar_crit: char,
    dash_h: char,
}

const UNICODE_GLYPHS: Glyphs = Glyphs {
    tl: '┌',
    tr: '┐',
    bl: '└',
    br: '┘',
    h: '─',
    v: '│',
    lt: '├',
    rt: '┤',
    cross: '┼',
    rule: '═',
    arrow_r_head: '►',
    arrow_l_head: '◄',
    arrow_d_head: '▼',
    bullet: '●',
    diamond: '◆',
    circle_open: '◎',
    cross_x: '✕',
    bar_done: '█',
    bar_active: '▓',
    bar_norm: '░',
    bar_crit: '▓',
    dash_h: '┄',
};

const ASCII_GLYPHS: Glyphs = Glyphs {
    tl: '+',
    tr: '+',
    bl: '+',
    br: '+',
    h: '-',
    v: '|',
    lt: '+',
    rt: '+',
    cross: '+',
    rule: '=',
    arrow_r_head: '>',
    arrow_l_head: '<',
    arrow_d_head: 'v',
    bullet: '*',
    diamond: '*',
    circle_open: 'O',
    cross_x: 'x',
    bar_done: '#',
    bar_active: '=',
    bar_norm: '-',
    bar_crit: '!',
    dash_h: '-',
};

fn glyphs(ascii_only: bool) -> Glyphs {
    if ascii_only {
        ASCII_GLYPHS
    } else {
        UNICODE_GLYPHS
    }
}

fn clean_text(raw: &str, ascii_only: bool) -> String {
    let normalized = raw.replace('\r', "").replace('\n', " ");
    if !ascii_only {
        return normalized;
    }
    let mut out = String::with_capacity(normalized.len());
    for ch in normalized.chars() {
        if ch.is_ascii() {
            out.push(ch);
            continue;
        }
        match ch {
            '→' | '➔' | '➜' | '►' | '▸' => out.push_str("->"),
            '←' | '◄' | '◂' => out.push_str("<-"),
            '↔' => out.push_str("<->"),
            '↑' | '▲' | '↗' => out.push('^'),
            '↓' | '▼' => out.push('v'),
            '—' | '–' | '─' | '━' | '┄' => out.push('-'),
            '═' => out.push('='),
            '│' | '┃' | '┆' => out.push('|'),
            '┌' | '┐' | '└' | '┘' | '├' | '┤' | '┬' | '┴' | '┼' => out.push('+'),
            '…' => out.push_str("..."),
            '·' | '•' | '●' | '◆' | '▪' => out.push('*'),
            '○' | '◎' => out.push('o'),
            '✕' | '×' => out.push('x'),
            '‘' | '’' => out.push('\''),
            '“' | '”' => out.push('"'),
            '\u{00a0}' => out.push(' '),
            _ => out.push('?'),
        }
    }
    out
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn truncate_chars(s: &str, max_len: usize) -> String {
    let count = char_len(s);
    if count <= max_len {
        return s.to_string();
    }
    if max_len <= 1 {
        return s.chars().take(max_len).collect();
    }
    let mut out: String = s.chars().take(max_len - 1).collect();
    out.push('~');
    out
}

fn pad_right(s: &str, width: usize) -> String {
    let len = char_len(s);
    if len >= width {
        s.to_string()
    } else {
        format!("{s}{}", " ".repeat(width - len))
    }
}

fn center_str(s: &str, width: usize) -> String {
    let len = char_len(s);
    if len >= width {
        return s.to_string();
    }
    let left = (width - len) / 2;
    let right = width - len - left;
    format!("{}{s}{}", " ".repeat(left), " ".repeat(right))
}

fn repeat_char(ch: char, n: usize) -> String {
    std::iter::repeat_n(ch, n).collect()
}

struct CharCanvas {
    rows: Vec<Vec<char>>,
}

impl CharCanvas {
    fn new(width: usize, height: usize) -> Self {
        Self {
            rows: vec![vec![' '; width.max(1)]; height.max(1)],
        }
    }

    fn set(&mut self, x: usize, y: usize, ch: char) {
        if y < self.rows.len() && x < self.rows[y].len() {
            self.rows[y][x] = ch;
        }
    }

    fn write_str(&mut self, x: usize, y: usize, text: &str) {
        for (i, ch) in text.chars().enumerate() {
            self.set(x + i, y, ch);
        }
    }

    fn draw_box(&mut self, x: usize, y: usize, w: usize, h: usize, g: Glyphs) {
        if w < 2 || h < 2 {
            return;
        }
        self.set(x, y, g.tl);
        self.set(x + w - 1, y, g.tr);
        self.set(x, y + h - 1, g.bl);
        self.set(x + w - 1, y + h - 1, g.br);
        for dx in 1..(w - 1) {
            self.set(x + dx, y, g.h);
            self.set(x + dx, y + h - 1, g.h);
        }
        for dy in 1..(h - 1) {
            self.set(x, y + dy, g.v);
            self.set(x + w - 1, y + dy, g.v);
        }
    }

    fn render(&self) -> String {
        let mut lines: Vec<String> = self
            .rows
            .iter()
            .map(|row| {
                let s: String = row.iter().collect();
                s.trim_end().to_string()
            })
            .collect();
        while lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        lines.join("\n")
    }
}

fn push_header(out: &mut String, title: Option<&str>, subtitle: Option<&str>, g: Glyphs, ascii: bool) {
    if let Some(t) = title.map(str::trim).filter(|s| !s.is_empty()) {
        let ct = clean_text(t, ascii);
        let _ = writeln!(out, "{ct}");
        if let Some(sub) = subtitle.map(str::trim).filter(|s| !s.is_empty()) {
            let cs = clean_text(sub, ascii);
            let _ = writeln!(out, "{cs}");
            let rule_len = char_len(&ct).max(char_len(&cs)).clamp(12, 72);
            let _ = writeln!(out, "{}", repeat_char(g.rule, rule_len));
        } else {
            let rule_len = char_len(&ct).clamp(12, 72);
            let _ = writeln!(out, "{}", repeat_char(g.rule, rule_len));
        }
        out.push('\n');
    } else if let Some(sub) = subtitle.map(str::trim).filter(|s| !s.is_empty()) {
        let cs = clean_text(sub, ascii);
        let _ = writeln!(out, "{cs}");
        let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(&cs).clamp(12, 72)));
        out.push('\n');
    }
}

fn draw_text_box(lines: &[String], g: Glyphs) -> Vec<String> {
    let inner_w = lines.iter().map(|l| char_len(l)).max().unwrap_or(4).max(4);
    let mut out = Vec::with_capacity(lines.len() + 2);
    out.push(format!("{}{}{}", g.tl, repeat_char(g.h, inner_w + 2), g.tr));
    for line in lines {
        out.push(format!("{} {} {}", g.v, pad_right(line, inner_w), g.v));
    }
    out.push(format!("{}{}{}", g.bl, repeat_char(g.h, inner_w + 2), g.br));
    out
}

fn format_node_lines(node: &EditorialNode, g: Glyphs, ascii: bool) -> Vec<String> {
    let mut lines = Vec::new();
    let mut prefix = String::new();
    if node.start == Some(true) {
        prefix.push(g.bullet);
        prefix.push(' ');
    } else if node.shape == Some(EditorialNodeShape::Diamond) {
        prefix.push(g.diamond);
        prefix.push(' ');
    }
    let mut title = format!("{prefix}{}", clean_text(&node.label, ascii));
    if node.end == Some(true) {
        title.push_str(" [end]");
    }
    if let Some(ref tag) = node.tag {
        if !tag.trim().is_empty() {
            let _ = write!(title, " [{}]", clean_text(tag.trim(), ascii));
        }
    }
    lines.push(title);

    if let Some(ref sub) = node.sublabel {
        if !sub.trim().is_empty() {
            lines.push(clean_text(sub.trim(), ascii));
        }
    } else if let Some(ref subs) = node.sublabel_lines {
        for s in subs.iter().take(2) {
            if !s.trim().is_empty() {
                lines.push(clean_text(s.trim(), ascii));
            }
        }
    }
    if let Some(ref zone) = node.zone {
        if !zone.trim().is_empty() {
            lines.push(format!("@ {}", clean_text(zone.trim(), ascii)));
        }
    }
    lines
}

fn compute_ranks(section: &EditorialSection) -> Vec<Vec<usize>> {
    let n = section.nodes.len();
    if n == 0 {
        return Vec::new();
    }
    let mut id_to_idx: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, node) in section.nodes.iter().enumerate() {
        id_to_idx.insert(node.id.as_str(), i);
    }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut indeg: Vec<usize> = vec![0; n];
    for e in &section.edges {
        if let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str()))
        {
            if u != v && !adj[u].contains(&v) {
                adj[u].push(v);
                indeg[v] += 1;
            }
        }
    }

    let mut ranks: Vec<usize> = section
        .nodes
        .iter()
        .map(|node| node.rank_hint.unwrap_or(0))
        .collect();
    let mut q: VecDeque<usize> = VecDeque::new();
    for (i, &d) in indeg.iter().enumerate() {
        if d == 0 {
            q.push_back(i);
        }
    }
    let mut visited = 0usize;
    while let Some(u) = q.pop_front() {
        visited += 1;
        for &v in &adj[u] {
            ranks[v] = ranks[v].max(ranks[u] + 1);
            indeg[v] -= 1;
            if indeg[v] == 0 {
                q.push_back(v);
            }
        }
    }
    if visited < n {
        // Fallback for cycles: assign remaining nodes monotonically
        for i in 0..n {
            if indeg[i] > 0 {
                let mut base = ranks[i];
                for e in &section.edges {
                    if let (Some(&u), Some(&v)) =
                        (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str()))
                    {
                        if v == i && u < i {
                            base = base.max(ranks[u] + 1);
                        }
                    }
                }
                ranks[i] = base;
            }
        }
    }

    let max_rank = ranks.iter().copied().max().unwrap_or(0);
    let mut buckets = vec![Vec::new(); max_rank + 1];
    for (i, &r) in ranks.iter().enumerate() {
        buckets[r].push(i);
    }
    buckets.into_iter().filter(|b| !b.is_empty()).collect()
}

fn render_section_text(section: &EditorialSection, g: Glyphs, ascii: bool) -> String {
    let mut out = String::new();
    push_header(
        &mut out,
        section.title.as_deref(),
        section.subtitle.as_deref(),
        g,
        ascii,
    );

    if section.nodes.is_empty() {
        out.push_str("(empty diagram)\n");
        return out;
    }

    let buckets = compute_ranks(section);
    let node_boxes: Vec<Vec<String>> = section
        .nodes
        .iter()
        .map(|node| draw_text_box(&format_node_lines(node, g, ascii), g))
        .collect();

    if section.direction == Direction::LR {
        let col_widths: Vec<usize> = buckets
            .iter()
            .map(|b| {
                b.iter()
                    .map(|&idx| node_boxes[idx].first().map_or(0, |l| char_len(l)))
                    .max()
                    .unwrap_or(6)
            })
            .collect();
        let conn_w = 5usize; // " ──► " or " --> "
        let total_w: usize = col_widths.iter().sum::<usize>()
            + col_widths.len().saturating_sub(1) * conn_w;

        if total_w <= 120 {
            let mut col_x = Vec::with_capacity(buckets.len());
            let mut cur_x = 0usize;
            for &cw in &col_widths {
                col_x.push(cur_x);
                cur_x += cw + conn_w;
            }
            let total_h = buckets
                .iter()
                .map(|b| {
                    b.iter()
                        .map(|&idx| node_boxes[idx].len())
                        .sum::<usize>()
                        + b.len().saturating_sub(1)
                })
                .max()
                .unwrap_or(3);

            let mut canvas = CharCanvas::new(total_w, total_h);
            for (ci, bucket) in buckets.iter().enumerate() {
                let mut cy = 0usize;
                for &ni in bucket {
                    for (dy, line) in node_boxes[ni].iter().enumerate() {
                        canvas.write_str(col_x[ci], cy + dy, line);
                    }
                    cy += node_boxes[ni].len() + 1;
                }
                if ci + 1 < buckets.len() {
                    let mid_y = (node_boxes[bucket[0]].len() / 2).min(total_h - 1);
                    let arrow_x = col_x[ci] + char_len(&node_boxes[bucket[0]][0]);
                    let target_x = col_x[ci + 1];
                    for ax in arrow_x..target_x.saturating_sub(1) {
                        canvas.set(ax, mid_y, g.h);
                    }
                    if target_x > arrow_x {
                        canvas.set(target_x - 1, mid_y, g.arrow_r_head);
                    }
                }
            }
            out.push_str(&canvas.render());
            out.push('\n');
        } else {
            render_ranks_vertical(&mut out, &buckets, &node_boxes, g);
        }
    } else {
        render_ranks_vertical(&mut out, &buckets, &node_boxes, g);
    }

    if !section.edges.is_empty() {
        let mut label_by_id: BTreeMap<&str, String> = BTreeMap::new();
        for node in &section.nodes {
            label_by_id.insert(node.id.as_str(), clean_text(&node.label, ascii));
        }
        out.push('\n');
        let _ = writeln!(out, "Edges:");
        for edge in &section.edges {
            let from_lbl = label_by_id
                .get(edge.from.as_str())
                .cloned()
                .unwrap_or_else(|| clean_text(&edge.from, ascii));
            let to_lbl = label_by_id
                .get(edge.to.as_str())
                .cloned()
                .unwrap_or_else(|| clean_text(&edge.to, ascii));
            let line_ch = if edge.dashed == Some(true) || edge.dotted == Some(true) {
                g.dash_h
            } else if edge.thick == Some(true) {
                g.rule
            } else {
                g.h
            };
            let left_arrow = if edge.bidirectional == Some(true) {
                g.arrow_l_head.to_string()
            } else {
                String::new()
            };
            let lbl = edge
                .label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| format!(" [{}] ", clean_text(s, ascii)))
                .unwrap_or_else(|| repeat_char(line_ch, 2));
            let _ = writeln!(
                out,
                "  {from_lbl} {left_arrow}{line_ch}{lbl}{line_ch}{} {to_lbl}",
                g.arrow_r_head
            );
        }
    }

    out
}

fn render_ranks_vertical(
    out: &mut String,
    buckets: &[Vec<usize>],
    node_boxes: &[Vec<String>],
    g: Glyphs,
) {
    for (bi, bucket) in buckets.iter().enumerate() {
        let max_h = bucket
            .iter()
            .map(|&idx| node_boxes[idx].len())
            .max()
            .unwrap_or(0);
        for row in 0..max_h {
            let mut line = String::new();
            for (k, &idx) in bucket.iter().enumerate() {
                if k > 0 {
                    line.push_str("  ");
                }
                let bw = node_boxes[idx].first().map_or(0, |l| char_len(l));
                if let Some(part) = node_boxes[idx].get(row) {
                    line.push_str(&pad_right(part, bw));
                } else {
                    line.push_str(&" ".repeat(bw));
                }
            }
            let _ = writeln!(out, "{}", line.trim_end());
        }
        if bi + 1 < buckets.len() {
            let center_x = node_boxes[bucket[0]]
                .first()
                .map_or(2, |l| char_len(l) / 2);
            let _ = writeln!(out, "{}{}", " ".repeat(center_x), g.v);
            let _ = writeln!(out, "{}{}", " ".repeat(center_x), g.arrow_d_head);
        }
    }
}

fn render_page_text(page: &EditorialPage, g: Glyphs, ascii: bool) -> String {
    let mut out = String::new();
    let ey = clean_text(&page.eyebrow, ascii);
    if !ey.trim().is_empty() {
        let _ = writeln!(out, "[{}]", ey.trim());
    }
    push_header(
        &mut out,
        Some(&page.title),
        Some(&page.subtitle),
        g,
        ascii,
    );

    if !page.metrics.is_empty() {
        let chips: Vec<String> = page
            .metrics
            .iter()
            .map(|m| {
                format!(
                    "[ {}: {} ]",
                    clean_text(&m.label, ascii),
                    clean_text(&m.value, ascii)
                )
            })
            .collect();
        let _ = writeln!(out, "{}\n", chips.join("  "));
    }

    for (idx, section) in page.sections.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(&render_section_text(section, g, ascii));
    }

    if let Some(ref cards) = page.cards {
        if !cards.is_empty() {
            out.push('\n');
            for card in cards {
                let _ = writeln!(
                    out,
                    "  {} {}: {}",
                    g.bullet,
                    clean_text(&card.title, ascii),
                    clean_text(&card.summary, ascii)
                );
            }
        }
    }
    if let Some(ref notes) = page.notes {
        if !notes.is_empty() {
            out.push('\n');
            for note in notes {
                let _ = writeln!(out, "  {} {}", g.bullet, clean_text(note, ascii));
            }
        }
    }

    out
}

fn render_sequence_text(diag: &SequenceDiagram, g: Glyphs, ascii: bool) -> String {
    let mut out = String::new();
    push_header(&mut out, diag.title.as_deref(), diag.subtitle.as_deref(), g, ascii);

    // Collect participants (synthesize if events reference unknown ones)
    let mut p_ids: Vec<String> = Vec::new();
    let mut p_labels: BTreeMap<String, String> = BTreeMap::new();
    for p in &diag.participants {
        if !p_labels.contains_key(&p.id) {
            p_ids.push(p.id.clone());
        }
        let lbl = if p.label.trim().is_empty() {
            clean_text(&p.id, ascii)
        } else {
            clean_text(&p.label, ascii)
        };
        p_labels.insert(p.id.clone(), lbl);
    }
    for ev in &diag.events {
        if let SequenceEvent::Message(m) = ev {
            for id in [&m.from, &m.to] {
                if !p_labels.contains_key(id) {
                    p_ids.push(id.clone());
                    p_labels.insert(id.clone(), clean_text(id, ascii));
                }
            }
        }
    }
    if p_ids.is_empty() {
        out.push_str("(empty sequence diagram)\n");
        return out;
    }

    let col_count = p_ids.len();
    let mut col_idx: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, id) in p_ids.iter().enumerate() {
        col_idx.insert(id.as_str(), i);
    }

    // Determine minimum spacing between adjacent lifelines so labels fit
    let mut gap_widths: Vec<usize> = vec![16; col_count.saturating_sub(1)];
    for ev in &diag.events {
        if let SequenceEvent::Message(m) = ev {
            if let (Some(&a), Some(&b)) = (col_idx.get(m.from.as_str()), col_idx.get(m.to.as_str()))
            {
                if a != b {
                    let lo = a.min(b);
                    let hi = a.max(b);
                    let span = hi - lo;
                    let needed = char_len(&clean_text(&m.label, ascii)) + 8;
                    let per_gap = needed.div_ceil(span);
                    for gw in &mut gap_widths[lo..hi] {
                        *gw = (*gw).max(per_gap);
                    }
                }
            }
        }
    }

    let box_widths: Vec<usize> = p_ids
        .iter()
        .map(|id| (char_len(&p_labels[id]) + 4).max(10))
        .collect();

    let mut centers: Vec<usize> = Vec::with_capacity(col_count);
    let mut cur_x = box_widths[0] / 2 + 2;
    centers.push(cur_x);
    for i in 1..col_count {
        let min_step = (box_widths[i - 1] / 2) + (box_widths[i] / 2) + 4;
        let step = gap_widths[i - 1].max(min_step);
        cur_x += step;
        centers.push(cur_x);
    }
    let total_w = centers.last().unwrap() + box_widths.last().unwrap() / 2 + 24;

    let draw_lifeline_row = |line: &mut Vec<char>, ch: char| {
        for &cx in &centers {
            if cx < line.len() {
                line[cx] = ch;
            }
        }
    };

    // Header boxes
    let mut top = vec![' '; total_w];
    let mut mid = vec![' '; total_w];
    let mut bot = vec![' '; total_w];
    for (i, id) in p_ids.iter().enumerate() {
        let bw = box_widths[i];
        let x0 = centers[i].saturating_sub(bw / 2);
        top[x0] = g.tl;
        top[x0 + bw - 1] = g.tr;
        bot[x0] = g.bl;
        bot[x0 + bw - 1] = g.br;
        for dx in 1..(bw - 1) {
            top[x0 + dx] = g.h;
            bot[x0 + dx] = g.h;
        }
        bot[centers[i]] = g.cross;
        mid[x0] = g.v;
        mid[x0 + bw - 1] = g.v;
        let lbl = center_str(&p_labels[id], bw - 2);
        for (dx, ch) in lbl.chars().enumerate() {
            mid[x0 + 1 + dx] = ch;
        }
    }

    let mut rows: Vec<String> = Vec::new();
    for r in [top, mid, bot] {
        rows.push(r.into_iter().collect::<String>().trim_end().to_string());
    }

    let mut msg_num = 0usize;
    for ev in &diag.events {
        let mut spacer = vec![' '; total_w];
        draw_lifeline_row(&mut spacer, g.v);
        rows.push(spacer.into_iter().collect::<String>().trim_end().to_string());

        match ev {
            SequenceEvent::Message(m) => {
                msg_num += 1;
                let lbl_raw = clean_text(&m.label, ascii);
                let lbl = if diag.autonumber {
                    if lbl_raw.is_empty() {
                        format!("{msg_num}.")
                    } else {
                        format!("{msg_num}. {lbl_raw}")
                    }
                } else {
                    lbl_raw
                };
                let (Some(&a), Some(&b)) =
                    (col_idx.get(m.from.as_str()), col_idx.get(m.to.as_str()))
                else {
                    continue;
                };
                let dashed = m.dashed == Some(true)
                    || matches!(m.arrow_kind, Some(SequenceArrowKind::Reply | SequenceArrowKind::Async));
                let line_ch = if m.thick == Some(true) || m.arrow_kind == Some(SequenceArrowKind::Thick) {
                    g.rule
                } else if dashed {
                    g.dash_h
                } else {
                    g.h
                };

                if a == b {
                    let cx = centers[a];
                    let mut r1 = vec![' '; total_w];
                    let mut r2 = vec![' '; total_w];
                    let mut r3 = vec![' '; total_w];
                    for r in [&mut r1, &mut r2, &mut r3] {
                        draw_lifeline_row(r, g.v);
                    }
                    r1[cx] = g.lt;
                    for dx in 1..=5 {
                        r1[cx + dx] = line_ch;
                    }
                    r1[cx + 6] = g.tr;
                    r2[cx + 6] = g.v;
                    for (i, ch) in lbl.chars().enumerate() {
                        if cx + 8 + i < r2.len() {
                            r2[cx + 8 + i] = ch;
                        }
                    }
                    r3[cx + 1] = g.arrow_l_head;
                    for dx in 2..=5 {
                        r3[cx + dx] = line_ch;
                    }
                    r3[cx + 6] = g.br;
                    for r in [r1, r2, r3] {
                        rows.push(r.into_iter().collect::<String>().trim_end().to_string());
                    }
                } else {
                    let lo = centers[a.min(b)];
                    let hi = centers[a.max(b)];
                    let mut lbl_row = vec![' '; total_w];
                    draw_lifeline_row(&mut lbl_row, g.v);
                    let avail = hi.saturating_sub(lo + 2);
                    let centered = center_str(&truncate_chars(&lbl, avail), avail);
                    for (i, ch) in centered.chars().enumerate() {
                        if lo + 1 + i < lbl_row.len() && ch != ' ' {
                            lbl_row[lo + 1 + i] = ch;
                        }
                    }
                    if !lbl.trim().is_empty() {
                        rows.push(lbl_row.into_iter().collect::<String>().trim_end().to_string());
                    }

                    let mut arr_row = vec![' '; total_w];
                    draw_lifeline_row(&mut arr_row, g.v);
                    for x in (lo + 1)..hi {
                        arr_row[x] = line_ch;
                    }
                    if a < b {
                        arr_row[lo] = g.lt;
                        arr_row[hi - 1] = g.arrow_r_head;
                    } else {
                        arr_row[lo + 1] = g.arrow_l_head;
                        arr_row[hi] = g.rt;
                    }
                    if m.arrow_kind == Some(SequenceArrowKind::Destroy) && hi + 2 < arr_row.len() {
                        arr_row[hi + 1] = g.cross_x;
                    }
                    rows.push(arr_row.into_iter().collect::<String>().trim_end().to_string());
                }
            }
            SequenceEvent::Note(n) => {
                let target_x = n
                    .targets
                    .first()
                    .and_then(|t| col_idx.get(t.as_str()))
                    .map(|&i| centers[i])
                    .unwrap_or(centers[0]);
                let txt = clean_text(&n.text, ascii);
                let bw = (char_len(&txt) + 4).min(48);
                let x0 = match n.placement {
                    SequenceNotePlacement::Left => target_x.saturating_sub(bw + 1),
                    SequenceNotePlacement::Right => target_x + 2,
                    SequenceNotePlacement::Over => target_x.saturating_sub(bw / 2),
                };
                let mut r_top = vec![' '; total_w.max(x0 + bw + 2)];
                let mut r_mid = vec![' '; total_w.max(x0 + bw + 2)];
                let mut r_bot = vec![' '; total_w.max(x0 + bw + 2)];
                draw_lifeline_row(&mut r_top, g.v);
                draw_lifeline_row(&mut r_mid, g.v);
                draw_lifeline_row(&mut r_bot, g.v);
                r_top[x0] = g.tl;
                r_top[x0 + bw - 1] = g.tr;
                r_bot[x0] = g.bl;
                r_bot[x0 + bw - 1] = g.br;
                for dx in 1..(bw - 1) {
                    r_top[x0 + dx] = g.h;
                    r_bot[x0 + dx] = g.h;
                }
                r_mid[x0] = g.v;
                r_mid[x0 + bw - 1] = g.v;
                let inner = pad_right(&truncate_chars(&txt, bw - 4), bw - 4);
                for (dx, ch) in inner.chars().enumerate() {
                    r_mid[x0 + 2 + dx] = ch;
                }
                for r in [r_top, r_mid, r_bot] {
                    rows.push(r.into_iter().collect::<String>().trim_end().to_string());
                }
            }
            SequenceEvent::BlockStart(blk) => {
                let lbl = blk
                    .label
                    .as_deref()
                    .map(|s| format!(" {}", clean_text(s, ascii)))
                    .unwrap_or_default();
                let left = centers[0].saturating_sub(4);
                let right = centers.last().unwrap() + 4;
                let mut row = vec![' '; total_w];
                row[left] = g.tl;
                for x in (left + 1)..right {
                    row[x] = g.h;
                }
                row[right] = g.tr;
                let tag = format!("[{}{lbl}]", blk.block_kind.as_upper_str());
                for (i, ch) in tag.chars().enumerate() {
                    if left + 2 + i < right {
                        row[left + 2 + i] = ch;
                    }
                }
                rows.push(row.into_iter().collect::<String>().trim_end().to_string());
            }
            SequenceEvent::BlockElse { label } => {
                let lbl = label
                    .as_deref()
                    .map(|s| format!(" {}", clean_text(s, ascii)))
                    .unwrap_or_default();
                let left = centers[0].saturating_sub(4);
                let right = centers.last().unwrap() + 4;
                let mut row = vec![' '; total_w];
                row[left] = g.lt;
                for x in (left + 1)..right {
                    row[x] = g.dash_h;
                }
                row[right] = g.rt;
                let tag = format!("[ELSE{lbl}]");
                for (i, ch) in tag.chars().enumerate() {
                    if left + 2 + i < right {
                        row[left + 2 + i] = ch;
                    }
                }
                rows.push(row.into_iter().collect::<String>().trim_end().to_string());
            }
            SequenceEvent::BlockEnd => {
                let left = centers[0].saturating_sub(4);
                let right = centers.last().unwrap() + 4;
                let mut row = vec![' '; total_w];
                row[left] = g.bl;
                for x in (left + 1)..right {
                    row[x] = g.h;
                }
                row[right] = g.br;
                rows.push(row.into_iter().collect::<String>().trim_end().to_string());
            }
            SequenceEvent::Activate { .. } | SequenceEvent::Deactivate { .. } => {}
        }
    }

    let mut tail = vec![' '; total_w];
    draw_lifeline_row(&mut tail, g.v);
    rows.push(tail.into_iter().collect::<String>().trim_end().to_string());

    for r in rows {
        out.push_str(&r);
        out.push('\n');
    }
    out
}

fn render_er_text(diag: &ErDiagram, g: Glyphs, ascii: bool) -> String {
    let mut out = String::new();
    push_header(&mut out, diag.title.as_deref(), diag.subtitle.as_deref(), g, ascii);

    if diag.entities.is_empty() {
        out.push_str("(empty entity diagram)\n");
        return out;
    }

    let mut label_by_id: BTreeMap<&str, String> = BTreeMap::new();
    for ent in &diag.entities {
        let header = if ent.label.trim().is_empty() {
            clean_text(&ent.id, ascii)
        } else {
            clean_text(&ent.label, ascii)
        };
        label_by_id.insert(ent.id.as_str(), header.clone());

        let field_rows: Vec<String> = ent
            .fields
            .iter()
            .map(|f| {
                let vis = f
                    .visibility
                    .as_deref()
                    .map(|v| format!("{} ", clean_text(v, ascii)))
                    .unwrap_or_default();
                let keys = f
                    .keys
                    .as_ref()
                    .filter(|k| !k.is_empty())
                    .map(|k| format!("[{}] ", clean_text(&k.join(","), ascii)))
                    .unwrap_or_default();
                let ty = f
                    .field_type
                    .as_deref()
                    .filter(|t| !t.is_empty())
                    .map(|t| format!(": {}", clean_text(t, ascii)))
                    .unwrap_or_default();
                format!("{keys}{vis}{}{ty}", clean_text(&f.name, ascii))
            })
            .collect();

        let sub = ent
            .subtitle
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| clean_text(s, ascii));

        let inner_w = std::iter::once(char_len(&header))
            .chain(sub.iter().map(|s| char_len(s)))
            .chain(field_rows.iter().map(|r| char_len(r)))
            .max()
            .unwrap_or(12)
            .max(12);

        let _ = writeln!(out, "{}{}{}", g.tl, repeat_char(g.h, inner_w + 2), g.tr);
        let _ = writeln!(out, "{} {} {}", g.v, pad_right(&header, inner_w), g.v);
        if let Some(s) = sub {
            let _ = writeln!(out, "{} {} {}", g.v, pad_right(&s, inner_w), g.v);
        }
        if !field_rows.is_empty() {
            let _ = writeln!(out, "{}{}{}", g.lt, repeat_char(g.h, inner_w + 2), g.rt);
            for fr in field_rows {
                let _ = writeln!(out, "{} {} {}", g.v, pad_right(&fr, inner_w), g.v);
            }
        }
        let _ = writeln!(out, "{}{}{}\n", g.bl, repeat_char(g.h, inner_w + 2), g.br);
    }

    if !diag.relations.is_empty() {
        let _ = writeln!(out, "Relations:");
        for rel in &diag.relations {
            let from_lbl = label_by_id
                .get(rel.from.as_str())
                .cloned()
                .unwrap_or_else(|| clean_text(&rel.from, ascii));
            let to_lbl = label_by_id
                .get(rel.to.as_str())
                .cloned()
                .unwrap_or_else(|| clean_text(&rel.to, ascii));
            let fc = rel
                .from_card
                .as_ref()
                .map(|c| format!(" [{}]", clean_text(c.as_str(), ascii)))
                .unwrap_or_default();
            let tc = rel
                .to_card
                .as_ref()
                .map(|c| format!("[{}] ", clean_text(c.as_str(), ascii)))
                .unwrap_or_default();
            let line_ch = if rel.dashed == Some(true) { g.dash_h } else { g.h };
            let lbl = rel
                .label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| format!(" {} ", clean_text(s, ascii)))
                .unwrap_or_else(|| repeat_char(line_ch, 2));
            let op = match rel.kind.unwrap_or(ErRelationKind::Er) {
                ErRelationKind::Extends => format!("{}--|> ", g.h),
                ErRelationKind::Implements => format!("{}..|> ", g.dash_h),
                ErRelationKind::Composition => format!("*--{lbl}-- "),
                ErRelationKind::Aggregation => format!("o--{lbl}-- "),
                ErRelationKind::Er | ErRelationKind::Association => {
                    format!("{line_ch}{line_ch}{lbl}{line_ch}{}", g.arrow_r_head)
                }
            };
            let _ = writeln!(out, "  {from_lbl}{fc} {op} {tc}{to_lbl}");
        }
    }

    out
}

fn render_timeline_text(diag: &TimelineDiagram, g: Glyphs, ascii: bool) -> String {
    let mut out = String::new();
    push_header(&mut out, diag.title.as_deref(), diag.subtitle.as_deref(), g, ascii);

    if diag.sections.is_empty() {
        out.push_str("(empty timeline)\n");
        return out;
    }

    for sec in &diag.sections {
        if !sec.label.trim().is_empty() {
            let _ = writeln!(out, "[{}]", clean_text(&sec.label, ascii));
        }
        if sec.items.is_empty() {
            let _ = writeln!(out, "  (no periods)\n");
            continue;
        }
        let mut cols: Vec<(String, Vec<String>, usize)> = Vec::with_capacity(sec.items.len());
        for item in &sec.items {
            let p = clean_text(&item.period, ascii);
            let evs: Vec<String> = item
                .events
                .iter()
                .map(|e| {
                    let badge = e
                        .badge
                        .as_deref()
                        .filter(|b| !b.trim().is_empty())
                        .map(|b| format!("[{}] ", clean_text(b.trim(), ascii)))
                        .unwrap_or_default();
                    format!("{} {badge}{}", g.bullet, clean_text(&e.label, ascii))
                })
                .collect();
            let w = std::iter::once(char_len(&p))
                .chain(evs.iter().map(|s| char_len(s)))
                .max()
                .unwrap_or(8)
                .clamp(8, 28);
            cols.push((p, evs, w));
        }

        // Track line
        let mut period_line = String::from("  ");
        let mut rail_line = String::from("  ");
        let mut stem_line = String::from("  ");
        for (i, (p, _, w)) in cols.iter().enumerate() {
            if i > 0 {
                period_line.push_str("  ");
                rail_line.push_str(&repeat_char(g.rule, 2));
                stem_line.push_str("  ");
            }
            let p_trunc = truncate_chars(p, *w);
            period_line.push_str(&center_str(&p_trunc, *w));
            let mid = w / 2;
            rail_line.push_str(&repeat_char(g.rule, mid));
            rail_line.push(g.bullet);
            rail_line.push_str(&repeat_char(g.rule, w - mid - 1));
            stem_line.push_str(&" ".repeat(mid));
            stem_line.push(g.v);
            stem_line.push_str(&" ".repeat(w - mid - 1));
        }
        let _ = writeln!(out, "{}", period_line.trim_end());
        let _ = writeln!(out, "{}", rail_line.trim_end());
        let _ = writeln!(out, "{}", stem_line.trim_end());

        let max_evs = cols.iter().map(|c| c.1.len()).max().unwrap_or(0);
        for row in 0..max_evs {
            let mut line = String::from("  ");
            for (i, (_, evs, w)) in cols.iter().enumerate() {
                if i > 0 {
                    line.push_str("  ");
                }
                let cell = evs
                    .get(row)
                    .map(|s| truncate_chars(s, *w))
                    .unwrap_or_default();
                line.push_str(&pad_right(&cell, *w));
            }
            let _ = writeln!(out, "{}", line.trim_end());
        }
        out.push('\n');
    }

    out
}

fn render_layers_text(diag: &LayerStackDiagram, g: Glyphs, ascii: bool) -> String {
    let mut out = String::new();
    push_header(&mut out, diag.title.as_deref(), diag.subtitle.as_deref(), g, ascii);

    if diag.layers.is_empty() {
        out.push_str("(empty layer stack)\n");
        return out;
    }

    let mut band_rows: Vec<(String, Vec<Vec<String>>)> = Vec::with_capacity(diag.layers.len());
    let mut max_inner_w = 24usize;

    for layer in &diag.layers {
        let title = match layer.subtitle.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(sub) => format!(
                "{} — {}",
                clean_text(&layer.label, ascii),
                clean_text(sub.trim(), ascii)
            ),
            None => clean_text(&layer.label, ascii),
        };
        max_inner_w = max_inner_w.max(char_len(&title));

        let item_boxes: Vec<Vec<String>> = layer
            .items
            .iter()
            .map(|item| {
                let mut lines = Vec::new();
                let badge = item
                    .badge
                    .as_deref()
                    .filter(|b| !b.trim().is_empty())
                    .map(|b| format!(" [{}]", clean_text(b.trim(), ascii)))
                    .unwrap_or_default();
                lines.push(format!("{}{badge}", clean_text(&item.label, ascii)));
                if let Some(ref d) = item.detail {
                    if !d.trim().is_empty() {
                        lines.push(clean_text(d.trim(), ascii));
                    }
                }
                draw_text_box(&lines, g)
            })
            .collect();

        let row_w: usize = item_boxes
            .iter()
            .map(|b| b.first().map_or(0, |l| char_len(l)))
            .sum::<usize>()
            + item_boxes.len().saturating_sub(1) * 2;
        max_inner_w = max_inner_w.max(row_w);
        band_rows.push((title, item_boxes));
    }

    for (title, item_boxes) in band_rows {
        let _ = writeln!(out, "{}{}{}", g.tl, repeat_char(g.h, max_inner_w + 2), g.tr);
        let _ = writeln!(out, "{} {} {}", g.v, pad_right(&title, max_inner_w), g.v);
        if !item_boxes.is_empty() {
            let max_h = item_boxes.iter().map(|b| b.len()).max().unwrap_or(0);
            for r in 0..max_h {
                let mut joined = String::new();
                for (i, bx) in item_boxes.iter().enumerate() {
                    if i > 0 {
                        joined.push_str("  ");
                    }
                    let bw = bx.first().map_or(0, |l| char_len(l));
                    if let Some(part) = bx.get(r) {
                        joined.push_str(&pad_right(part, bw));
                    } else {
                        joined.push_str(&" ".repeat(bw));
                    }
                }
                let _ = writeln!(out, "{} {} {}", g.v, pad_right(&joined, max_inner_w), g.v);
            }
        }
        let _ = writeln!(out, "{}{}{}", g.bl, repeat_char(g.h, max_inner_w + 2), g.br);
    }

    out
}

fn render_gantt_text(diag: &GanttDiagram, g: Glyphs, ascii: bool) -> String {
    let mut out = String::new();
    push_header(&mut out, diag.title.as_deref(), diag.subtitle.as_deref(), g, ascii);

    if diag.tasks.is_empty() {
        out.push_str("(empty gantt schedule)\n");
        return out;
    }

    let min_day = diag
        .tasks
        .iter()
        .map(|t| t.start_day)
        .fold(f64::INFINITY, f64::min)
        .min(0.0);
    let max_day = diag
        .tasks
        .iter()
        .map(|t| t.start_day + t.duration_days.max(0.0))
        .fold(1.0_f64, f64::max)
        .max(min_day + 1.0);
    let span = (max_day - min_day).max(1.0);

    let label_w = diag
        .tasks
        .iter()
        .map(|t| char_len(&clean_text(&t.label, ascii)))
        .max()
        .unwrap_or(12)
        .clamp(12, 30);
    let bar_w = 40usize;

    // Header ruler
    let start_lbl = format!("{:.0}", min_day);
    let mid_lbl = format!("{:.0}", min_day + span * 0.5);
    let end_lbl = format!("{:.0}d", max_day);
    let mut ruler = vec![' '; bar_w];
    for (i, ch) in start_lbl.chars().enumerate() {
        if i < bar_w {
            ruler[i] = ch;
        }
    }
    let mid_pos = bar_w / 2;
    for (i, ch) in mid_lbl.chars().enumerate() {
        if mid_pos + i < bar_w {
            ruler[mid_pos + i] = ch;
        }
    }
    let end_pos = bar_w.saturating_sub(char_len(&end_lbl));
    for (i, ch) in end_lbl.chars().enumerate() {
        if end_pos + i < bar_w {
            ruler[end_pos + i] = ch;
        }
    }
    let _ = writeln!(
        out,
        "{} {} {}",
        pad_right("Task", label_w),
        g.v,
        ruler.into_iter().collect::<String>().trim_end()
    );
    let _ = writeln!(
        out,
        "{}{}{}",
        repeat_char(g.h, label_w + 1),
        g.cross,
        repeat_char(g.h, bar_w + 2)
    );

    let mut last_section: Option<String> = None;
    for task in &diag.tasks {
        if task.section != last_section {
            last_section = task.section.clone();
            if let Some(ref sec) = last_section {
                if !sec.trim().is_empty() {
                    let _ = writeln!(out, "[{}]", clean_text(sec.trim(), ascii));
                }
            }
        }
        let lbl = pad_right(&truncate_chars(&clean_text(&task.label, ascii), label_w), label_w);
        let mut bar = vec![' '; bar_w];
        let s_col = (((task.start_day - min_day) / span) * (bar_w as f64)).floor() as usize;
        let s_col = s_col.min(bar_w - 1);
        if task.status == GanttStatus::Milestone {
            bar[s_col] = g.diamond;
        } else {
            let len_cols = ((task.duration_days.max(0.1) / span) * (bar_w as f64))
                .ceil()
                .max(1.0) as usize;
            let fill = match task.status {
                GanttStatus::Done => g.bar_done,
                GanttStatus::Active => g.bar_active,
                GanttStatus::Crit => g.bar_crit,
                GanttStatus::Normal | GanttStatus::Milestone => g.bar_norm,
            };
            for c in s_col..(s_col + len_cols).min(bar_w) {
                bar[c] = fill;
            }
        }
        let bar_str: String = bar.into_iter().collect();
        let _ = writeln!(
            out,
            "{lbl} {} {bar_str} ({})",
            g.v,
            task.status.label()
        );
    }

    out
}

fn render_sankey_text(diag: &SankeyDiagram, g: Glyphs, ascii: bool) -> String {
    let mut out = String::new();
    push_header(&mut out, diag.title.as_deref(), diag.subtitle.as_deref(), g, ascii);

    if diag.links.is_empty() && diag.nodes.is_empty() {
        out.push_str("(empty sankey diagram)\n");
        return out;
    }

    let unit = diag
        .unit
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!(" {}", clean_text(s, ascii)))
        .unwrap_or_default();

    let mut label_by_id: BTreeMap<&str, String> = BTreeMap::new();
    for node in &diag.nodes {
        let lbl = if node.label.trim().is_empty() {
            clean_text(&node.id, ascii)
        } else {
            clean_text(&node.label, ascii)
        };
        label_by_id.insert(node.id.as_str(), lbl);
    }

    let max_val = diag
        .links
        .iter()
        .map(|l| l.value.max(0.0))
        .fold(1.0_f64, f64::max);
    let src_w = diag
        .links
        .iter()
        .map(|l| {
            char_len(
                label_by_id
                    .get(l.source.as_str())
                    .map(String::as_str)
                    .unwrap_or(&l.source),
            )
        })
        .max()
        .unwrap_or(10)
        .clamp(8, 24);

    for link in &diag.links {
        let src = label_by_id
            .get(link.source.as_str())
            .cloned()
            .unwrap_or_else(|| clean_text(&link.source, ascii));
        let dst = label_by_id
            .get(link.target.as_str())
            .cloned()
            .unwrap_or_else(|| clean_text(&link.target, ascii));
        let bar_len = ((link.value.max(0.0) / max_val) * 18.0).round().max(2.0) as usize;
        let flow = repeat_char(g.rule, bar_len);
        let val_s = if (link.value - link.value.round()).abs() < 1e-6 {
            format!("{:.0}{unit}", link.value)
        } else {
            format!("{:.2}{unit}", link.value)
        };
        let extra = link
            .label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!(" ({})", clean_text(s, ascii)))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "  {} {flow}{} [{val_s}] {dst}{extra}",
            pad_right(&truncate_chars(&src, src_w), src_w),
            g.arrow_r_head
        );
    }

    out
}

fn render_quadrant_text(diag: &QuadrantDiagram, g: Glyphs, ascii: bool) -> String {
    let mut out = String::new();
    push_header(&mut out, diag.title.as_deref(), diag.subtitle.as_deref(), g, ascii);

    let plot_w = 52usize;
    let plot_h = 16usize;
    let mid_x = plot_w / 2;
    let mid_y = plot_h / 2;

    let y_hi = clean_text(&diag.y_axis_high, ascii);
    let y_lo = clean_text(&diag.y_axis_low, ascii);
    let x_lo = clean_text(&diag.x_axis_low, ascii);
    let x_hi = clean_text(&diag.x_axis_high, ascii);

    let mut canvas = CharCanvas::new(plot_w + 4, plot_h + 4);
    let x0 = 2usize;
    let y0 = 1usize;
    canvas.draw_box(x0, y0, plot_w, plot_h, g);

    // Quadrant crosshairs
    for dx in 1..(plot_w - 1) {
        canvas.set(x0 + dx, y0 + mid_y, g.dash_h);
    }
    for dy in 1..(plot_h - 1) {
        canvas.set(x0 + mid_x, y0 + dy, g.v);
    }
    canvas.set(x0 + mid_x, y0 + mid_y, g.cross);

    // Quadrant headers (q2 top-left, q1 top-right, q3 bottom-left, q4 bottom-right)
    let half_w = mid_x.saturating_sub(3);
    if !diag.quadrants.q2.is_empty() {
        canvas.write_str(
            x0 + 2,
            y0 + 1,
            &truncate_chars(&clean_text(&diag.quadrants.q2, ascii), half_w),
        );
    }
    if !diag.quadrants.q1.is_empty() {
        canvas.write_str(
            x0 + mid_x + 2,
            y0 + 1,
            &truncate_chars(&clean_text(&diag.quadrants.q1, ascii), half_w),
        );
    }
    if !diag.quadrants.q3.is_empty() {
        canvas.write_str(
            x0 + 2,
            y0 + plot_h - 2,
            &truncate_chars(&clean_text(&diag.quadrants.q3, ascii), half_w),
        );
    }
    if !diag.quadrants.q4.is_empty() {
        canvas.write_str(
            x0 + mid_x + 2,
            y0 + plot_h - 2,
            &truncate_chars(&clean_text(&diag.quadrants.q4, ascii), half_w),
        );
    }

    // Plot points
    for pt in &diag.points {
        let nx = pt.x.clamp(0.0, 1.0);
        let ny = pt.y.clamp(0.0, 1.0);
        let px = x0 + 2 + (nx * ((plot_w - 5) as f64)).round() as usize;
        let py = y0 + plot_h - 2 - (ny * ((plot_h - 4) as f64)).round() as usize;
        canvas.set(px, py, g.bullet);
        let tag = truncate_chars(&clean_text(&pt.label, ascii), 14);
        if px + 2 + char_len(&tag) < x0 + plot_w - 1 {
            canvas.write_str(px + 2, py, &tag);
        }
    }

    if !y_hi.is_empty() {
        let _ = writeln!(out, "{}", center_str(&y_hi, plot_w + 4));
    }
    out.push_str(&canvas.render());
    out.push('\n');
    if !x_lo.is_empty() || !x_hi.is_empty() {
        let gap = plot_w.saturating_sub(char_len(&x_lo) + char_len(&x_hi));
        let _ = writeln!(out, "  {x_lo}{}{x_hi}", " ".repeat(gap));
    }
    if !y_lo.is_empty() {
        let _ = writeln!(out, "{}", center_str(&y_lo, plot_w + 4));
    }

    if !diag.points.is_empty() {
        out.push('\n');
        for pt in &diag.points {
            let _ = writeln!(
                out,
                "  {} {} ({:.2}, {:.2})",
                g.bullet,
                clean_text(&pt.label, ascii),
                pt.x,
                pt.y
            );
        }
    }

    out
}

fn render_gitgraph_text(diag: &GitGraphDiagram, g: Glyphs, ascii: bool) -> String {
    let mut out = String::new();
    push_header(&mut out, diag.title.as_deref(), diag.subtitle.as_deref(), g, ascii);

    if diag.commits.is_empty() {
        out.push_str("(empty git graph)\n");
        return out;
    }

    let mut branch_lane: BTreeMap<String, usize> = BTreeMap::new();
    for b in &diag.branches {
        branch_lane.insert(b.name.clone(), b.lane);
    }
    for c in &diag.commits {
        if !branch_lane.contains_key(&c.branch) {
            let next_lane = branch_lane.len();
            branch_lane.insert(c.branch.clone(), next_lane);
        }
    }
    let num_lanes = branch_lane.values().copied().max().unwrap_or(0) + 1;

    let mut active_lanes: BTreeSet<usize> = BTreeSet::new();
    for c in &diag.commits {
        let lane = *branch_lane.get(&c.branch).unwrap_or(&0);
        active_lanes.insert(lane);

        let mut rail = String::with_capacity(num_lanes * 2);
        for l in 0..num_lanes {
            if l == lane {
                let marker = match c.commit_type {
                    GitCommitType::Normal => g.bullet,
                    GitCommitType::Highlight => g.circle_open,
                    GitCommitType::Reverse => g.cross_x,
                };
                rail.push(marker);
            } else if active_lanes.contains(&l) {
                rail.push(g.v);
            } else {
                rail.push(' ');
            }
            rail.push(' ');
        }

        let tag_str = c
            .tag
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .map(|t| format!(" (tag: {})", clean_text(t.trim(), ascii)))
            .unwrap_or_default();
        let merge_str = if c.parents.len() > 1 {
            format!(" <- merge [{}]", clean_text(&c.parents.join(", "), ascii))
        } else {
            String::new()
        };
        let cp_str = c
            .cherry_picked_from
            .as_deref()
            .map(|p| format!(" (cherry-pick {})", clean_text(p, ascii)))
            .unwrap_or_default();

        let _ = writeln!(
            out,
            "  {rail} {} [{}]{tag_str}{merge_str}{cp_str}",
            clean_text(&c.id, ascii),
            clean_text(&c.branch, ascii)
        );
    }

    out
}

fn render_delta_text(d: &DeltaDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let summary = format!(
        "Diff: +{} added, -{} removed, ~{} changed",
        d.added.len(),
        d.removed.len(),
        d.changed.len()
    );
    let mut sec = d.section.clone();
    if sec.subtitle.is_none() {
        sec.subtitle = Some(summary);
    }
    out.push_str(&render_section_text(&sec, g, ascii_only));
    out
}

fn render_swimlane_text(d: &SwimlaneDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Swimlane Flow");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    let mut labels: BTreeMap<&str, String> = BTreeMap::new();
    for lane in &d.lanes {
        let mut nodes_str = Vec::new();
        for n in &lane.nodes {
            let lbl = clean_text(&n.label, ascii_only);
            labels.insert(n.id.as_str(), lbl.clone());
            let item = match n.shape {
                SwimlaneNodeShape::Diamond => format!("<{lbl}>"),
                SwimlaneNodeShape::Circle => format!("({lbl})"),
                SwimlaneNodeShape::Box => format!("[{lbl}]"),
            };
            nodes_str.push(item);
        }
        let body = if nodes_str.is_empty() {
            "(empty)".to_string()
        } else {
            nodes_str.join(&format!(" {}{} ", g.h, g.arrow_r_head))
        };
        let _ = writeln!(
            out,
            "{} {:<16} {} {}",
            g.v,
            truncate_chars(&clean_text(&lane.label, ascii_only), 16),
            g.v,
            body
        );
    }
    if !d.edges.is_empty() {
        let _ = writeln!(out);
        for e in &d.edges {
            let src = labels.get(e.from.as_str()).map(String::as_str).unwrap_or(&e.from);
            let dst = labels.get(e.to.as_str()).map(String::as_str).unwrap_or(&e.to);
            let arrow = if e.dashed {
                format!("{}{}{}", g.dash_h, g.dash_h, g.arrow_r_head)
            } else {
                format!("{}{}{}", g.h, g.h, g.arrow_r_head)
            };
            if let Some(ref lbl) = e.label {
                let _ = writeln!(out, "  {src} {arrow} [{lbl}] {arrow} {dst}", lbl = clean_text(lbl, ascii_only));
            } else {
                let _ = writeln!(out, "  {src} {arrow} {dst}");
            }
        }
    }
    out
}

fn render_packet_text(d: &PacketDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Packet Bit-Field");
    let width = d.bit_width.max(8);
    let _ = writeln!(out, "{} ({width}-bit)", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(24)));
    let total_cols: usize = 64;
    let max_bit = d.fields.iter().map(|f| f.end_bit).max().unwrap_or(width - 1);
    let rows = (max_bit / width) + 1;
    let _ = writeln!(out, "0{:>w$}", width - 1, w = total_cols.saturating_sub(1));
    for r in 0..rows {
        let r_start = r * width;
        let r_end = r_start + width - 1;
        let _ = writeln!(out, "bits {r_start}..{r_end}:");
        for f in &d.fields {
            let s = f.start_bit.max(r_start);
            let e = f.end_bit.min(r_end);
            if s <= e {
                let span = e - s + 1;
                let w = ((span as usize * total_cols) / width as usize).max(6);
                let lbl = clean_text(&f.label, ascii_only);
                let _ = writeln!(
                    out,
                    "  {} {:>2}..{:<2} {} {} {}",
                    g.v,
                    s,
                    e,
                    g.v,
                    pad_right(&truncate_chars(&lbl, w), w),
                    g.v
                );
            }
        }
    }
    out
}

fn render_xychart_text(d: &XyChartDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("XY Chart");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    let max_v = d
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(1.0_f64, f64::max);
    for s in &d.series {
        let kind_tag = match s.kind {
            XySeriesKind::Bar => "bar",
            XySeriesKind::Line => "line",
        };
        let _ = writeln!(out, "[{kind_tag}] {}", clean_text(&s.label, ascii_only));
        for (idx, val) in s.values.iter().enumerate() {
            let cat = d
                .x_categories
                .get(idx)
                .map(|c| clean_text(c, ascii_only))
                .unwrap_or_else(|| format!("#{}", idx + 1));
            let n_blocks = ((*val / max_v).clamp(0.0, 1.0) * 28.0).round() as usize;
            let bar_ch = match s.kind {
                XySeriesKind::Bar => g.bar_done,
                XySeriesKind::Line => g.dash_h,
            };
            let _ = writeln!(
                out,
                "  {:<12} {} {val:.1}",
                truncate_chars(&cat, 12),
                repeat_char(bar_ch, n_blocks.max(1))
            );
        }
    }
    out
}

fn render_pie_text(d: &PieChartDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Pie Chart");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    let total: f64 = d.slices.iter().map(|s| s.value.max(0.0)).sum::<f64>().max(1e-9);
    for s in &d.slices {
        let pct = (s.value.max(0.0) / total) * 100.0;
        let blocks = ((pct / 100.0) * 30.0).round() as usize;
        let _ = writeln!(
            out,
            "  {:<18} {} {:5.1}% ({:.1})",
            truncate_chars(&clean_text(&s.label, ascii_only), 18),
            repeat_char(g.bar_done, blocks.max(1)),
            pct,
            s.value
        );
    }
    out
}

fn render_wardley_text(d: &WardleyDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Wardley Map");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    for stage in [WardleyStage::Genesis, WardleyStage::CustomBuilt, WardleyStage::Product, WardleyStage::Commodity] {
        let items: Vec<String> = d
            .nodes
            .iter()
            .filter(|n| WardleyStage::from_evolution(n.evolution.unwrap_or(0.5)) == stage)
            .map(|n| format!("{} (vis {:.2}, evo {:.2})", clean_text(&n.label, ascii_only), n.visibility, n.evolution.unwrap_or(0.5)))
            .collect();
        if !items.is_empty() {
            let _ = writeln!(out, "  {:<12}: {}", stage.short_label(), items.join(" | "));
        }
    }
    for e in &d.edges {
        let _ = writeln!(out, "  {} {} {}", clean_text(&e.from, ascii_only), g.arrow_r_head, clean_text(&e.to, ascii_only));
    }
    out
}

fn render_event_model_text(d: &EventModelDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Event Model");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    for lane in crate::systems::EventModelLaneKind::all() {
        let items: Vec<String> = d
            .nodes
            .iter()
            .filter(|n| n.lane == lane)
            .map(|n| clean_text(&n.label, ascii_only))
            .collect();
        if !items.is_empty() {
            let _ = writeln!(out, "  {:<13}: {}", lane.label(), items.join(" | "));
        }
    }
    out
}

fn render_service_blueprint_text(d: &ServiceBlueprintDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Service Blueprint");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    for layer in crate::systems::BlueprintLayer::all() {
        let items: Vec<String> = d
            .nodes
            .iter()
            .filter(|n| n.layer == layer)
            .map(|n| {
                let lbl = clean_text(&n.label, ascii_only);
                if n.fail { format!("{lbl} [FAIL]") } else { lbl }
            })
            .collect();
        if !items.is_empty() {
            let _ = writeln!(out, "  {:<14}: {}", layer.label(), items.join(" | "));
        }
    }
    out
}

fn render_fishbone_text(d: &FishboneDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Fishbone Diagram");
    let _ = writeln!(out, "{} -> {}", clean_text(title, ascii_only), clean_text(&d.effect, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(&d.effect).max(20)));
    for cat in &d.categories {
        let _ = writeln!(out, "  [{}]", clean_text(&cat.label, ascii_only));
        for c in &cat.causes {
            let _ = writeln!(out, "    - {}", clean_text(&c.label, ascii_only));
        }
    }
    out
}

fn render_traceability_text(d: &TraceabilityDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Traceability Matrix");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    for col in &d.columns {
        let items: Vec<String> = col
            .items
            .iter()
            .map(|it| {
                let tag = if it.gap { " [GAP]" } else { "" };
                format!("{}: {}{}", clean_text(&it.id, ascii_only), clean_text(&it.label, ascii_only), tag)
            })
            .collect();
        let _ = writeln!(out, "  {}: {}", clean_text(&col.label, ascii_only), items.join(" | "));
    }
    out
}

fn render_security_matrix_text(d: &SecurityMatrixDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Security Matrix");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    let roles: Vec<String> = d.roles.iter().map(|r| clean_text(r, ascii_only)).collect();
    let _ = writeln!(out, "  {:<22} | {}", "Component", roles.join(" | "));
    for r in &d.rows {
        let perms: Vec<String> = r.cells.iter().map(|c| c.display_label().to_string()).collect();
        let _ = writeln!(out, "  {:<22} | {}", truncate_chars(&clean_text(&r.label, ascii_only), 22), perms.join(" | "));
    }
    out
}

fn render_kanban_text(d: &KanbanDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Kanban Board");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    for col in &d.columns {
        let wip = col.wip_limit.map(|w| format!(" (WIP {}/{w})", col.cards.len())).unwrap_or_default();
        let cards: Vec<String> = col.cards.iter().map(|c| clean_text(&c.title, ascii_only)).collect();
        let _ = writeln!(out, "  {}{}: {}", clean_text(&col.title, ascii_only), wip, cards.join(", "));
    }
    out
}

fn render_loop_text(d: &LoopDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Loop / Flywheel");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    if let Some(hub) = &d.hub {
        let _ = writeln!(out, "  Hub: {}", clean_text(&hub.title, ascii_only));
    }
    for s in &d.steps {
        let _ = writeln!(out, "  * {}", clean_text(&s.label, ascii_only));
    }
    out
}

fn render_waterfall_text(d: &WaterfallDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Waterfall Chart");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    let mut running = 0.0_f64;
    for s in &d.steps {
        let v = s.value.unwrap_or(running);
        let tag = match s.kind {
            WaterfallStepKind::Start => { running = v; format!("{v:.1}") }
            WaterfallStepKind::Add => { running += v; format!("+{v:.1}") }
            WaterfallStepKind::Sub => { running -= v; format!("-{v:.1}") }
            WaterfallStepKind::Total => { let tot = s.value.unwrap_or(running); running = tot; format!("={tot:.1}") }
        };
        let _ = writeln!(out, "  {:<18} {:>8} (running {running:.1})", truncate_chars(&clean_text(&s.label, ascii_only), 18), tag);
    }
    out
}

fn render_radar_text(d: &RadarDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Radar Chart");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    for s in &d.series {
        let pairs: Vec<String> = d.axes.iter().zip(&s.values).map(|(a, v)| format!("{}: {v:.1}", clean_text(a, ascii_only))).collect();
        let _ = writeln!(out, "  {}: {}", clean_text(&s.label, ascii_only), pairs.join(", "));
    }
    out
}

fn render_heatmap_text(d: &HeatmapDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Heatmap");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    match d.mode {
        HeatmapMode::UnitGrid => {
            let total: f64 = d.total.unwrap_or_else(|| d.items.iter().map(|i| i.value).sum::<f64>()).max(1e-9);
            for it in &d.items {
                let pct = (it.value / total) * 100.0;
                let _ = writeln!(out, "  {:<18} {:.1}% ({:.1})", truncate_chars(&clean_text(&it.label, ascii_only), 18), pct, it.value);
            }
        }
        HeatmapMode::Matrix => {
            for r in &d.rows {
                let vals: Vec<String> = r.values.iter().map(|v| format!("{v:.1}")).collect();
                let _ = writeln!(out, "  {:<14} | {}", truncate_chars(&clean_text(&r.label, ascii_only), 14), vals.join(" | "));
            }
        }
    }
    out
}

fn render_treemap_funnel_text(d: &TreemapFunnelDiagram, g: Glyphs, ascii_only: bool) -> String {
    let mut out = String::new();
    let title = d.title.as_deref().unwrap_or("Treemap / Funnel");
    let _ = writeln!(out, "{}", clean_text(title, ascii_only));
    let _ = writeln!(out, "{}", repeat_char(g.rule, char_len(title).max(20)));
    for it in &d.items {
        let _ = writeln!(out, "  {:<22} {:.1}", truncate_chars(&clean_text(&it.label, ascii_only), 22), it.value);
    }
    out
}

/// Render any `DiagramDocument` to readable Unicode box-drawing or strict 7-bit ASCII text.
pub fn render_document_text(doc: &DiagramDocument, ascii_only: bool) -> String {
    let g = glyphs(ascii_only);
    match doc {
        DiagramDocument::Section(s) => render_section_text(s, g, ascii_only),
        DiagramDocument::Page(p) => render_page_text(p, g, ascii_only),
        DiagramDocument::Sequence(d) => render_sequence_text(d, g, ascii_only),
        DiagramDocument::Er(d) => render_er_text(d, g, ascii_only),
        DiagramDocument::Timeline(d) => render_timeline_text(d, g, ascii_only),
        DiagramDocument::Layers(d) => render_layers_text(d, g, ascii_only),
        DiagramDocument::Gantt(d) => render_gantt_text(d, g, ascii_only),
        DiagramDocument::Sankey(d) => render_sankey_text(d, g, ascii_only),
        DiagramDocument::Quadrant(d) => render_quadrant_text(d, g, ascii_only),
        DiagramDocument::GitGraph(d) => render_gitgraph_text(d, g, ascii_only),
        DiagramDocument::Delta(d) => render_delta_text(d, g, ascii_only),
        DiagramDocument::Swimlane(d) => render_swimlane_text(d, g, ascii_only),
        DiagramDocument::Packet(d) => render_packet_text(d, g, ascii_only),
        DiagramDocument::XyChart(d) => render_xychart_text(d, g, ascii_only),
        DiagramDocument::Pie(d) => render_pie_text(d, g, ascii_only),
        DiagramDocument::Wardley(d) => render_wardley_text(d, g, ascii_only),
        DiagramDocument::EventModel(d) => render_event_model_text(d, g, ascii_only),
        DiagramDocument::Deployment(d) => render_section_text(&d.to_section(), g, ascii_only),
        DiagramDocument::Pert(d) => render_section_text(&d.to_section(), g, ascii_only),
        DiagramDocument::ServiceBlueprint(d) => render_service_blueprint_text(d, g, ascii_only),
        DiagramDocument::Fishbone(d) => render_fishbone_text(d, g, ascii_only),
        DiagramDocument::Traceability(d) => render_traceability_text(d, g, ascii_only),
        DiagramDocument::SecurityMatrix(d) => render_security_matrix_text(d, g, ascii_only),
        DiagramDocument::Kanban(d) => render_kanban_text(d, g, ascii_only),
        DiagramDocument::Loop(d) => render_loop_text(d, g, ascii_only),
        DiagramDocument::Waterfall(d) => render_waterfall_text(d, g, ascii_only),
        DiagramDocument::Radar(d) => render_radar_text(d, g, ascii_only),
        DiagramDocument::Heatmap(d) => render_heatmap_text(d, g, ascii_only),
        DiagramDocument::TreemapFunnel(d) => render_treemap_funnel_text(d, g, ascii_only),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editorial::types::{
        EditorialEdge, EditorialMetric, EditorialNode, EditorialSection,
    };
    use crate::er::{ErCardinality, ErEntity, ErField, ErRelation};
    use crate::gantt::{GanttSection, GanttTask};
    use crate::gitgraph::{GitBranch, GitCommit};
    use crate::quadrant::{QuadrantLabels, QuadrantPoint};
    use crate::sankey::{SankeyLink, SankeyNode};
    use crate::sequence::{SequenceBlock, SequenceBlockKind, SequenceMessage, SequenceParticipant};
    use crate::timeline::{LayerBand, LayerItem, TimelineEvent, TimelinePeriod, TimelineSection};
    use crate::EditorialPhaseColor;

    fn sample_section() -> EditorialSection {
        EditorialSection {
            id: "sec1".into(),
            title: Some("Auth — Pipeline → v1".into()),
            subtitle: Some("Gateway flow".into()),
            direction: Direction::LR,
            diagram_kind: None,
            nodes: vec![
                EditorialNode {
                    id: "a".into(),
                    label: "Client".into(),
                    start: Some(true),
                    ..Default::default()
                },
                EditorialNode {
                    id: "b".into(),
                    label: "Router".into(),
                    shape: Some(EditorialNodeShape::Diamond),
                    ..Default::default()
                },
                EditorialNode {
                    id: "c".into(),
                    label: "Service".into(),
                    end: Some(true),
                    ..Default::default()
                },
            ],
            edges: vec![
                EditorialEdge {
                    from: "a".into(),
                    to: "b".into(),
                    label: Some("HTTPS".into()),
                    ..Default::default()
                },
                EditorialEdge {
                    from: "b".into(),
                    to: "c".into(),
                    label: Some("gRPC".into()),
                    ..Default::default()
                },
            ],
            legend: Vec::new(),
        }
    }

    #[test]
    fn renders_all_ten_families_in_unicode_and_strict_ascii() {
        let sec = sample_section();
        let docs: Vec<DiagramDocument> = vec![
            DiagramDocument::Section(sec.clone()),
            DiagramDocument::Page(EditorialPage {
                title: "System".into(),
                eyebrow: "ARCH".into(),
                subtitle: "Overview".into(),
                metrics: vec![EditorialMetric {
                    label: "Nodes".into(),
                    value: "3".into(),
                    note: None,
                    focal: None,
                }],
                sections: vec![sec],
                cards_heading: None,
                cards_meta: None,
                cards: None,
                ledger_heading: None,
                ledger_meta: None,
                ledger: None,
                notes_heading: None,
                notes: None,
                transitions_heading: None,
                footer_left: String::new(),
                footer_right: String::new(),
            }),
            DiagramDocument::Sequence(SequenceDiagram {
                kind: "sequence".into(),
                id: None,
                title: Some("Handshake".into()),
                subtitle: None,
                autonumber: true,
                participants: vec![
                    SequenceParticipant {
                        id: "c".into(),
                        label: "Client".into(),
                        kind: None,
                        phase_color: None,
                        tone: None,
                        sublabel: None,
                    },
                    SequenceParticipant {
                        id: "s".into(),
                        label: "Server".into(),
                        kind: None,
                        phase_color: None,
                        tone: None,
                        sublabel: None,
                    },
                ],
                events: vec![
                    SequenceEvent::BlockStart(SequenceBlock {
                        block_kind: SequenceBlockKind::Alt,
                        label: Some("TLS".into()),
                    }),
                    SequenceEvent::Message(SequenceMessage {
                        from: "c".into(),
                        to: "s".into(),
                        label: "SYN".into(),
                        arrow_kind: None,
                        dashed: None,
                        thick: None,
                        tone: None,
                        activate_target: None,
                        deactivate_source: None,
                    }),
                    SequenceEvent::BlockEnd,
                ],
            }),
            DiagramDocument::Er(ErDiagram {
                title: Some("Schema".into()),
                entities: vec![
                    ErEntity {
                        id: "User".into(),
                        label: "User".into(),
                        fields: vec![ErField {
                            name: "id".into(),
                            field_type: Some("uuid".into()),
                            keys: Some(vec!["PK".into()]),
                            visibility: None,
                        }],
                        ..Default::default()
                    },
                    ErEntity {
                        id: "Order".into(),
                        label: "Order".into(),
                        fields: vec![],
                        ..Default::default()
                    },
                ],
                relations: vec![ErRelation {
                    from: "User".into(),
                    to: "Order".into(),
                    label: Some("places".into()),
                    from_card: Some(ErCardinality::One),
                    to_card: Some(ErCardinality::ZeroOrMore),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            DiagramDocument::Timeline(TimelineDiagram {
                kind: "timeline".into(),
                id: None,
                title: Some("Roadmap".into()),
                subtitle: None,
                sections: vec![TimelineSection {
                    label: "2026".into(),
                    phase_color: None,
                    items: vec![
                        TimelinePeriod {
                            period: "Q1".into(),
                            events: vec![TimelineEvent::new("Alpha")],
                        },
                        TimelinePeriod {
                            period: "Q2".into(),
                            events: vec![TimelineEvent::new("Beta")],
                        },
                    ],
                }],
            }),
            DiagramDocument::Layers(LayerStackDiagram {
                kind: "layers".into(),
                id: None,
                title: Some("Platform".into()),
                subtitle: None,
                layers: vec![LayerBand {
                    id: "edge".into(),
                    label: "Edge".into(),
                    subtitle: None,
                    phase_color: None,
                    tone: None,
                    items: vec![LayerItem {
                        label: "CDN".into(),
                        detail: Some("Global".into()),
                        badge: None,
                    }],
                }],
            }),
            DiagramDocument::Gantt(GanttDiagram {
                kind: "gantt".into(),
                id: "g".into(),
                title: Some("Plan".into()),
                subtitle: None,
                date_format: None,
                sections: vec![GanttSection {
                    name: "Build".into(),
                    phase_color: None,
                }],
                tasks: vec![
                    GanttTask {
                        id: "t1".into(),
                        label: "Core".into(),
                        section: Some("Build".into()),
                        status: GanttStatus::Done,
                        start_day: 0.0,
                        duration_days: 5.0,
                        after: vec![],
                        raw_start: None,
                        tone: None,
                        phase_color: None,
                    },
                    GanttTask {
                        id: "t2".into(),
                        label: "Launch".into(),
                        section: Some("Build".into()),
                        status: GanttStatus::Milestone,
                        start_day: 5.0,
                        duration_days: 0.0,
                        after: vec!["t1".into()],
                        raw_start: None,
                        tone: None,
                        phase_color: None,
                    },
                ],
            }),
            DiagramDocument::Sankey(SankeyDiagram {
                kind: "sankey".into(),
                id: "sk".into(),
                title: Some("Traffic".into()),
                subtitle: None,
                unit: Some("req/s".into()),
                nodes: vec![
                    SankeyNode {
                        id: "in".into(),
                        label: "Ingress".into(),
                        ..Default::default()
                    },
                    SankeyNode {
                        id: "api".into(),
                        label: "API".into(),
                        ..Default::default()
                    },
                ],
                links: vec![SankeyLink {
                    source: "in".into(),
                    target: "api".into(),
                    value: 120.0,
                    label: None,
                }],
            }),
            DiagramDocument::Quadrant(QuadrantDiagram {
                kind: "quadrant".into(),
                id: "q".into(),
                title: Some("Priority".into()),
                subtitle: None,
                x_axis_low: "Low Effort".into(),
                x_axis_high: "High Effort".into(),
                y_axis_low: "Low Impact".into(),
                y_axis_high: "High Impact".into(),
                quadrants: QuadrantLabels {
                    q1: "Major".into(),
                    q2: "Quick Wins".into(),
                    q3: "Fill-ins".into(),
                    q4: "Thankless".into(),
                },
                points: vec![QuadrantPoint {
                    id: "p1".into(),
                    label: "Cache".into(),
                    x: 0.25,
                    y: 0.85,
                    radius: None,
                    tone: None,
                    phase_color: None,
                    note: None,
                }],
            }),
            DiagramDocument::GitGraph(GitGraphDiagram {
                kind: "gitgraph".into(),
                id: "gg".into(),
                title: Some("History".into()),
                subtitle: None,
                direction: Direction::TD,
                main_branch: "main".into(),
                branches: vec![
                    GitBranch {
                        name: "main".into(),
                        lane: 0,
                        phase_color: EditorialPhaseColor::Blue,
                    },
                    GitBranch {
                        name: "feat".into(),
                        lane: 1,
                        phase_color: EditorialPhaseColor::Teal,
                    },
                ],
                commits: vec![
                    GitCommit {
                        seq: 1,
                        id: "c1".into(),
                        branch: "main".into(),
                        commit_type: GitCommitType::Normal,
                        tag: Some("v0.1".into()),
                        parents: vec![],
                        cherry_picked_from: None,
                    },
                    GitCommit {
                        seq: 2,
                        id: "c2".into(),
                        branch: "feat".into(),
                        commit_type: GitCommitType::Highlight,
                        tag: None,
                        parents: vec!["c1".into()],
                        cherry_picked_from: None,
                    },
                ],
            }),
        ];

        for doc in &docs {
            let unicode = render_document_text(doc, false);
            assert!(
                unicode.lines().count() >= 3,
                "expected multi-line output for {}",
                doc.family_name()
            );

            let ascii = render_document_text(doc, true);
            assert!(
                ascii.is_ascii(),
                "expected strict ASCII output for {}: {ascii}",
                doc.family_name()
            );
            assert!(ascii.lines().count() >= 3);
        }

        let sec_uni = render_document_text(&docs[0], false);
        assert!(sec_uni.contains('┌') && sec_uni.contains('►'));
        let sec_asc = render_document_text(&docs[0], true);
        assert!(sec_asc.contains('+') && sec_asc.contains("->"));
    }
}
