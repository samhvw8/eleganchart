use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::tla::ir::{show, PrintedAs, Value, Vars};
use serde_json::Value as JsonValue;

#[derive(Debug, Clone, PartialEq)]
pub enum ExprVal {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<ExprVal>),
    Map(BTreeMap<String, ExprVal>),
}

impl ExprVal {
    pub fn from_tla(v: &Value) -> Self {
        match v {
            Value::Bool(b) => Self::Bool(*b),
            Value::Int(n) => Self::Int(*n),
            Value::String(s) | Value::Model(s) => Self::Str(s.clone()),
            Value::Interval { lo, hi } => Self::List((*lo..=*hi).map(Self::Int).collect()),
            Value::Set(ms) => Self::List(ms.iter().map(Self::from_tla).collect()),
            Value::Function { printed_as: PrintedAs::Tuple, values, .. } => {
                Self::List(values.iter().map(Self::from_tla).collect())
            }
            Value::Function { keys, values, .. } => Self::Map(
                keys.iter()
                    .zip(values)
                    .map(|(k, val)| {
                        let ks = match k {
                            Value::String(s) | Value::Model(s) => s.clone(),
                            Value::Int(n) => n.to_string(),
                            Value::Bool(b) => b.to_string(),
                            other => show(other),
                        };
                        (ks, Self::from_tla(val))
                    })
                    .collect(),
            ),
        }
    }

    pub fn from_json(v: &JsonValue) -> Self {
        match v {
            JsonValue::Null => Self::Null,
            JsonValue::Bool(b) => Self::Bool(*b),
            JsonValue::Number(n) => n.as_i64().map(Self::Int).or_else(|| n.as_f64().map(Self::Float)).unwrap_or(Self::Null),
            JsonValue::String(s) => Self::Str(s.clone()),
            JsonValue::Array(arr) => Self::List(arr.iter().map(Self::from_json).collect()),
            JsonValue::Object(obj) => Self::Map(obj.iter().map(|(k, val)| (k.clone(), Self::from_json(val))).collect()),
        }
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(b) => *b,
            Self::Int(n) => *n != 0,
            Self::Float(f) => *f != 0.0 && !f.is_nan(),
            Self::Str(s) => !s.is_empty(),
            Self::List(l) => !l.is_empty(),
            Self::Map(m) => !m.is_empty(),
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Int(n) => Some(*n as f64),
            Self::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn to_template_str(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Bool(b) => b.to_string(),
            Self::Int(n) => n.to_string(),
            Self::Float(f) if f.fract() == 0.0 && f.abs() < (i64::MAX as f64) => (*f as i64).to_string(),
            Self::Float(f) => f.to_string(),
            Self::Str(s) => s.clone(),
            Self::List(items) => format!("[{}]", items.iter().map(Self::to_template_str).collect::<Vec<_>>().join(", ")),
            Self::Map(map) => format!(
                "{{{}}}",
                map.iter().map(|(k, v)| format!("{k}: {}", v.to_template_str())).collect::<Vec<_>>().join(", ")
            ),
        }
    }

    pub fn to_key_str(&self) -> String {
        match self {
            Self::Null => "null".to_string(),
            Self::Float(f) => f.to_string(),
            other => other.to_template_str(),
        }
    }

