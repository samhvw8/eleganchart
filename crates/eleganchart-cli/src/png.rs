use std::collections::HashMap;

use resvg::tiny_skia::{Color, Pixmap, Transform};
use resvg::usvg;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThemeKind {
    Light,
    Dark,
}

fn detect_svg_theme(svg: &str) -> ThemeKind {
    // Inspect the opening <svg ...> tag for data-theme="dark" / data-theme='dark'.
    let Some(svg_start) = svg.find("<svg") else {
        return ThemeKind::Light;
    };
    let rest = &svg[svg_start..];
    let tag_end = rest.find('>').unwrap_or(rest.len().min(512));
    let open_tag = &rest[..tag_end];
    if open_tag.contains("data-theme=\"dark\"") || open_tag.contains("data-theme='dark'") {
        ThemeKind::Dark
    } else {
        ThemeKind::Light
    }
}

fn strip_css_comments(css: &str) -> std::borrow::Cow<'_, str> {
    if !css.contains("/*") {
        return std::borrow::Cow::Borrowed(css);
    }
    let mut out = String::with_capacity(css.len());
    let mut pos = 0usize;
    while let Some(rel) = css[pos..].find("/*") {
        let start = pos + rel;
        out.push_str(&css[pos..start]);
        if let Some(end_rel) = css[start + 2..].find("*/") {
            pos = start + 2 + end_rel + 2;
        } else {
            pos = css.len();
            break;
        }
    }
    if pos < css.len() {
        out.push_str(&css[pos..]);
    }
    std::borrow::Cow::Owned(out)
}

fn find_matching_brace(s: &str, open_idx: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = open_idx;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'{' => depth += 1,
                b'}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn selector_matches_theme(sel: &str, theme: ThemeKind) -> bool {
    let lower = sel.to_ascii_lowercase();
    if lower.contains("[data-theme=\"dark\"]") || lower.contains("[data-theme='dark']") {
        return theme == ThemeKind::Dark;
    }
    if lower.contains(":not([data-theme=\"light\"])") || lower.contains(":not([data-theme='light'])")
    {
        return theme == ThemeKind::Dark;
    }
    if lower.contains("[data-theme=\"light\"]") || lower.contains("[data-theme='light']") {
        return theme == ThemeKind::Light;
    }
    true
}

fn selector_is_supported_by_usvg(sel: &str) -> bool {
    let lower = sel.to_ascii_lowercase();
    !lower.contains(":hover")
        && !lower.contains(":has(")
        && !lower.contains(":focus")
        && !lower.contains(":active")
        && !lower.contains(":not(")
}

fn split_declarations(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = body.as_bytes();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'(' => depth += 1,
                b')' => depth = depth.saturating_sub(1),
                b';' if depth == 0 => {
                    let part = body[start..i].trim();
                    if !part.is_empty() {
                        out.push(part);
                    }
                    start = i + 1;
                }
                _ => {}
            }
        }
        i += 1;
    }
    let tail = body[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

fn collect_css_rules(
    css: &str,
    theme: ThemeKind,
    vars: &mut HashMap<String, String>,
    kept_rules: &mut Vec<(String, Vec<(String, String)>)>,
) {
    let mut i = 0usize;
    let len = css.len();
    while i < len {
        // Skip whitespace
        while i < len && css.as_bytes()[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            break;
        }
        // Find next '{' or ';'
        let rest = &css[i..];
        let next_brace = rest.find('{');
        let next_semi = rest.find(';');

        if let Some(semi) = next_semi {
            if next_brace.is_none() || semi < next_brace.unwrap() {
                // Standalone at-rule like @charset / @import; skip it.
                i += semi + 1;
                continue;
            }
        }

        let Some(rel_open) = next_brace else {
            break;
        };
        let header = rest[..rel_open].trim();
        let abs_open = i + rel_open;
        let Some(abs_close) = find_matching_brace(css, abs_open) else {
            break;
        };
        let body = &css[abs_open + 1..abs_close];
        i = abs_close + 1;

        if header.starts_with('@') {
            let lower = header.to_ascii_lowercase();
            if lower.starts_with("@media")
                && lower.contains("prefers-color-scheme")
                && lower.contains("dark")
                && theme == ThemeKind::Dark
            {
                collect_css_rules(body, theme, vars, kept_rules);
            }
            // Strip @keyframes, other @media, etc.
            continue;
        }

        let matching_selectors: Vec<String> = header
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty() && selector_matches_theme(s, theme))
            .map(str::to_string)
            .collect();

        if matching_selectors.is_empty() {
            continue;
        }

        let mut normal_decls: Vec<(String, String)> = Vec::new();
        for decl in split_declarations(body) {
            let Some((prop, val)) = decl.split_once(':') else {
                continue;
            };
            let prop = prop.trim();
            let val = val.trim();
            if prop.starts_with("--") {
                vars.insert(prop.to_string(), val.to_string());
            } else if !prop.eq_ignore_ascii_case("transition")
                && !prop.eq_ignore_ascii_case("animation")
                && !prop.eq_ignore_ascii_case("cursor")
            {
                normal_decls.push((prop.to_string(), val.to_string()));
            }
        }

        if !normal_decls.is_empty() {
            let clean_sels: Vec<String> = matching_selectors
                .into_iter()
                .filter(|s| selector_is_supported_by_usvg(s))
                .collect();
            if !clean_sels.is_empty() {
                kept_rules.push((clean_sels.join(", "), normal_decls));
            }
        }
    }
}

fn split_var_args(inner: &str) -> (&str, Option<&str>) {
    let bytes = inner.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'(' => depth += 1,
                b')' => depth = depth.saturating_sub(1),
                b',' if depth == 0 => {
                    return (inner[..i].trim(), Some(inner[i + 1..].trim()));
                }
                _ => {}
            }
        }
        i += 1;
    }
    (inner.trim(), None)
}

