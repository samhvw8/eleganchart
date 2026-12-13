use crate::tla::ir::{PrintedAs, Value};

pub fn bracket_delta(b: u8) -> i32 {
    match b {
        b'<' | b'{' | b'[' | b'(' => 1,
        b'>' | b'}' | b']' | b')' => -1,
        _ => 0,
    }
}

fn punct_of(b: u8) -> Option<&'static str> {
    match b {
        b'<' => Some("<<"),
        b'>' => Some(">>"),
        b'|' => Some("|->"),
        b':' => Some(":>"),
        b'@' => Some("@@"),
        b'.' => Some(".."),
        _ => None,
    }
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

pub fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().all(is_word_byte)
        && s.bytes().any(|b| b.is_ascii_alphabetic())
}

pub fn is_int(s: &str) -> bool {
    let rest = s.strip_prefix('-').unwrap_or(s);
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
}

pub fn token_end(s: &str, i: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    if i >= bytes.len() {
        return None;
    }
    let b = bytes[i];
    if b == b'"' {
        let mut j = i + 1;
        while j < bytes.len() {
            let d = bytes[j];
            if d == b'"' {
                return Some(j + 1);
            }
            if d == b'\\' {
                j += 1;
                if j >= bytes.len() {
                    return None;
                }
                let next_ch = s[j..].chars().next()?;
                if matches!(next_ch, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
                    return None;
                }
                j += next_ch.len_utf8();
                continue;
            }
            let ch = s[j..].chars().next()?;
            j += ch.len_utf8();
        }
        return None;
    }
    if let Some(punct) = punct_of(b) {
        return s[i..].starts_with(punct).then_some(i + punct.len());
    }
    if bracket_delta(b) != 0 || b == b',' {
        return Some(i + 1);
    }
    if b == b'-' || b.is_ascii_digit() {
        let mut j = i + 1;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if b == b'-' && j == i + 1 {
            return None;
        }
        return Some(j);
    }
    if !is_word_byte(b) {
        return None;
    }
    let mut j = i + 1;
    while j < bytes.len() && is_word_byte(bytes[j]) {
        j += 1;
    }
    Some(j)
}

pub fn unreadable(text: &str, pos: usize) -> String {
    let snippet: String = text.get(pos..).unwrap_or("").chars().take(20).collect();
    format!("cannot read TLA+ value at \"{snippet}\"")
}

struct Parser<'a> {
    text: &'a str,
    tokens: Vec<&'a str>,
    starts: Vec<usize>,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn fail(&self) -> String {
        let idx = self.pos.saturating_sub(1);
        let at = if self.pos < self.starts.len() {
            self.starts[idx]
        } else {
            self.text.len()
        };
        unreadable(self.text, at)
    }

    fn peek(&self) -> Option<&'a str> {
        self.tokens.get(self.pos).copied()
    }

    fn next(&mut self) -> Result<&'a str, String> {
        if self.pos < self.tokens.len() {
            let tok = self.tokens[self.pos];
            self.pos += 1;
            Ok(tok)
        } else {
            Err(self.fail())
        }
    }

    fn eat(&mut self, expected: &str) -> Result<(), String> {
        if self.next()? != expected {
            return Err(self.fail());
        }
        Ok(())
    }

    fn parse_items<T, F>(&mut self, close: &str, mut item: F) -> Result<Vec<T>, String>
    where
        F: FnMut(&mut Self) -> Result<T, String>,
    {
        let mut out = Vec::new();
        if self.peek() == Some(close) {
            self.pos += 1;
            return Ok(out);
        }
        loop {
            out.push(item(self)?);
            let t = self.next()?;
            if t == close {
                return Ok(out);
            }
            if t != "," {
                return Err(self.fail());
            }
        }
    }

    fn parse_string_token(&self, tok: &str) -> Result<String, String> {
        let inner = &tok[1..tok.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            let esc = chars.next().ok_or_else(|| self.fail())?;
            match esc {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'f' => out.push('\x0c'),
                _ => return Err(self.fail()),
            }
        }
        Ok(out)
    }

    fn parse_value(&mut self) -> Result<Value, String> {
        let t = self.next()?;
        match t {
            "TRUE" => return Ok(Value::Bool(true)),
            "FALSE" => return Ok(Value::Bool(false)),
            "{" => {
                let members = self.parse_items("}", |p| p.parse_value())?;
                return Ok(Value::Set(members));
            }
            "<<" => {
                let values = self.parse_items(">>", |p| p.parse_value())?;
                let keys = (1..=values.len()).map(|k| Value::Int(k as i64)).collect();
                return Ok(Value::Function {
                    printed_as: PrintedAs::Tuple,
                    keys,
                    values,
                });
            }
            "[" => {
                let mut keys = Vec::new();
                let mut values = Vec::new();
                self.parse_items("]", |p| {
                    let name = p.next()?;
                    if !is_name(name) {
                        return Err(p.fail());
                    }
                    p.eat("|->")?;
                    keys.push(Value::String(name.to_string()));
                    values.push(p.parse_value()?);
                    Ok(())
                })?;
                return Ok(Value::Function {
                    printed_as: PrintedAs::Record,
                    keys,
                    values,
                });
            }
            "(" => {
                let mut keys = Vec::new();
                let mut values = Vec::new();
                loop {
                    keys.push(self.parse_value()?);
                    self.eat(":>")?;
                    values.push(self.parse_value()?);
                    if self.next()? != "@@" {
                        break;
                    }
                }
                if self.tokens.get(self.pos.saturating_sub(1)).copied() != Some(")") {
                    return Err(self.fail());
                }
                return Ok(Value::Function {
                    printed_as: PrintedAs::Pairs,
                    keys,
                    values,
                });
            }
            _ => {}
        }
        if t.starts_with('"') {
            return Ok(Value::String(self.parse_string_token(t)?));
        }
        if is_int(t) {
            let n: i64 = t.parse().map_err(|_| self.fail())?;
            if self.peek() != Some("..") {
                return Ok(Value::Int(n));
            }
            self.pos += 1;
            let hi_tok = self.next()?;
            if !is_int(hi_tok) {
                return Err(self.fail());
            }
            let hi: i64 = hi_tok.parse().map_err(|_| self.fail())?;
            return Ok(Value::Interval { lo: n, hi });
        }
        if is_name(t) {
            return Ok(Value::Model(t.to_string()));
        }
        Err(self.fail())
    }
}

pub fn parse_value(text: &str) -> Result<Value, String> {
    let mut tokens = Vec::new();
    let mut starts = Vec::new();
    let mut pos = 0;
    while pos < text.len() {
        let rest = &text[pos..];
        let Some(ch) = rest.chars().next() else {
            break;
        };
        if ch.is_whitespace() {
            pos += ch.len_utf8();
            continue;
        }
        let end = token_end(text, pos).ok_or_else(|| unreadable(text, pos))?;
        tokens.push(&text[pos..end]);
        starts.push(pos);
        pos = end;
    }
    let mut parser = Parser {
        text,
        tokens,
        starts,
        pos: 0,
    };
    let out = parser.parse_value()?;
    if parser.pos < parser.tokens.len() {
        parser.pos += 1;
        return Err(parser.fail());
    }
    Ok(out)
}