    pub fn eq_val(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            (Self::Int(a), Self::Float(b)) => (*a as f64) == *b,
            (Self::Float(a), Self::Int(b)) => *a == (*b as f64),
            (Self::Str(a), Self::Str(b)) => a == b,
            (Self::List(a), Self::List(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.eq_val(y)),
            (Self::Map(a), Self::Map(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|bv| v.eq_val(bv))),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Int(i64),
    Float(f64),
    Str(String),
    LParen, RParen, LBracket, RBracket, Comma, Dot, Question, Colon, Arrow,
    Eq, Ne, Le, Ge, Lt, Gt, And, Or, Bang, Plus, Minus, Star, Slash, Percent,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let mut toks = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
        } else if b == b'"' || b == b'\'' {
            i += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < bytes.len() {
                let ch = src[i..].chars().next().unwrap();
                if ch as u32 == b as u32 {
                    i += 1;
                    closed = true;
                    break;
                } else if ch == '\\' {
                    i += 1;
                    let esc = src[i..].chars().next().ok_or("Unterminated escape in expression string.")?;
                    s.push(match esc { 'n' => '\n', 't' => '\t', 'r' => '\r', other => other });
                    i += esc.len_utf8();
                } else {
                    s.push(ch);
                    i += ch.len_utf8();
                }
            }
            if !closed {
                return Err("Unterminated string literal in expression.".to_string());
            }
            toks.push(Tok::Str(s));
        } else if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                toks.push(Tok::Float(src[start..i].parse().map_err(|_| format!("Invalid number {}", &src[start..i]))?));
            } else {
                toks.push(Tok::Int(src[start..i].parse().map_err(|_| format!("Invalid integer {}", &src[start..i]))?));
            }
        } else if b.is_ascii_alphabetic() || b == b'_' || b == b'$' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$') {
                i += 1;
            }
            toks.push(Tok::Ident(src[start..i].to_string()));
        } else if let Some(tok2) = bytes.get(i..i + 2).and_then(|two| match two {
            b"==" => Some(Tok::Eq), b"!=" => Some(Tok::Ne), b"<=" => Some(Tok::Le),
            b">=" => Some(Tok::Ge), b"&&" => Some(Tok::And), b"||" => Some(Tok::Or),
            b"=>" => Some(Tok::Arrow), _ => None,
        }) {
            toks.push(tok2);
            i += 2;
        } else {
            let single = match b {
                b'(' => Tok::LParen, b')' => Tok::RParen, b'[' => Tok::LBracket, b']' => Tok::RBracket,
                b',' => Tok::Comma, b'.' => Tok::Dot, b'?' => Tok::Question, b':' => Tok::Colon,
                b'<' => Tok::Lt, b'>' => Tok::Gt, b'!' => Tok::Bang, b'+' => Tok::Plus,
                b'-' => Tok::Minus, b'*' => Tok::Star, b'/' => Tok::Slash, b'%' => Tok::Percent,
                other => return Err(format!("Unexpected character '{}' in expression {:?}.", other as char, src)),
            };
            toks.push(single);
            i += 1;
        }
    }
    Ok(toks)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Or, And, Eq, Ne, In, Contains, StartsWith, EndsWith, Lt, Le, Gt, Ge, Add, Sub, Mul, Div, Mod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp { Not, Neg }