fn replace_css_vars(input: &str, vars: &HashMap<String, String>) -> String {
    if !input.contains("var(") {
        return input.to_string();
    }
    let mut current = input.to_string();
    for _ in 0..4 {
        if !current.contains("var(") {
            break;
        }
        let mut out = String::with_capacity(current.len());
        let bytes = current.as_bytes();
        let mut i = 0usize;
        let mut changed = false;

        while let Some(rel) = current[i..].find("var(") {
            let var_pos = i + rel;
            out.push_str(&current[i..var_pos]);
            let start = var_pos + 4;
            let mut depth = 1usize;
            let mut quote: Option<u8> = None;
            let mut j = start;
            while j < bytes.len() && depth > 0 {
                let b = bytes[j];
                if let Some(q) = quote {
                    if b == b'\\' {
                        j += 2;
                        continue;
                    }
                    if b == q {
                        quote = None;
                    }
                } else {
                    match b {
                        b'"' | b'\'' => quote = Some(b),
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                }
                j += 1;
            }
            if depth == 0 {
                let inner = &current[start..j - 1];
                let (name, fallback) = split_var_args(inner);
                if let Some(val) = vars.get(name) {
                    out.push_str(val);
                    changed = true;
                    i = j;
                    continue;
                } else if let Some(fb) = fallback {
                    out.push_str(fb);
                    changed = true;
                    i = j;
                    continue;
                }
            }
            out.push_str("var(");
            i = start;
        }
        if i < bytes.len() {
            out.push_str(&current[i..]);
        }
        current = out;
        if !changed {
            break;
        }
    }
    current
}

fn preprocess_svg_for_usvg(svg: &str) -> (String, HashMap<String, String>, ThemeKind) {
    let theme = detect_svg_theme(svg);
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut rewritten = String::with_capacity(svg.len());
    let mut pos = 0usize;

    while let Some(rel_start) = svg[pos..].find("<style") {
        let tag_start = pos + rel_start;
        rewritten.push_str(&svg[pos..tag_start]);

        let Some(gt_rel) = svg[tag_start..].find('>') else {
            rewritten.push_str(&svg[tag_start..]);
            pos = svg.len();
            break;
        };
        let css_start = tag_start + gt_rel + 1;
        let Some(end_rel) = svg[css_start..].find("</style>") else {
            rewritten.push_str(&svg[tag_start..]);
            pos = svg.len();
            break;
        };
        let css_raw = &svg[css_start..css_start + end_rel];
        let cleaned_css = strip_css_comments(css_raw);

        let mut kept_rules = Vec::new();
        collect_css_rules(&cleaned_css, theme, &mut vars, &mut kept_rules);

        let mut clean_style = String::new();
        for (sel, decls) in kept_rules {
            clean_style.push_str(&sel);
            clean_style.push_str(" { ");
            for (prop, val) in decls {
                clean_style.push_str(&prop);
                clean_style.push_str(": ");
                clean_style.push_str(&val);
                clean_style.push_str("; ");
            }
            clean_style.push_str("}\n");
        }

        rewritten.push_str(&svg[tag_start..css_start]);
        rewritten.push_str(&clean_style);
        rewritten.push_str("</style>");
        pos = css_start + end_rel + "</style>".len();
    }
    if pos < svg.len() {
        rewritten.push_str(&svg[pos..]);
    }

    // Resolve any var(--...) references inside collected CSS variable values too.
    let resolved_vars: HashMap<String, String> = vars
        .iter()
        .map(|(k, v)| (k.clone(), replace_css_vars(v, &vars)))
        .collect();

    let resolved_svg = replace_css_vars(&rewritten, &resolved_vars);
    (resolved_svg, resolved_vars, theme)
}

fn parse_css_color(raw: &str) -> Option<Color> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix('#') {
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                return Some(Color::from_rgba8(r, g, b, 255));
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                return Some(Color::from_rgba8(r, g, b, 255));
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                return Some(Color::from_rgba8(r, g, b, a));
            }
            _ => return None,
        }
    }
    let lower = s.to_ascii_lowercase();
    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|t| t.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 3 || parts.len() == 4 {
            let r = parts[0].parse::<f32>().ok()?.round().clamp(0.0, 255.0) as u8;
            let g = parts[1].parse::<f32>().ok()?.round().clamp(0.0, 255.0) as u8;
            let b = parts[2].parse::<f32>().ok()?.round().clamp(0.0, 255.0) as u8;
            let a = if parts.len() == 4 {
                (parts[3].parse::<f32>().ok()?.clamp(0.0, 1.0) * 255.0).round() as u8
            } else {
                255
            };
            return Some(Color::from_rgba8(r, g, b, a));
        }
    }
    None
}

fn needs_full_system_fonts(svg: &str) -> bool {
    svg.chars().any(|c| {
        let cp = c as u32;
        cp >= 0x0590 && !(0x2000..=0x27FF).contains(&cp)
    })
}

fn needs_mono_font(svg: &str) -> bool {
    svg.contains("monospace")
        || svg.contains("Menlo")
        || svg.contains("JetBrains")
        || svg.contains("IBM Plex Mono")
        || svg.contains("Monaco")
        || svg.contains("Courier")
        || svg.contains(".fm")
}

fn load_first_font_group(db: &mut usvg::fontdb::Database, paths: &[&str]) -> bool {
    let mut loaded = false;
    for p in paths {
        let path = std::path::Path::new(p);
        if path.exists() && db.load_font_file(path).is_ok() {
            loaded = true;
        }
    }
    loaded
}