#[derive(Debug, Clone)]
pub enum Expr {
    Literal(ExprVal),
    Var(String),
    List(Vec<Expr>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    Member(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    MethodCall(Box<Expr>, String, Vec<Expr>),
    Lambda(Vec<String>, Box<Expr>),
}

impl Expr {
    pub fn references_placeholder(&self) -> bool {
        match self {
            Self::Var(name) => matches!(name.as_str(), "item" | "it" | "_" | "$"),
            Self::Literal(_) | Self::Lambda(_, _) => false,
            Self::List(items) | Self::Call(_, items) => items.iter().any(Self::references_placeholder),
            Self::Unary(_, inner) | Self::Member(inner, _) => inner.references_placeholder(),
            Self::Binary(_, l, r) | Self::Index(l, r) => l.references_placeholder() || r.references_placeholder(),
            Self::Ternary(c, t, f) => c.references_placeholder() || t.references_placeholder() || f.references_placeholder(),
            Self::MethodCall(r, _, args) => r.references_placeholder() || args.iter().any(Self::references_placeholder),
        }
    }
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    src: String,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> { self.toks.get(self.pos) }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += usize::from(t.is_some());
        t
    }

    fn eat(&mut self, expected: &Tok) -> bool {
        let hit = self.peek() == Some(expected);
        self.pos += usize::from(hit);
        hit
    }

    fn next_binop(&self) -> Option<(BinOp, u8)> {
        match self.peek()? {
            Tok::Or => Some((BinOp::Or, 1)),
            Tok::And => Some((BinOp::And, 2)),
            Tok::Eq => Some((BinOp::Eq, 3)),
            Tok::Ne => Some((BinOp::Ne, 3)),
            Tok::Ident(s) if s == "in" => Some((BinOp::In, 3)),
            Tok::Ident(s) if s == "contains" => Some((BinOp::Contains, 3)),
            Tok::Ident(s) if s == "startsWith" => Some((BinOp::StartsWith, 3)),
            Tok::Ident(s) if s == "endsWith" => Some((BinOp::EndsWith, 3)),
            Tok::Lt => Some((BinOp::Lt, 4)),
            Tok::Le => Some((BinOp::Le, 4)),
            Tok::Gt => Some((BinOp::Gt, 4)),
            Tok::Ge => Some((BinOp::Ge, 4)),
            Tok::Plus => Some((BinOp::Add, 5)),
            Tok::Minus => Some((BinOp::Sub, 5)),
            Tok::Star => Some((BinOp::Mul, 6)),
            Tok::Slash => Some((BinOp::Div, 6)),
            Tok::Percent => Some((BinOp::Mod, 6)),
            _ => None,
        }
    }

    fn parse_ternary(&mut self) -> Result<Expr, String> {
        let cond = self.parse_bin(1)?;
        if self.eat(&Tok::Question) {
            let then_e = self.parse_ternary()?;
            if !self.eat(&Tok::Colon) {
                return Err(format!("Expected ':' in ternary expression {:?}.", self.src));
            }
            return Ok(Expr::Ternary(Box::new(cond), Box::new(then_e), Box::new(self.parse_ternary()?)));
        }
        Ok(cond)
    }

    fn parse_bin(&mut self, min_prec: u8) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        while let Some((op, prec)) = self.next_binop().filter(|&(_, p)| p >= min_prec) {
            self.pos += 1;
            left = Expr::Binary(op, Box::new(left), Box::new(self.parse_bin(prec + 1)?));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.eat(&Tok::Bang) {
            return Ok(Expr::Unary(UnOp::Not, Box::new(self.parse_unary()?)));
        }
        if self.eat(&Tok::Minus) {
            return Ok(Expr::Unary(UnOp::Neg, Box::new(self.parse_unary()?)));
        }
        self.parse_postfix()
    }

    fn parse_comma_list(&mut self, end: Tok, what: &str) -> Result<Vec<Expr>, String> {
        let mut items = Vec::new();
        while !self.eat(&end) {
            items.push(self.parse_ternary()?);
            if !self.eat(&Tok::Comma) {
                if self.eat(&end) { break; }
                return Err(format!("Expected {what} in {:?}.", self.src));
            }
        }
        Ok(items)
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut base = self.parse_primary()?;
        loop {
            if self.eat(&Tok::Dot) {
                let Some(Tok::Ident(field)) = self.next() else {
                    return Err(format!("Expected field or method name after '.' in {:?}.", self.src));
                };
                base = if self.eat(&Tok::LParen) {
                    Expr::MethodCall(Box::new(base), field, self.parse_comma_list(Tok::RParen, "',' or ')' in call")?)
                } else {
                    Expr::Member(Box::new(base), field)
                };
            } else if self.eat(&Tok::LBracket) {
                let idx = self.parse_ternary()?;
                if !self.eat(&Tok::RBracket) {
                    return Err(format!("Expected ']' in index expression {:?}.", self.src));
                }
                base = Expr::Index(Box::new(base), Box::new(idx));
            } else {
                return Ok(base);
            }
        }
    }

    fn try_parse_lambda(&mut self) -> Result<Option<Expr>, String> {
        if let (Some(Tok::Ident(p)), Some(Tok::Arrow)) = (self.peek().cloned(), self.toks.get(self.pos + 1)) {
            self.pos += 2;
            return Ok(Some(Expr::Lambda(vec![p], Box::new(self.parse_ternary()?))));
        }
        if self.peek() == Some(&Tok::LParen) {
            let save = self.pos;
            self.pos += 1;
            let mut params = Vec::new();
            let mut ok = true;
            while !self.eat(&Tok::RParen) {
                if let Some(Tok::Ident(p)) = self.next() {
                    params.push(p);
                    if self.eat(&Tok::Comma) { continue; }
                    if self.eat(&Tok::RParen) { break; }
                }
                ok = false;
                break;
            }
            if ok && self.eat(&Tok::Arrow) {
                return Ok(Some(Expr::Lambda(params, Box::new(self.parse_ternary()?))));
            }
            self.pos = save;
        }
        Ok(None)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        if let Some(lam) = self.try_parse_lambda()? {
            return Ok(lam);
        }
        match self.next().ok_or_else(|| format!("Unexpected end of expression {:?}.", self.src))? {
            Tok::Int(n) => Ok(Expr::Literal(ExprVal::Int(n))),
            Tok::Float(f) => Ok(Expr::Literal(ExprVal::Float(f))),
            Tok::Str(s) => Ok(Expr::Literal(ExprVal::Str(s))),
            Tok::Ident(name) if self.eat(&Tok::LParen) => {
                Ok(Expr::Call(name, self.parse_comma_list(Tok::RParen, "',' or ')' in call")?))
            }
            Tok::Ident(name) => Ok(match name.as_str() {
                "true" | "TRUE" => Expr::Literal(ExprVal::Bool(true)),
                "false" | "FALSE" => Expr::Literal(ExprVal::Bool(false)),
                "null" => Expr::Literal(ExprVal::Null),
                _ => Expr::Var(name),
            }),
            Tok::LParen => {
                let inner = self.parse_ternary()?;
                if !self.eat(&Tok::RParen) {
                    return Err(format!("Expected ')' in expression {:?}.", self.src));
                }
                Ok(inner)
            }
            Tok::LBracket => Ok(Expr::List(self.parse_comma_list(Tok::RBracket, "']' in list literal")?)),
            other => Err(format!("Unexpected token {other:?} in expression {:?}.", self.src)),
        }
    }
}

pub fn parse_expr(src: &str) -> Result<Expr, String> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return Err("Empty expression.".to_string());
    }
    let mut parser = Parser { toks: tokenize(trimmed)?, pos: 0, src: trimmed.to_string() };
    let expr = parser.parse_ternary()?;
    if parser.pos != parser.toks.len() {
        return Err(format!("Unexpected trailing tokens in expression {trimmed:?}."));
    }
    Ok(expr)
}

pub struct EvalCtx<'a> {
    pub vars: Option<&'a Vars>,
    pub env: BTreeMap<String, ExprVal>,
    pub scopes: Vec<BTreeMap<String, ExprVal>>,
}

impl<'a> EvalCtx<'a> {
    pub fn from_vars(vars: &'a Vars) -> Self {
        Self { vars: Some(vars), env: BTreeMap::new(), scopes: Vec::new() }
    }
    pub fn empty() -> Self {
        Self { vars: None, env: BTreeMap::new(), scopes: Vec::new() }
    }
    pub fn with_meta(mut self, key: impl Into<String>, val: ExprVal) -> Self {
        self.env.insert(key.into(), val);
        self
    }
    pub fn lookup(&self, name: &str) -> Option<ExprVal> {
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.get(name) {
                return Some(v.clone());
            }
        }
        if let Some(v) = self.vars.and_then(|vs| vs.get(name)) {
            return Some(ExprVal::from_tla(v));
        }
        if let Some(v) = self.env.get(name) {
            return Some(v.clone());
        }
        if matches!(name, "state" | "vars") {
            let mut map: BTreeMap<String, ExprVal> = self.vars
                .map(|vs| vs.iter().map(|(k, v)| (k.to_string(), ExprVal::from_tla(v))).collect())
                .unwrap_or_default();
            map.extend(self.env.iter().map(|(k, v)| (k.clone(), v.clone())));
            return Some(ExprVal::Map(map));
        }
        None
    }
    pub fn has_direct_binding(&self, name: &str) -> bool {
        self.scopes.iter().any(|s| s.contains_key(name))
            || self.vars.is_some_and(|v| v.get(name).is_some())
            || self.env.contains_key(name)
            || matches!(name, "state" | "vars")
    }
}

pub fn vars_to_expr_map(vars: &Vars, extras: &[(&str, ExprVal)]) -> ExprVal {
    let mut map: BTreeMap<String, ExprVal> = vars.iter().map(|(k, v)| (k.to_string(), ExprVal::from_tla(v))).collect();
    for (k, v) in extras {
        map.insert((*k).to_string(), v.clone());
    }
    ExprVal::Map(map)
}

fn eval_len(val: &ExprVal) -> i64 {
    match val {
        ExprVal::Str(s) => s.chars().count() as i64,
        ExprVal::List(l) => l.len() as i64,
        ExprVal::Map(m) => m.len() as i64,
        _ => 0,
    }
}

fn eval_keys_or_values(val: ExprVal, want_keys: bool) -> Result<ExprVal, String> {
    match val {
        ExprVal::Map(m) => Ok(ExprVal::List(if want_keys {
            m.into_keys().map(ExprVal::Str).collect()
        } else {
            m.into_values().collect()
        })),
        ExprVal::List(l) => Ok(ExprVal::List(if want_keys {
            (0..l.len()).map(|i| ExprVal::Int(i as i64)).collect()
        } else {
            l
        })),
        ExprVal::Null => Ok(ExprVal::List(Vec::new())),
        _ => Err(format!("{}() expects a map or list.", if want_keys { "keys" } else { "values" })),
    }
}