fn load_targeted_fonts(db: &mut usvg::fontdb::Database, svg: &str) {
    if needs_full_system_fonts(svg) {
        db.load_system_fonts();
        return;
    }
    const SANS_GROUPS: &[(&str, &[&str])] = &[
        (
            "Arial",
            &[
                "/System/Library/Fonts/Supplemental/Arial.ttf",
                "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            ],
        ),
        ("Helvetica", &["/System/Library/Fonts/Helvetica.ttc"]),
        (
            "DejaVu Sans",
            &[
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            ],
        ),
        (
            "Liberation Sans",
            &[
                "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
            ],
        ),
    ];
    for (family, files) in SANS_GROUPS {
        if load_first_font_group(db, files) {
            db.set_sans_serif_family(*family);
            break;
        }
    }
    if needs_mono_font(svg) {
        const MONO_GROUPS: &[(&str, &[&str])] = &[
            ("Menlo", &["/System/Library/Fonts/Menlo.ttc"]),
            (
                "DejaVu Sans Mono",
                &["/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"],
            ),
            (
                "Liberation Mono",
                &["/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf"],
            ),
        ];
        for (family, files) in MONO_GROUPS {
            if load_first_font_group(db, files) {
                db.set_monospace_family(*family);
                break;
            }
        }
    }
    if db.faces().next().is_none() {
        db.load_system_fonts();
    }
}

const ADLER_MOD: u32 = 65521;

const fn make_crc32_tables() -> [[u32; 256]; 4] {
    let mut tables = [[0u32; 256]; 4];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if (c & 1) != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        tables[0][i] = c;
        i += 1;
    }
    let mut i = 0usize;
    while i < 256 {
        let mut c = tables[0][i];
        let mut t = 1usize;
        while t < 4 {
            c = (c >> 8) ^ tables[0][(c & 0xff) as usize];
            tables[t][i] = c;
            t += 1;
        }
        i += 1;
    }
    tables
}

static CRC32_TABLES: [[u32; 256]; 4] = make_crc32_tables();

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    crc = !crc;
    let chunks = data.chunks_exact(4);
    let rem = chunks.remainder();
    for chunk in chunks {
        let v = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) ^ crc;
        crc = CRC32_TABLES[3][(v & 0xff) as usize]
            ^ CRC32_TABLES[2][((v >> 8) & 0xff) as usize]
            ^ CRC32_TABLES[1][((v >> 16) & 0xff) as usize]
            ^ CRC32_TABLES[0][(v >> 24) as usize];
    }
    for &b in rem {
        crc = CRC32_TABLES[0][((crc ^ (b as u32)) & 0xff) as usize] ^ (crc >> 8);
    }
    !crc
}

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let mut crc = crc32_update(0, tag);
    crc = crc32_update(crc, data);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn adler32_update(adler: u32, data: &[u8]) -> u32 {
    let mut s1 = adler & 0xffff;
    let mut s2 = (adler >> 16) & 0xffff;
    // Process in 5552-byte chunks to avoid modulo per byte while preventing u32 overflow.
    for chunk in data.chunks(5552) {
        for &b in chunk {
            s1 += b as u32;
            s2 += s1;
        }
        s1 %= ADLER_MOD;
        s2 %= ADLER_MOD;
    }
    (s2 << 16) | s1
}

fn adler32_combine(adler1: u32, adler2: u32, len2: usize) -> u32 {
    let rem = (len2 % (ADLER_MOD as usize)) as u64;
    let base = ADLER_MOD as u64;
    let mut sum1 = (adler1 & 0xffff) as u64;
    let mut sum2 = (rem * sum1) % base;
    sum1 = (sum1 + ((adler2 & 0xffff) as u64) + base - 1) % base;
    sum2 = (sum2
        + (((adler1 >> 16) & 0xffff) as u64)
        + (((adler2 >> 16) & 0xffff) as u64)
        + base
        - rem)
        % base;
    ((sum2 as u32) << 16) | (sum1 as u32)
}

const fn rev_bits(val: u32, len: u8) -> u16 {
    let mut out = 0u16;
    let mut i = 0u8;
    while i < len {
        if (val & (1 << i)) != 0 {
            out |= 1 << (len - 1 - i);
        }
        i += 1;
    }
    out
}

const fn make_fixed_lit_table() -> [(u16, u8); 286] {
    let mut table = [(0u16, 0u8); 286];
    let mut s = 0usize;
    while s <= 143 {
        table[s] = (rev_bits((0x30 + s) as u32, 8), 8);
        s += 1;
    }
    while s <= 255 {
        table[s] = (rev_bits((0x190 + (s - 144)) as u32, 9), 9);
        s += 1;
    }
    while s <= 279 {
        table[s] = (rev_bits((s - 256) as u32, 7), 7);
        s += 1;
    }
    while s <= 285 {
        table[s] = (rev_bits((0xc0 + (s - 280)) as u32, 8), 8);
        s += 1;
    }
    table
}

static FIXED_LIT: [(u16, u8); 286] = make_fixed_lit_table();

struct DeflateBits {
    buf: Vec<u8>,
    acc: u64,
    bits: u8,
}

impl DeflateBits {
    fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
            acc: 0,
            bits: 0,
        }
    }

    #[inline]
    fn push(&mut self, val: u32, len: u8) {
        self.acc |= (val as u64) << self.bits;
        self.bits += len;
        while self.bits >= 32 {
            self.buf.extend_from_slice(&(self.acc as u32).to_le_bytes());
            self.acc >>= 32;
            self.bits -= 32;
        }
    }

    #[inline]
    fn push_lit(&mut self, sym: usize) {
        let (code, len) = FIXED_LIT[sym];
        self.push(code as u32, len);
    }

    #[inline]
    fn push_match(&mut self, match_len: usize, dist_code_rev: u32) {
        let (sym, extra_bits, extra_val) = match match_len {
            3..=10 => (257 + (match_len - 3), 0u8, 0u32),
            11..=18 => {
                let d = match_len - 11;
                (265 + (d >> 1), 1, (d & 1) as u32)
            }
            19..=34 => {
                let d = match_len - 19;
                (269 + (d >> 2), 2, (d & 3) as u32)
            }
            35..=66 => {
                let d = match_len - 35;
                (273 + (d >> 3), 3, (d & 7) as u32)
            }
            67..=130 => {
                let d = match_len - 67;
                (277 + (d >> 4), 4, (d & 15) as u32)
            }
            131..=257 => {
                let d = match_len - 131;
                (281 + (d >> 5), 5, (d & 31) as u32)
            }
            258 => (285, 0, 0),
            _ => unreachable!(),
        };
        self.push_lit(sym);
        if extra_bits > 0 {
            self.push(extra_val, extra_bits);
        }
        // Distance code is always 5 bits MSB-first.
        self.push(dist_code_rev, 5);
    }

    fn finish_sync_flush(mut self) -> Vec<u8> {
        // EOB symbol 256, then BFINAL=0 BTYPE=00 (3 zero bits), pad byte, empty stored header.
        self.push_lit(256);
        self.push(0, 3);
        while self.bits >= 8 {
            self.buf.push((self.acc & 0xff) as u8);
            self.acc >>= 8;
            self.bits -= 8;
        }
        if self.bits > 0 {
            self.buf.push((self.acc & 0xff) as u8);
        }
        self.buf.extend_from_slice(&[0x00, 0x00, 0xff, 0xff]);
        self.buf
    }
}

#[inline]
fn copy_rgba_to_rgb_uniform(
    src: &[u8],
    dst: &mut [u8],
    first_px: &mut Option<u32>,
    uniform: &mut bool,
) {
    let mut target = first_px.unwrap_or_else(|| {
        if src.len() >= 4 {
            let px = u32::from_ne_bytes([src[0], src[1], src[2], src[3]]);
            *first_px = Some(px);
            px
        } else {
            0
        }
    });
    if src.len() < 4 {
        *uniform = false;
    }
    for (px_src, px_dst) in src.chunks_exact(4).zip(dst.chunks_exact_mut(3)) {
        let px = u32::from_ne_bytes([px_src[0], px_src[1], px_src[2], px_src[3]]);
        if *uniform && px != target {
            *uniform = false;
            target = px;
        }
        px_dst[0] = px_src[0];
        px_dst[1] = px_src[1];
        px_dst[2] = px_src[2];
    }
}

fn deflate_scanline(
    bw: &mut DeflateBits,
    adler: &mut u32,
    scanline: &[u8],
    uniform: bool,
    width: usize,
) {
    const DIST1_REV: u32 = rev_bits(0, 5) as u32;
    const DIST3_REV: u32 = rev_bits(2, 5) as u32;
    let stride = 1 + width * 3;
    *adler = adler32_update(*adler, scanline);

    if uniform && width >= 2 {
        bw.push_lit(0);
        bw.push_lit(scanline[1] as usize);
        bw.push_lit(scanline[2] as usize);
        bw.push_lit(scanline[3] as usize);
        let mut rem = (width - 1) * 3;
        while rem >= 258 {
            bw.push_match(258, DIST3_REV);
            rem -= 258;
        }
        if rem >= 3 {
            bw.push_match(rem, DIST3_REV);
        } else {
            for j in (stride - rem)..stride {
                bw.push_lit(scanline[j] as usize);
            }
        }
        return;
    }

    let mut i = 0usize;
    while i < stride {
        if i >= 3 && scanline[i] == scanline[i - 3] && scanline[i + 1..].len() >= 2 {
            // Check distance-1 run first if all bytes match byte[i-1] (covers solid #ffffff / #000000).
            if scanline[i] == scanline[i - 1]
                && scanline[i + 1] == scanline[i]
                && scanline[i + 2] == scanline[i]
            {
                let b = scanline[i];
                let max_k = (stride - i).min(258);
                let mut k = 3usize;
                while k < max_k && scanline[i + k] == b {
                    k += 1;
                }
                bw.push_match(k, DIST1_REV);
                i += k;
                continue;
            }
            if scanline[i + 1] == scanline[i - 2] && scanline[i + 2] == scanline[i - 1] {
                let max_k = (stride - i).min(258);
                let mut k = 3usize;
                while k + 3 <= max_k
                    && scanline[i + k] == scanline[i - 3]
                    && scanline[i + k + 1] == scanline[i - 2]
                    && scanline[i + k + 2] == scanline[i - 1]
                {
                    k += 3;
                }
                while k < max_k && scanline[i + k] == scanline[i + k - 3] {
                    k += 1;
                }
                bw.push_match(k, DIST3_REV);
                i += k;
                continue;
            }
        }
        bw.push_lit(scanline[i] as usize);
        i += 1;
    }
}

fn encode_rgb_strip_deflate(
    rgba: &[u8],
    width: usize,
    row_start: usize,
    row_end: usize,
) -> (Vec<u8>, u32, usize) {
    let stride = 1 + width * 3;
    let strip_rows = row_end - row_start;
    let uncomp_len = strip_rows * stride;
    let mut scanline = vec![0u8; stride];
    let mut bw = DeflateBits::with_capacity((uncomp_len / 8).max(256));
    // BFINAL=0, BTYPE=01 (fixed Huffman): bit 0 = 0, bits 1..2 = 01 -> 0b010 = 2.
    bw.push(2, 3);

    let mut adler = 1u32;
    for y in row_start..row_end {
        scanline[0] = 0; // PNG filter = None
        let src = &rgba[y * width * 4..(y + 1) * width * 4];
        let mut first_px = None;
        let mut uniform = !src.is_empty();
        copy_rgba_to_rgb_uniform(src, &mut scanline[1..], &mut first_px, &mut uniform);
        deflate_scanline(&mut bw, &mut adler, &scanline, uniform, width);
    }

    (bw.finish_sync_flush(), adler, uncomp_len)
}

struct RenderedColumn {
    pixmap: Pixmap,
    inner_x: usize,
    inner_w: usize,
    dst_x: usize,
}