fn eval_member(val: ExprVal, field: &str) -> ExprVal {
    if let ExprVal::Map(ref map) = val {
        if let Some(found) = map.get(field) {
            return found.clone();
        }
    }
    match field {
        "len" | "length" | "size" => ExprVal::Int(eval_len(&val)),
        "keys" => eval_keys_or_values(val, true).unwrap_or(ExprVal::Null),
        "values" => eval_keys_or_values(val, false).unwrap_or(ExprVal::Null),
        _ => ExprVal::Null,
    }
}

fn eval_index(val: ExprVal, idx: ExprVal) -> ExprVal {
    match (val, idx) {
        (ExprVal::Map(map), idx) => map.get(&idx.to_key_str()).cloned().unwrap_or(ExprVal::Null),
        (ExprVal::List(items), ExprVal::Int(i)) if i >= 0 => items.get(i as usize).cloned().unwrap_or(ExprVal::Null),
        (ExprVal::Str(s), ExprVal::Int(i)) if i >= 0 => {
            s.chars().nth(i as usize).map(|c| ExprVal::Str(c.to_string())).unwrap_or(ExprVal::Null)
        }
        _ => ExprVal::Null,
    }
}

fn eval_contains(haystack: &ExprVal, needle: &ExprVal) -> bool {
    match haystack {
        ExprVal::Str(s) => s.contains(&needle.to_key_str()),
        ExprVal::List(items) => items.iter().any(|x| x.eq_val(needle)),
        ExprVal::Map(map) => map.contains_key(&needle.to_key_str()),
        _ => false,
    }
}

fn eval_affix(a: &ExprVal, b: &ExprVal, starts: bool) -> bool {
    match (a, b) {
        (ExprVal::Str(s), ExprVal::Str(p)) => if starts { s.starts_with(p.as_str()) } else { s.ends_with(p.as_str()) },
        _ => false,
    }
}

fn eval_predicate_over_collection(
    col: ExprVal,
    pred_expr: Option<&Expr>,
    ctx: &mut EvalCtx<'_>,
    fn_name: &str,
) -> Result<Vec<bool>, String> {
    let entries: Vec<(Option<String>, ExprVal)> = match col {
        ExprVal::List(items) => items.into_iter().map(|v| (None, v)).collect(),
        ExprVal::Map(map) => map.into_iter().map(|(k, v)| (Some(k), v)).collect(),
        ExprVal::Null => Vec::new(),
        other => return Err(format!("{fn_name}() expects a list or map collection, got {}.", other.to_template_str())),
    };
    let mut out = Vec::with_capacity(entries.len());
    match pred_expr {
        None => out.extend(entries.into_iter().map(|(_, v)| v.is_truthy())),
        Some(Expr::Lambda(params, body)) => {
            for (k, v) in entries {
                let mut scope = BTreeMap::new();
                if params.len() >= 2 {
                    scope.insert(params[0].clone(), k.map(ExprVal::Str).unwrap_or(ExprVal::Null));
                    scope.insert(params[1].clone(), v);
                } else if let Some(p0) = params.first() {
                    scope.insert(p0.clone(), v);
                }
                ctx.scopes.push(scope);
                let res = eval_expr_with_ctx(body, ctx);
                ctx.scopes.pop();
                out.push(res?.is_truthy());
            }
        }
        Some(pe) if pe.references_placeholder() => {
            for (k, v) in entries {
                let mut scope = BTreeMap::from([
                    ("item".into(), v.clone()), ("it".into(), v.clone()), ("_".into(), v.clone()), ("$".into(), v),
                ]);
                if let Some(ks) = k {
                    scope.insert("key".into(), ExprVal::Str(ks));
                }
                ctx.scopes.push(scope);
                let res = eval_expr_with_ctx(pe, ctx);
                ctx.scopes.pop();
                out.push(res?.is_truthy());
            }
        }
        Some(target_expr) => {
            let target = eval_expr_with_ctx(target_expr, ctx)?;
            out.extend(entries.into_iter().map(|(_, v)| v.eq_val(&target)));
        }
    }
    Ok(out)
}