fn encode_columns_strip_deflate(
    cols: &[RenderedColumn],
    width: usize,
    row_start: usize,
    row_end: usize,
) -> (Vec<u8>, u32, usize) {
    let stride = 1 + width * 3;
    let strip_rows = row_end - row_start;
    let uncomp_len = strip_rows * stride;
    let mut scanline = vec![0u8; stride];
    let mut bw = DeflateBits::with_capacity((uncomp_len / 8).max(256));
    bw.push(2, 3);

    let mut adler = 1u32;
    for y in row_start..row_end {
        scanline[0] = 0;
        let mut first_px = None;
        let mut uniform = width > 0;
        for col in cols {
            let col_w = col.pixmap.width() as usize;
            let row_off = (y * col_w + col.inner_x) * 4;
            let src = &col.pixmap.data()[row_off..row_off + col.inner_w * 4];
            let dst_off = 1 + col.dst_x * 3;
            let dst = &mut scanline[dst_off..dst_off + col.inner_w * 3];
            copy_rgba_to_rgb_uniform(src, dst, &mut first_px, &mut uniform);
        }
        deflate_scanline(&mut bw, &mut adler, &scanline, uniform, width);
    }

    (bw.finish_sync_flush(), adler, uncomp_len)
}

fn assemble_rgb24_png(width: u32, height: u32, strips: Vec<(Vec<u8>, u32, usize)>) -> Vec<u8> {
    let idat_cap: usize = 2 + strips.iter().map(|s| s.0.len()).sum::<usize>() + 9;
    let mut idat = Vec::with_capacity(idat_cap);
    // Zlib header: CMF=0x78 (Deflate, 32K window), FLG=0x01 (FCHECK makes 0x7801 % 31 == 0)
    idat.extend_from_slice(&[0x78, 0x01]);
    let mut total_adler = 1u32;
    for (chunk, strip_adler, strip_len) in strips {
        idat.extend_from_slice(&chunk);
        total_adler = adler32_combine(total_adler, strip_adler, strip_len);
    }
    // Final empty stored block (BFINAL=1, BTYPE=00) + Adler32
    idat.extend_from_slice(&[0x01, 0x00, 0x00, 0xff, 0xff]);
    idat.extend_from_slice(&total_adler.to_be_bytes());

    let mut out = Vec::with_capacity(8 + 25 + 12 + idat.len() + 12);
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 2; // color type 2 = RGB24
    write_png_chunk(&mut out, b"IHDR", &ihdr);
    write_png_chunk(&mut out, b"IDAT", &idat);
    write_png_chunk(&mut out, b"IEND", &[]);
    out
}

fn group_has_isolated_descendant(group: &usvg::Group) -> bool {
    for node in group.children() {
        if let usvg::Node::Group(g) = node {
            if g.should_isolate() || group_has_isolated_descendant(g) {
                return true;
            }
        }
    }
    false
}

fn group_safe_for_culled_render(group: &usvg::Group) -> bool {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => {
                if !g.should_isolate()
                    && (group_has_isolated_descendant(g)
                        || node.abs_layer_bounding_box().is_none())
                {
                    if !group_safe_for_culled_render(g) {
                        return false;
                    }
                } else if node.abs_layer_bounding_box().is_none() && !g.children().is_empty() {
                    return false;
                }
            }
            usvg::Node::Path(p) => {
                if node.abs_layer_bounding_box().is_none() && p.is_visible() {
                    if let Some(stroke) = p.stroke() {
                        if !matches!(stroke.paint(), usvg::Paint::Color(_)) {
                            return false;
                        }
                    }
                }
            }
            _ => {
                if node.abs_layer_bounding_box().is_none() {
                    return false;
                }
            }
        }
    }
    true
}

fn stroke_zero_area_path(
    path: &usvg::Path,
    cur_tf: Transform,
    x_min_svg: f32,
    x_max_svg: f32,
    y_min_svg: f32,
    y_max_svg: f32,
    pixmap: &mut resvg::tiny_skia::PixmapMut,
) {
    if !path.is_visible() {
        return;
    }
    let sbox = path.abs_stroke_bounding_box();
    if sbox.right() < x_min_svg
        || sbox.left() > x_max_svg
        || sbox.bottom() < y_min_svg
        || sbox.top() > y_max_svg
    {
        return;
    }
    let Some(stroke) = path.stroke() else {
        return;
    };
    let usvg::Paint::Color(c) = stroke.paint() else {
        return;
    };
    let mut paint = resvg::tiny_skia::Paint::default();
    paint.set_color_rgba8(c.red, c.green, c.blue, stroke.opacity().to_u8());
    paint.anti_alias = path.rendering_mode().use_shape_antialiasing();
    paint.blend_mode = resvg::tiny_skia::BlendMode::SourceOver;
    pixmap.stroke_path(path.data(), &paint, &stroke.to_tiny_skia(), cur_tf, None);
}

fn render_group_culled(
    group: &usvg::Group,
    cur_tf: Transform,
    x_min_svg: f32,
    x_max_svg: f32,
    y_min_svg: f32,
    y_max_svg: f32,
    pixmap: &mut resvg::tiny_skia::PixmapMut,
) {
    for node in group.children() {
        let Some(bbox) = node.abs_layer_bounding_box() else {
            match node {
                usvg::Node::Group(g) if !g.should_isolate() => {
                    render_group_culled(
                        g,
                        cur_tf.pre_concat(g.transform()),
                        x_min_svg,
                        x_max_svg,
                        y_min_svg,
                        y_max_svg,
                        pixmap,
                    );
                }
                usvg::Node::Path(p) => {
                    stroke_zero_area_path(
                        p, cur_tf, x_min_svg, x_max_svg, y_min_svg, y_max_svg, pixmap,
                    );
                }
                _ => {}
            }
            continue;
        };
        if bbox.right() < x_min_svg
            || bbox.left() > x_max_svg
            || bbox.bottom() < y_min_svg
            || bbox.top() > y_max_svg
        {
            continue;
        }
        if let usvg::Node::Group(g) = node {
            if !g.should_isolate()
                && group_has_isolated_descendant(g)
                && (bbox.left() < x_min_svg
                    || bbox.right() > x_max_svg
                    || bbox.top() < y_min_svg
                    || bbox.bottom() > y_max_svg)
            {
                render_group_culled(
                    g,
                    cur_tf.pre_concat(g.transform()),
                    x_min_svg,
                    x_max_svg,
                    y_min_svg,
                    y_max_svg,
                    pixmap,
                );
                continue;
            }
        }
        resvg::render_node(node, cur_tf.pre_translate(bbox.x(), bbox.y()), pixmap);
    }
}

/// Rasterize an SVG document (including `--sc-*` CSS custom properties) to PNG bytes.
pub fn render_svg_to_png(svg: &str, scale: f32) -> Result<Vec<u8>, String> {
    let scale = if scale.is_finite() {
        scale.clamp(0.25, 4.0)
    } else {
        1.0
    };

    let (resolved_svg, vars, theme) = preprocess_svg_for_usvg(svg);

    let mut opt = usvg::Options::default();
    load_targeted_fonts(opt.fontdb_mut(), &resolved_svg);

    let tree = usvg::Tree::from_str(&resolved_svg, &opt)
        .map_err(|e| format!("Failed parsing SVG for PNG export: {e}"))?;

    let size = tree.size();
    let width = ((size.width() * scale).ceil() as u32).max(1);
    let height = ((size.height() * scale).ceil() as u32).max(1);

    let default_bg = match theme {
        ThemeKind::Dark => Color::from_rgba8(15, 23, 42, 255),
        ThemeKind::Light => Color::WHITE,
    };
    let bg = vars
        .get("--sc-paper")
        .and_then(|v| parse_css_color(v))
        .unwrap_or(default_bg);

    // Fallback to tiny-skia RGBA encoder only if canvas background is non-opaque.
    if bg.to_color_u8().alpha() != 255 {
        let mut pixmap = Pixmap::new(width, height)
            .ok_or_else(|| format!("Failed allocating {width}x{height} PNG pixmap"))?;
        pixmap.fill(bg);
        resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        return pixmap
            .encode_png()
            .map_err(|e| format!("Failed encoding PNG: {e}"));
    }

    let pixels = (width as u64) * (height as u64);
    let n_threads = if pixels >= 200_000 && height >= 64 {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .clamp(2, 8)
            .min(height as usize)
    } else {
        1
    };

    if n_threads == 1 {
        let mut pixmap = Pixmap::new(width, height)
            .ok_or_else(|| format!("Failed allocating {width}x{height} PNG pixmap"))?;
        pixmap.fill(bg);
        resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        let strip = encode_rgb_strip_deflate(pixmap.data(), width as usize, 0, height as usize);
        return Ok(assemble_rgb24_png(width, height, vec![strip]));
    }

    const HALO_PAD: u32 = 16;
    let use_culled = group_safe_for_culled_render(tree.root());
    if (width as u64) * 2 > (height as u64) * 3 && width >= (n_threads as u32) * 32 {
        let col_results: Vec<Result<RenderedColumn, String>> = std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(n_threads);
            for tid in 0..n_threads {
                let x0 = ((tid as u64 * width as u64) / n_threads as u64) as u32;
                let x1 = (((tid + 1) as u64 * width as u64) / n_threads as u64) as u32;
                let tree_ref = &tree;
                handles.push(scope.spawn(move || {
                    let x_start = x0.saturating_sub(HALO_PAD);
                    let x_end = x1.saturating_add(HALO_PAD).min(width);
                    let render_w = (x_end - x_start).max(1);
                    let mut col = Pixmap::new(render_w, height)
                        .ok_or_else(|| format!("Failed allocating {render_w}x{height} col pixmap"))?;
                    col.fill(bg);
                    let col_tf = Transform::from_scale(scale, scale).post_translate(-(x_start as f32), 0.0);
                    if use_culled {
                        let pad_svg = 24.0 / scale;
                        let x_min_svg = (x_start as f32) / scale - pad_svg;
                        let x_max_svg = (x_end as f32) / scale + pad_svg;
                        let y_min_svg = -pad_svg;
                        let y_max_svg = (height as f32) / scale + pad_svg;
                        render_group_culled(
                            tree_ref.root(),
                            col_tf,
                            x_min_svg,
                            x_max_svg,
                            y_min_svg,
                            y_max_svg,
                            &mut col.as_mut(),
                        );
                    } else {
                        resvg::render(tree_ref, col_tf, &mut col.as_mut());
                    }
                    Ok(RenderedColumn {
                        pixmap: col,
                        inner_x: (x0 - x_start) as usize,
                        inner_w: (x1 - x0) as usize,
                        dst_x: x0 as usize,
                    })
                }));
            }
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_else(|_| Err("PNG col thread panicked".to_string())))
                .collect()
        });

        let mut cols = Vec::with_capacity(n_threads);
        for r in col_results {
            cols.push(r?);
        }

        let strip_results: Vec<Result<(Vec<u8>, u32, usize), String>> = std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(n_threads);
            let cols_ref = &cols;
            for tid in 0..n_threads {
                let y0 = ((tid as u64 * height as u64) / n_threads as u64) as usize;
                let y1 = (((tid + 1) as u64 * height as u64) / n_threads as u64) as usize;
                handles.push(scope.spawn(move || {
                    Ok(encode_columns_strip_deflate(cols_ref, width as usize, y0, y1))
                }));
            }
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_else(|_| Err("PNG encode thread panicked".to_string())))
                .collect()
        });

        let mut strips = Vec::with_capacity(n_threads);
        for r in strip_results {
            strips.push(r?);
        }
        return Ok(assemble_rgb24_png(width, height, strips));
    }

    let strip_results: Vec<Result<(Vec<u8>, u32, usize), String>> = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(n_threads);
        for tid in 0..n_threads {
            let y0 = ((tid as u64 * height as u64) / n_threads as u64) as u32;
            let y1 = (((tid + 1) as u64 * height as u64) / n_threads as u64) as u32;
            let tree_ref = &tree;
            handles.push(scope.spawn(move || {
                let y_start = y0.saturating_sub(HALO_PAD);
                let y_end = y1.saturating_add(HALO_PAD).min(height);
                let render_h = (y_end - y_start).max(1);
                let mut strip = Pixmap::new(width, render_h)
                    .ok_or_else(|| format!("Failed allocating {width}x{render_h} strip pixmap"))?;
                strip.fill(bg);
                let strip_tf = Transform::from_scale(scale, scale).post_translate(0.0, -(y_start as f32));
                if use_culled {
                    let pad_svg = 24.0 / scale;
                    let x_min_svg = -pad_svg;
                    let x_max_svg = (width as f32) / scale + pad_svg;
                    let y_min_svg = (y_start as f32) / scale - pad_svg;
                    let y_max_svg = (y_end as f32) / scale + pad_svg;
                    render_group_culled(
                        tree_ref.root(),
                        strip_tf,
                        x_min_svg,
                        x_max_svg,
                        y_min_svg,
                        y_max_svg,
                        &mut strip.as_mut(),
                    );
                } else {
                    resvg::render(tree_ref, strip_tf, &mut strip.as_mut());
                }
                let inner_start = (y0 - y_start) as usize;
                let inner_end = (y1 - y_start) as usize;
                Ok(encode_rgb_strip_deflate(
                    strip.data(),
                    width as usize,
                    inner_start,
                    inner_end,
                ))
            }));
        }
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| Err("PNG strip thread panicked".to_string())))
            .collect()
    });

    let mut strips = Vec::with_capacity(n_threads);
    for r in strip_results {
        strips.push(r?);
    }
    Ok(assemble_rgb24_png(width, height, strips))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_svg(theme_attr: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<svg id="test-0-svg" {theme_attr} viewBox="0 0 240 120" width="240" height="120" style="min-width:min(100%,240px)" xmlns="http://www.w3.org/2000/svg">
<defs>
  <style>
    #test-0-svg {{
      --sc-paper: #f8fafc;
      --sc-ink: #0f172a;
      --sc-tone-focal-fill: #fef2f2;
      --sc-tone-focal-stroke: #dc2626;
    }}
    @media (prefers-color-scheme: dark) {{
      #test-0-svg {{
        --sc-paper: #0f172a;
        --sc-ink: #f1f5f9;
        --sc-tone-focal-fill: #351419;
        --sc-tone-focal-stroke: #f87171;
      }}
    }}
    #test-0-svg[data-theme="light"] {{
      --sc-paper: #f8fafc;
      --sc-ink: #0f172a;
    }}
    #test-0-svg[data-theme="dark"] {{
      --sc-paper: #0f172a;
      --sc-ink: #f1f5f9;
      --sc-tone-focal-fill: #351419;
      --sc-tone-focal-stroke: #f87171;
    }}
    #test-0-svg:has(.node:hover) .node {{ opacity: 0.22; }}
    #test-0-svg .node-box {{ fill: var(--sc-tone-focal-fill); stroke: var(--sc-tone-focal-stroke); }}
    @media (prefers-reduced-motion: no-preference) {{
      @keyframes sc-flow {{ from {{ stroke-dashoffset: 28; }} to {{ stroke-dashoffset: 0; }} }}
    }}
  </style>