fn eval_call_or_method(
    name: &str,
    recv: Option<ExprVal>,
    args: &[Expr],
    ctx: &mut EvalCtx<'_>,
) -> Result<ExprVal, String> {
    let is_method = recv.is_some();
    let take_one = |r: Option<ExprVal>, ctx: &mut EvalCtx<'_>| -> Result<ExprVal, String> {
        match r {
            Some(v) if args.is_empty() => Ok(v),
            None if args.len() == 1 => eval_expr_with_ctx(&args[0], ctx),
            _ => Err(format!("{name}() takes 1 argument.")),
        }
    };
    let take_two = |r: Option<ExprVal>, ctx: &mut EvalCtx<'_>| -> Result<(ExprVal, ExprVal), String> {
        match r {
            Some(v) if args.len() == 1 => Ok((v, eval_expr_with_ctx(&args[0], ctx)?)),
            None if args.len() == 2 => Ok((eval_expr_with_ctx(&args[0], ctx)?, eval_expr_with_ctx(&args[1], ctx)?)),
            _ => Err(format!("{name}() takes 2 arguments.")),
        }
    };
    let take_1_or_2 = |r: Option<ExprVal>, ctx: &mut EvalCtx<'_>| -> Result<(ExprVal, Option<&Expr>), String> {
        match r {
            Some(v) if args.len() <= 1 => Ok((v, args.first())),
            None if matches!(args.len(), 1 | 2) => Ok((eval_expr_with_ctx(&args[0], ctx)?, args.get(1))),
            _ => Err(format!("{name}() takes 1 or 2 arguments.")),
        }
    };

    match name {
        "len" => Ok(ExprVal::Int(eval_len(&take_one(recv, ctx)?))),
        "length" | "size" if is_method => Ok(ExprVal::Int(eval_len(&take_one(recv, ctx)?))),
        "keys" => eval_keys_or_values(take_one(recv, ctx)?, true),
        "values" => eval_keys_or_values(take_one(recv, ctx)?, false),
        "has" | "contains" => {
            let (col, item) = take_two(recv, ctx)?;
            Ok(ExprVal::Bool(eval_contains(&col, &item)))
        }
        "startsWith" | "endsWith" => {
            let (a, b) = take_two(recv, ctx)?;
            Ok(ExprVal::Bool(eval_affix(&a, &b, name == "startsWith")))
        }
        "count" => {
            let (col, pred) = take_1_or_2(recv, ctx)?;
            if pred.is_none() {
                return Ok(ExprVal::Int(eval_len(&col)));
            }
            Ok(ExprVal::Int(eval_predicate_over_collection(col, pred, ctx, "count")?.into_iter().filter(|&x| x).count() as i64))
        }
        "any" | "all" => {
            let (col, pred) = take_1_or_2(recv, ctx)?;
            let hits = eval_predicate_over_collection(col, pred, ctx, name)?;
            Ok(ExprVal::Bool(if name == "any" { hits.into_iter().any(|x| x) } else { hits.into_iter().all(|x| x) }))
        }
        "str" if !is_method => Ok(ExprVal::Str(take_one(recv, ctx)?.to_template_str())),
        "join" => {
            let (col, sep_e) = take_1_or_2(recv, ctx)?;
            let sep = sep_e.map(|s| eval_expr_with_ctx(s, ctx)).transpose()?.map_or_else(|| ", ".into(), |v| v.to_template_str());
            Ok(ExprVal::Str(match col {
                ExprVal::List(items) => items.iter().map(ExprVal::to_template_str).collect::<Vec<_>>().join(&sep),
                ExprVal::Map(m) if !is_method => m.iter().map(|(k, v)| format!("{k}:{}", v.to_template_str())).collect::<Vec<_>>().join(&sep),
                other => other.to_template_str(),
            }))
        }
        "min" | "max" if !is_method => {
            if args.is_empty() {
                return Err(format!("{name}() takes at least 1 argument."));
            }
            let mut nums = Vec::new();
            for arg in args {
                match eval_expr_with_ctx(arg, ctx)? {
                    ExprVal::List(items) if args.len() == 1 => {
                        nums.extend(items.into_iter().filter_map(|it| it.as_f64().map(|f| (it, f))));
                    }
                    v => {
                        if let Some(f) = v.as_f64() { nums.push((v, f)); }
                    }
                }
            }
            let chosen = if name == "min" {
                nums.into_iter().min_by(|a, b| a.1.total_cmp(&b.1))
            } else {
                nums.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))
            };
            Ok(chosen.map(|(v, _)| v).unwrap_or(ExprVal::Null))
        }
        other if is_method => Err(format!("Unknown method .{other}() in expression.")),
        other => Err(format!("Unknown function {other}() in expression.")),
    }
}