</defs>
<rect width="100%" height="100%" fill="var(--sc-paper)"/>
<rect class="node-box" x="20" y="20" width="200" height="80" rx="8" stroke-width="2"/>
<text x="120" y="64" fill="var(--sc-ink)" font-size="14" text-anchor="middle">Hello PNG</text>
</svg>"#
        )
    }

    #[test]
    fn resolves_light_and_dark_css_variables_and_strips_unsupported_rules() {
        let (light_svg, light_vars, light_theme) =
            preprocess_svg_for_usvg(&sample_svg("data-theme=\"light\""));
        assert_eq!(light_theme, ThemeKind::Light);
        assert_eq!(light_vars.get("--sc-paper").map(String::as_str), Some("#f8fafc"));
        assert!(!light_svg.contains("var(--"));
        assert!(!light_svg.contains("@media"));
        assert!(!light_svg.contains("@keyframes"));
        assert!(!light_svg.contains(":has("));
        assert!(light_svg.contains("fill: #fef2f2;"));

        let (dark_svg, dark_vars, dark_theme) =
            preprocess_svg_for_usvg(&sample_svg("data-theme=\"dark\""));
        assert_eq!(dark_theme, ThemeKind::Dark);
        assert_eq!(dark_vars.get("--sc-paper").map(String::as_str), Some("#0f172a"));
        assert_eq!(
            dark_vars.get("--sc-tone-focal-fill").map(String::as_str),
            Some("#351419")
        );
        assert!(!dark_svg.contains("var(--"));
        assert!(dark_svg.contains("fill: #351419;"));
    }

    #[test]
    fn renders_valid_png_with_clamped_scale_and_theme_background() {
        let light_png = render_svg_to_png(&sample_svg("data-theme=\"light\""), 2.0).unwrap();
        assert!(light_png.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]));

        let dark_png = render_svg_to_png(&sample_svg("data-theme=\"dark\""), 1.0).unwrap();
        assert!(dark_png.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]));
        assert_ne!(light_png, dark_png);
    }

    #[test]
    fn parallel_strip_rgb24_png_matches_single_threaded_resvg_pixels() {
        let svg = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg id="par-0-svg" data-theme="light" viewBox="0 0 600 400" width="600" height="400" xmlns="http://www.w3.org/2000/svg">
<defs>
  <style>
    #par-0-svg { --sc-paper: #f8fafc; --sc-ink: #0f172a; }
    #par-0-svg .box { fill: #ffffff; stroke: #2563eb; }
  </style>
  <filter id="par-0-shadow" x="-15%" y="-25%" width="130%" height="150%">
    <feDropShadow dx="0" dy="2" stdDeviation="3" flood-color="#000000" flood-opacity="0.18"/>
  </filter>
</defs>
<rect width="100%" height="100%" fill="var(--sc-paper)"/>
<line x1="20" y1="316" x2="580" y2="316" stroke="#64748b" stroke-width="1.5"/>
<g class="edge">
  <path d="M 40 200 L 560 200" fill="none" stroke="#0f172a" stroke-width="2"/>
  <path d="M 300 40 L 300 360" fill="none" stroke="#dc2626" stroke-width="2" stroke-dasharray="6,4"/>
</g>
<g class="edge-with-arrow">
  <path d="M 80 120 L 520 120" fill="none" stroke="#2563eb" stroke-width="2"/>
  <polygon points="520,115 530,120 520,125" fill="#2563eb"/>
</g>
<g transform="translate(10, 5)">
  <rect class="box" x="30" y="55" width="520" height="280" rx="12" stroke-width="2" filter="url(#par-0-shadow)"/>
</g>
<g filter="url(#par-0-shadow)">
  <rect class="box" x="120" y="340" width="360" height="40" rx="8" stroke-width="2"/>
</g>
<text x="300" y="205" fill="var(--sc-ink)" font-size="20" text-anchor="middle">Strip Boundary Shadow Test</text>
</svg>"##;

        let png_bytes = render_svg_to_png(svg, 1.5).unwrap();
        let decoded = Pixmap::decode_png(&png_bytes).expect("parallel RGB24 PNG must decode cleanly");
        assert_eq!(decoded.width(), 900);
        assert_eq!(decoded.height(), 600);

        // Render reference single-threaded RGBA pixmap using identical font & CSS resolution.
        let (resolved_svg, vars, _) = preprocess_svg_for_usvg(svg);
        let mut opt = usvg::Options::default();
        load_targeted_fonts(opt.fontdb_mut(), &resolved_svg);
        let tree = usvg::Tree::from_str(&resolved_svg, &opt).unwrap();
        let mut ref_pix = Pixmap::new(900, 600).unwrap();
        let bg = vars.get("--sc-paper").and_then(|v| parse_css_color(v)).unwrap();
        ref_pix.fill(bg);
        resvg::render(&tree, Transform::from_scale(1.5, 1.5), &mut ref_pix.as_mut());

        let mut max_diff = 0u8;
        let mut max_info = (0usize, 0usize, [0u8; 3], [0u8; 3]);
        let mut diff_count = 0usize;
        for (idx, (got, want)) in decoded
            .data()
            .chunks_exact(4)
            .zip(ref_pix.data().chunks_exact(4))
            .enumerate()
        {
            for c in 0..3 {
                let d = got[c].abs_diff(want[c]);
                if d > 0 {
                    diff_count += 1;
                    if d > max_diff {
                        max_diff = d;
                        max_info = (
                            idx % 900,
                            idx / 900,
                            [got[0], got[1], got[2]],
                            [want[0], want[1], want[2]],
                        );
                    }
                }
            }
        }
        assert!(
            max_diff <= 1,
            "Unexpected RGB divergence: max_diff={max_diff} at (x={}, y={}, got={:?}, want={:?}), diff_channels={diff_count}",
            max_info.0, max_info.1, max_info.2, max_info.3
        );
    }

    #[test]
    fn wide_column_tiled_rgb24_png_matches_single_threaded_resvg_pixels() {
        let svg = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg id="wide-0-svg" data-theme="light" viewBox="0 0 1200 400" width="1200" height="400" xmlns="http://www.w3.org/2000/svg">
<defs>
  <style>
    #wide-0-svg { --sc-paper: #f8fafc; --sc-ink: #0f172a; }
    #wide-0-svg .box { fill: #ffffff; stroke: #2563eb; }
  </style>
  <filter id="wide-0-shadow" x="-10%" y="-15%" width="120%" height="130%">
    <feDropShadow dx="0" dy="2" stdDeviation="2.5" flood-color="#000000" flood-opacity="0.16"/>
  </filter>
</defs>
<rect width="100%" height="100%" fill="var(--sc-paper)"/>
<rect x="40" y="30" width="1120" height="340" rx="12" fill="none" stroke="#64748b" stroke-width="1.5" stroke-dasharray="6,4"/>
<path d="M 100 200 L 1100 200" fill="none" stroke="#0f172a" stroke-width="2"/>
<path d="M 450 50 L 450 350" fill="none" stroke="#dc2626" stroke-width="2" stroke-dasharray="5,3"/>
<g transform="translate(80, 120)">
  <rect class="box" x="0" y="0" width="240" height="120" rx="8" stroke-width="2" filter="url(#wide-0-shadow)"/>
</g>
<g filter="url(#wide-0-shadow)">
  <rect class="box" x="480" y="120" width="240" height="120" rx="8" stroke-width="2"/>
  <rect class="box" x="880" y="120" width="220" height="120" rx="8" stroke-width="2"/>
</g>
<text x="600" y="185" fill="var(--sc-ink)" font-size="18" text-anchor="middle">Wide Column Seam Parity</text>
</svg>"##;

        let png_bytes = render_svg_to_png(svg, 1.0).unwrap();
        let decoded = Pixmap::decode_png(&png_bytes).expect("wide column RGB24 PNG must decode cleanly");
        assert_eq!(decoded.width(), 1200);
        assert_eq!(decoded.height(), 400);

        let (resolved_svg, vars, _) = preprocess_svg_for_usvg(svg);
        let mut opt = usvg::Options::default();
        load_targeted_fonts(opt.fontdb_mut(), &resolved_svg);
        let tree = usvg::Tree::from_str(&resolved_svg, &opt).unwrap();
        let mut ref_pix = Pixmap::new(1200, 400).unwrap();
        let bg = vars.get("--sc-paper").and_then(|v| parse_css_color(v)).unwrap();
        ref_pix.fill(bg);
        resvg::render(&tree, Transform::from_scale(1.0, 1.0), &mut ref_pix.as_mut());

        let mut max_diff = 0u8;
        for (got, want) in decoded.data().chunks_exact(4).zip(ref_pix.data().chunks_exact(4)) {
            for c in 0..3 {
                max_diff = max_diff.max(got[c].abs_diff(want[c]));
            }
        }
        assert!(max_diff <= 1, "Wide column RGB divergence: max_diff={max_diff}");
    }
}