fn eval_num_op(lv: ExprVal, rv: ExprVal, op: BinOp) -> Result<ExprVal, String> {
    let sym = match op { BinOp::Sub => '-', BinOp::Mul => '*', _ => '/' };
    match (lv, rv) {
        (ExprVal::Int(_), ExprVal::Int(0)) if op == BinOp::Div => Err("Division by zero in expression.".to_string()),
        (ExprVal::Int(a), ExprVal::Int(b)) => Ok(ExprVal::Int(match op {
            BinOp::Sub => a.saturating_sub(b),
            BinOp::Mul => a.saturating_mul(b),
            _ => a / b,
        })),
        (a, b) => match (a.as_f64(), b.as_f64()) {
            (Some(_), Some(fb)) if op == BinOp::Div && fb == 0.0 => Err("Division by zero in expression.".to_string()),
            (Some(fa), Some(fb)) => Ok(ExprVal::Float(match op { BinOp::Sub => fa - fb, BinOp::Mul => fa * fb, _ => fa / fb })),
            _ => Err(format!("Operator '{sym}' requires numbers.")),
        },
    }
}

pub fn eval_expr_with_ctx(expr: &Expr, ctx: &mut EvalCtx<'_>) -> Result<ExprVal, String> {
    match expr {
        Expr::Literal(v) => Ok(v.clone()),
        Expr::Var(name) => Ok(ctx.lookup(name).unwrap_or(ExprVal::Null)),
        Expr::List(items) => Ok(ExprVal::List(items.iter().map(|it| eval_expr_with_ctx(it, ctx)).collect::<Result<_, _>>()?)),
        Expr::Unary(UnOp::Not, inner) => Ok(ExprVal::Bool(!eval_expr_with_ctx(inner, ctx)?.is_truthy())),
        Expr::Unary(UnOp::Neg, inner) => match eval_expr_with_ctx(inner, ctx)? {
            ExprVal::Int(n) => Ok(ExprVal::Int(n.saturating_neg())),
            ExprVal::Float(f) => Ok(ExprVal::Float(-f)),
            _ => Err("Unary '-' requires a numeric value.".to_string()),
        },
        Expr::Binary(BinOp::And, l, r) => Ok(ExprVal::Bool(eval_expr_with_ctx(l, ctx)?.is_truthy() && eval_expr_with_ctx(r, ctx)?.is_truthy())),
        Expr::Binary(BinOp::Or, l, r) => Ok(ExprVal::Bool(eval_expr_with_ctx(l, ctx)?.is_truthy() || eval_expr_with_ctx(r, ctx)?.is_truthy())),
        Expr::Binary(op, left, right) => {
            let (lv, rv) = (eval_expr_with_ctx(left, ctx)?, eval_expr_with_ctx(right, ctx)?);
            match op {
                BinOp::Eq => Ok(ExprVal::Bool(lv.eq_val(&rv))),
                BinOp::Ne => Ok(ExprVal::Bool(!lv.eq_val(&rv))),
                BinOp::In => Ok(ExprVal::Bool(eval_contains(&rv, &lv))),
                BinOp::Contains => Ok(ExprVal::Bool(eval_contains(&lv, &rv))),
                BinOp::StartsWith => Ok(ExprVal::Bool(eval_affix(&lv, &rv, true))),
                BinOp::EndsWith => Ok(ExprVal::Bool(eval_affix(&lv, &rv, false))),
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    let ord = match (&lv, &rv) {
                        (ExprVal::Int(a), ExprVal::Int(b)) => Some(a.cmp(b)),
                        (ExprVal::Str(a), ExprVal::Str(b)) => Some(a.cmp(b)),
                        (ExprVal::Null, _) | (_, ExprVal::Null) => None,
                        _ => lv.as_f64().zip(rv.as_f64()).map(|(a, b)| a.total_cmp(&b)),
                    };
                    Ok(ExprVal::Bool(match (op, ord) {
                        (BinOp::Lt, Some(Ordering::Less)) | (BinOp::Gt, Some(Ordering::Greater)) => true,
                        (BinOp::Le, Some(o)) => o != Ordering::Greater,
                        (BinOp::Ge, Some(o)) => o != Ordering::Less,
                        _ => false,
                    }))
                }
                BinOp::Add => match (lv, rv) {
                    (ExprVal::Int(a), ExprVal::Int(b)) => Ok(ExprVal::Int(a.saturating_add(b))),
                    (ExprVal::Str(a), b) => Ok(ExprVal::Str(format!("{a}{}", b.to_template_str()))),
                    (a, ExprVal::Str(b)) => Ok(ExprVal::Str(format!("{}{b}", a.to_template_str()))),
                    (a, b) => a.as_f64().zip(b.as_f64()).map(|(x, y)| ExprVal::Float(x + y))
                        .ok_or_else(|| "Operator '+' requires numbers or strings.".to_string()),
                },
                BinOp::Sub | BinOp::Mul | BinOp::Div => eval_num_op(lv, rv, *op),
                BinOp::Mod => match (lv, rv) {
                    (ExprVal::Int(_), ExprVal::Int(0)) => Err("Modulo by zero in expression.".to_string()),
                    (ExprVal::Int(a), ExprVal::Int(b)) => Ok(ExprVal::Int(a % b)),
                    _ => Err("Operator '%' requires integers.".to_string()),
                },
                BinOp::And | BinOp::Or => unreachable!(),
            }
        }
        Expr::Ternary(c, t, f) => eval_expr_with_ctx(if eval_expr_with_ctx(c, ctx)?.is_truthy() { t } else { f }, ctx),
        Expr::Member(obj, field) => Ok(eval_member(eval_expr_with_ctx(obj, ctx)?, field)),
        Expr::Index(obj, idx) => Ok(eval_index(eval_expr_with_ctx(obj, ctx)?, eval_expr_with_ctx(idx, ctx)?)),
        Expr::Call(name, args) => eval_call_or_method(name, None, args, ctx),
        Expr::MethodCall(recv, method, args) => {
            let rv = eval_expr_with_ctx(recv, ctx)?;
            eval_call_or_method(method, Some(rv), args, ctx)
        }
        Expr::Lambda(_, _) => Err("Bare lambda cannot be evaluated outside a collection predicate.".to_string()),
    }
}

pub fn eval_expr(src: &str, ctx: &mut EvalCtx<'_>) -> Result<ExprVal, String> {
    eval_expr_with_ctx(&parse_expr(src)?, ctx)
}

fn find_closing_brace(s: &str, open_idx: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let (mut i, mut in_quote, mut depth) = (open_idx + 1, None::<u8>, 1usize);
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == b'\\' { i += 2; continue; }
            if b == q { in_quote = None; }
        } else if b == b'"' || b == b'\'' { in_quote = Some(b); }
        else if b == b'{' { depth += 1; }
        else if b == b'}' {
            depth -= 1;
            if depth == 0 { return Some(i); }
        }
        i += 1;
    }
    None
}

pub fn interpolate_template(template: &str, ctx: &mut EvalCtx<'_>) -> Result<String, String> {
    if !template.contains('{') {
        return Ok(template.to_string());
    }
    let mut out = String::with_capacity(template.len());
    let mut i = 0usize;
    while i < template.len() {
        if template.as_bytes()[i] == b'{' {
            if let Some(close) = find_closing_brace(template, i) {
                let inner = template[i + 1..close].trim();
                if inner.is_empty() {
                    out.push_str("{}");
                } else {
                    let parsed = parse_expr(inner)?;
                    if let Expr::Var(ref ident) = parsed {
                        if let Some(raw_val) = ctx.vars.and_then(|vs| vs.get(ident)) {
                            out.push_str(&super::value_to_template_str(raw_val));
                            i = close + 1;
                            continue;
                        }
                        if !ctx.has_direct_binding(ident) {
                            out.push_str(&template[i..=close]);
                            i = close + 1;
                            continue;
                        }
                    }
                    out.push_str(&eval_expr_with_ctx(&parsed, ctx)?.to_template_str());
                }
                i = close + 1;
                continue;
            }
        }
        let ch = template[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Ok(out)
}
