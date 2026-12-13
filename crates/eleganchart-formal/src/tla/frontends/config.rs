use crate::tla::frontends::value::is_name;
use crate::tla::ir::{CHECK_DEADLOCK, Config, ConfigSection};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Constant,
    Invariants,
    Properties,
    Constraints,
    ActionConstraints,
    CheckDeadlock,
    Init,
    Next,
    Spec,
    View,
    Symmetry,
    TypeField,
    TypeConstraint,
}

#[derive(Debug, Clone, Copy)]
struct SectionMeta {
    key: &'static str,
    field: Field,
    undefined_noun: Option<&'static str>,
}

fn lookup_section(word: &str) -> Option<SectionMeta> {
    match word {
        "CONSTANT" | "CONSTANTS" => Some(SectionMeta {
            key: "CONSTANT",
            field: Field::Constant,
            undefined_noun: None,
        }),
        CHECK_DEADLOCK => Some(SectionMeta {
            key: CHECK_DEADLOCK,
            field: Field::CheckDeadlock,
            undefined_noun: None,
        }),
        "INIT" => Some(SectionMeta {
            key: "INIT",
            field: Field::Init,
            undefined_noun: Some("initial predicate"),
        }),
        "NEXT" => Some(SectionMeta {
            key: "NEXT",
            field: Field::Next,
            undefined_noun: Some("next state action"),
        }),
        "SPECIFICATION" => Some(SectionMeta {
            key: "SPECIFICATION",
            field: Field::Spec,
            undefined_noun: Some("name"),
        }),
        "VIEW" => Some(SectionMeta {
            key: "VIEW",
            field: Field::View,
            undefined_noun: Some("view function"),
        }),
        "SYMMETRY" => Some(SectionMeta {
            key: "SYMMETRY",
            field: Field::Symmetry,
            undefined_noun: Some("symmetry function"),
        }),
        "TYPE" => Some(SectionMeta {
            key: "TYPE",
            field: Field::TypeField,
            undefined_noun: None,
        }),
        "TYPE_CONSTRAINT" => Some(SectionMeta {
            key: "TYPE_CONSTRAINT",
            field: Field::TypeConstraint,
            undefined_noun: None,
        }),
        "INVARIANT" | "INVARIANTS" => Some(SectionMeta {
            key: "INVARIANT",
            field: Field::Invariants,
            undefined_noun: Some("invariant"),
        }),
        "PROPERTY" | "PROPERTIES" => Some(SectionMeta {
            key: "PROPERTY",
            field: Field::Properties,
            undefined_noun: Some("property"),
        }),
        "CONSTRAINT" | "CONSTRAINTS" => Some(SectionMeta {
            key: "CONSTRAINT",
            field: Field::Constraints,
            undefined_noun: Some("constraint"),
        }),
        "ACTION_CONSTRAINT" | "ACTION_CONSTRAINTS" => Some(SectionMeta {
            key: "ACTION_CONSTRAINT",
            field: Field::ActionConstraints,
            undefined_noun: Some("action constraint"),
        }),
        _ => None,
    }
}

const CONFIG_HOLDS: &str =
    "A config can hold only names, numbers, strings, comments, and the symbols { } ( ) [ ] , = ! <-.";

fn shown(ch: char) -> String {
    let code = ch as u32;
    let hex = format!("U+{code:04X}");
    if code < 0x20 || code == 0x7f {
        hex
    } else if code < 0x7f {
        format!("\"{ch}\"")
    } else {
        format!("\"{ch}\" ({hex})")
    }
}

#[derive(Debug, Clone)]
struct Token {
    image: String,
    line: usize,
}

fn tokenize_config(file: &str, text: &str) -> Result<(Vec<Token>, usize), String> {
    let cannot = |line: usize, words: &str| {
        format!("The command cannot read the config {file} at line {line}. {words}")
    };
    if text.starts_with('\u{feff}') {
        return Err(cannot(
            1,
            "The file starts with a byte order mark. Save it as UTF-8 without one.",
        ));
    }
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut line = 1usize;
    let mut last = 1usize;
    let mut i = 0usize;

    let skip_to = |to: usize, i: &mut usize, line: &mut usize, last: &mut usize| {
        while *i < to {
            *last = *line;
            let b = bytes[*i];
            if b == b'\n' || (b == b'\r' && bytes.get(*i + 1).copied() != Some(b'\n')) {
                *line += 1;
            }
            *i += 1;
        }
    };

    while i < bytes.len() {
        let b = bytes[i];
        let start = line;
        if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
            skip_to(i + 1, &mut i, &mut line, &mut last);
        } else if text[i..].starts_with("\\*") {
            let end = text[i..]
                .find(['\n', '\r'])
                .map_or(bytes.len(), |off| i + off);
            skip_to(end, &mut i, &mut line, &mut last);
        } else if text[i..].starts_with("(*") {
            let mut depth = 0usize;
            loop {
                let next_open = text[i..].find("(*");
                let next_close = text[i..].find("*)");
                let (pos, is_open) = match (next_open, next_close) {
                    (Some(o), Some(c)) if o < c => (i + o, true),
                    (_, Some(c)) => (i + c, false),
                    _ => return Err(cannot(start, "A comment starts here and does not end.")),
                };
                depth = if is_open { depth + 1 } else { depth - 1 };
                skip_to(pos + 2, &mut i, &mut line, &mut last);
                if depth == 0 {
                    break;
                }
            }
        } else if b == b'"' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'"' {
                let ch = text[j..].chars().next().unwrap_or('\0');
                if ch == '\n' || ch == '\r' {
                    return Err(cannot(
                        start,
                        "A string starts here and does not end on its line. Write \\n for a line break in a string.",
                    ));
                }
                if ch == '\0' {
                    return Err(cannot(start, "A string has the character U+0000."));
                }
                if ch == '\\' {
                    if let Some(esc) = text[j + 1..].chars().next() {
                        if !matches!(esc, '"' | '\\' | 'n' | 't' | 'r' | 'f') {
                            return Err(cannot(
                                start,
                                &format!(
                                    "A string has a backslash before {}. A string can use only the escapes \\\" \\\\ \\n \\t \\r \\f.",
                                    shown(esc)
                                ),
                            ));
                        }
                        j += 1 + esc.len_utf8();
                        continue;
                    }
                }
                j += ch.len_utf8();
            }
            if j >= bytes.len() {
                return Err(cannot(start, "A string starts here and does not end."));
            }
            let image = text[i..=j].to_string();
            let end_idx = j + 1;
            tokens.push(Token { image, line });
            skip_to(end_idx, &mut i, &mut line, &mut last);
        } else if b.is_ascii_alphanumeric() || b == b'_' {
            let mut j = i + 1;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                j += 1;
            }
            let word = &text[i..j];
            if word.starts_with("WF_") || word.starts_with("SF_") {
                return Err(cannot(
                    start,
                    &format!(
                        "TLC reads {} at the start of a word as a TLA+ keyword, so it cannot read {word} as a name.",
                        &word[..3]
                    ),
                ));
            }
            if !word.bytes().any(|c| c.is_ascii_alphabetic()) && word != "_" {
                if word.bytes().any(|c| !c.is_ascii_digit()) {
                    let mut parts = Vec::new();
                    let mut p = 0;
                    let wb = word.as_bytes();
                    while p < wb.len() {
                        if wb[p] == b'_' {
                            parts.push("_".to_string());
                            p += 1;
                        } else {
                            let q = wb[p..]
                                .iter()
                                .position(|c| !c.is_ascii_digit())
                                .map_or(wb.len(), |off| p + off);
                            parts.push(word[p..q].to_string());
                            p = q;
                        }
                    }
                    return Err(cannot(
                        start,
                        &format!(
                            "TLC splits {word} into {}, because a name needs a letter.",
                            parts.join(" ")
                        ),
                    ));
                }
                if word.parse::<u64>().unwrap_or(u64::MAX) > 2_147_483_647 {
                    return Err(cannot(
                        start,
                        &format!("TLC cannot read a number above 2147483647, such as {word}."),
                    ));
                }
            }
            tokens.push(Token {
                image: word.to_string(),
                line,
            });
            skip_to(j, &mut i, &mut line, &mut last);
        } else if text[i..].starts_with("<-") {
            tokens.push(Token {
                image: "<-".to_string(),
                line,
            });
            skip_to(i + 2, &mut i, &mut line, &mut last);
        } else if ["[]", "]_", "==", "=<", "!!"]
            .iter()
            .find(|sym| text[i..].starts_with(*sym))
            .copied()
            .map(|sym| {
                cannot(
                    start,
                    &format!("TLC reads {sym} as one TLA+ symbol, and a config cannot hold it."),
                )
            })
            .map_or(Ok(()), Err)?
            == ()
            && b"{}()[],=!".contains(&b)
        {
            tokens.push(Token {
                image: (b as char).to_string(),
                line,
            });
            skip_to(i + 1, &mut i, &mut line, &mut last);
        } else {
            let ch = text[i..].chars().next().unwrap_or('\0');
            let where_str = if (ch as u32) > 0x7f {
                " outside a string"
            } else {
                ""
            };
            return Err(cannot(
                start,
                &format!(
                    "It cannot read the character {}{where_str}. {CONFIG_HOLDS}",
                    shown(ch)
                ),
            ));
        }
    }
    Ok((tokens, last))
}

struct ConfigParser<'a> {
    file: &'a str,
    tokens: &'a [Token],
    eof: Token,
    at: usize,
    deferred: Option<String>,
}

impl<'a> ConfigParser<'a> {
    fn refuse(&self, line: usize, words: &str) -> String {
        format!("TLC refuses the config {} at line {line}. {words}", self.file)
    }

    fn cannot(&self, line: usize, words: &str) -> String {
        format!(
            "The command cannot read the config {} at line {line}. {words}",
            self.file
        )
    }

    fn next_tok(&mut self) -> Token {
        let tok = self
            .tokens
            .get(self.at)
            .cloned()
            .unwrap_or_else(|| self.eof.clone());
        self.at += 1;
        tok
    }

    fn defer(&mut self, err: String) {
        if self.deferred.is_none() {
            self.deferred = Some(err);
        }
    }

    fn defined(&mut self, t: &Token, undefined_noun: Option<&str>) {
        if !is_name(&t.image) {
            let noun = undefined_noun.unwrap_or("name");
            let msg = self.refuse(
                t.line,
                &format!("The {noun} {} specified in the configuration file is not defined in the specification.", t.image),
            );
            self.defer(msg);
        }
    }

    fn check_name(&mut self, t: &Token, what: &str) {
        if lookup_section(&t.image).is_some() {
            let msg = self.cannot(
                t.line,
                &format!("TLC would read the keyword {} as {what}.", t.image),
            );
            self.defer(msg);
        } else if !is_name(&t.image) {
            let msg = self.cannot(
                t.line,
                &format!("TLC would read {} as {what}, and it is not a name.", t.image),
            );
            self.defer(msg);
        }
    }

    fn parse_value_tokens(&mut self, t: Token) -> Result<(), String> {
        if t.image.is_empty() {
            return Err(self.refuse(t.line, "It was expecting a value, but did not find it."));
        }
        if t.image == "{" {
            let mut cur = self.next_tok();
            if cur.image == "}" {
                return Ok(());
            }
            self.parse_value_tokens(cur)?;
            loop {
                cur = self.next_tok();
                if cur.image == "," {
                    let item = self.next_tok();
                    self.parse_value_tokens(item)?;
                } else {
                    break;
                }
            }
            if cur.image != "}" {
                return Err(self.refuse(cur.line, "It was expecting }, but did not find it."));
            }
        } else if lookup_section(&t.image).is_some() {
            let msg = self.cannot(
                t.line,
                &format!("TLC would read the keyword {} as a value.", t.image),
            );
            self.defer(msg);
        } else {
            let is_digits = !t.image.is_empty() && t.image.bytes().all(|b| b.is_ascii_digit());
            let is_str = t.image.starts_with('"') && t.image.ends_with('"') && t.image.len() >= 2;
            if !is_name(&t.image) && !is_digits && !is_str {
                let msg = self.cannot(
                    t.line,
                    &format!(
                        "TLC would read {} as a value. A value is a name, a number, a string, or a set in braces.",
                        t.image
                    ),
                );
                self.defer(msg);
            }
        }
        Ok(())
    }
}

pub fn read_config(file: &str, text: &str) -> Result<Config, String> {
    let (tokens, end_line) = tokenize_config(file, text)?;
    let mut p = ConfigParser {
        file,
        tokens: &tokens,
        eof: Token {
            image: String::new(),
            line: end_line,
        },
        at: 0,
        deferred: None,
    };

    let mut config = Config::default();
    let mut t = p.next_tok();
    while !t.image.is_empty() {
        let keyword = t.clone();
        let section = lookup_section(&keyword.image).ok_or_else(|| {
            p.refuse(
                keyword.line,
                "It was expecting a keyword, but did not find it.",
            )
        })?;
        let begin = p.at;
        match section.field {
            Field::Constant => {
                t = p.next_tok();
                while !t.image.is_empty() && lookup_section(&t.image).is_none() {
                    p.check_name(&t, "a constant name");
                    let mut cur = p.next_tok();
                    while cur.image == "!" {
                        let sub = p.next_tok();
                        p.check_name(&sub, "a constant name");
                        cur = p.next_tok();
                    }
                    if cur.image == "<-" {
                        cur = p.next_tok();
                        if cur.image == "[" {
                            cur = p.next_tok();
                            if cur.image.is_empty() {
                                return Err(p.refuse(cur.line, "Expected an identifier after <-[."));
                            }
                            p.check_name(&cur, "a module name");
                            cur = p.next_tok();
                            if cur.image != "]" {
                                return Err(
                                    p.refuse(cur.line, "It was expecting ], but did not find it.")
                                );
                            }
                            cur = p.next_tok();
                            if cur.image.is_empty() {
                                return Err(
                                    p.refuse(cur.line, "Expected an identifier after <-[mod].")
                                );
                            }
                        } else if cur.image.is_empty() {
                            return Err(p.refuse(cur.line, "Expected an identifier after <-."));
                        }
                        p.check_name(&cur, "the name after <-");
                    } else {
                        if cur.image == "(" {
                            let arg = p.next_tok();
                            p.parse_value_tokens(arg)?;
                            loop {
                                cur = p.next_tok();
                                if cur.image == "," {
                                    let arg = p.next_tok();
                                    p.parse_value_tokens(arg)?;
                                } else {
                                    break;
                                }
                            }
                            if cur.image != ")" {
                                return Err(p.refuse(
                                    keyword.line,
                                    "TLC gives no reason here. An operator's arguments are one or more values in ( ), with commas between them.",
                                ));
                            }
                            cur = p.next_tok();
                        }
                        if cur.image != "=" {
                            return Err(p.refuse(
                                cur.line,
                                "It was expecting = or <-, but did not find it.",
                            ));
                        }
                        cur = p.next_tok();
                        if cur.image == "[" {
                            cur = p.next_tok();
                            if cur.image.is_empty() {
                                return Err(p.refuse(cur.line, "Expected an identifier after =[."));
                            }
                            p.check_name(&cur, "a module name");
                            cur = p.next_tok();
                            if cur.image != "]" {
                                return Err(
                                    p.refuse(cur.line, "It was expecting ], but did not find it.")
                                );
                            }
                            cur = p.next_tok();
                        }
                        p.parse_value_tokens(cur)?;
                    }
                    t = p.next_tok();
                }
            }
            Field::Invariants
            | Field::Properties
            | Field::Constraints
            | Field::ActionConstraints => {
                t = p.next_tok();
                while !t.image.is_empty() && lookup_section(&t.image).is_none() {
                    match section.field {
                        Field::Invariants => config.invariants.push(t.image.clone()),
                        Field::Properties => config.properties.push(t.image.clone()),
                        Field::Constraints => config.constraints.push(t.image.clone()),
                        Field::ActionConstraints => config.action_constraints.push(t.image.clone()),
                        _ => {}
                    }
                    p.defined(&t, section.undefined_noun);
                    t = p.next_tok();
                }
            }
            _ => {
                let val_tok = p.next_tok();
                if val_tok.image.is_empty() {
                    return Err(p.refuse(
                        keyword.line,
                        &format!(
                            "The keyword {} was not followed by an identifier.",
                            keyword.image
                        ),
                    ));
                }
                if section.field == Field::CheckDeadlock
                    && val_tok.image != "TRUE"
                    && val_tok.image != "FALSE"
                {
                    return Err(p.refuse(
                        val_tok.line,
                        "It was expecting TRUE or FALSE, but did not find it.",
                    ));
                }
                let already_set = match section.field {
                    Field::CheckDeadlock => config.check_deadlock.is_some(),
                    Field::Init => config.init.is_some(),
                    Field::Next => config.next.is_some(),
                    Field::Spec => config.spec.is_some(),
                    Field::View => config.view.is_some(),
                    Field::Symmetry => config.symmetry.is_some(),
                    Field::TypeField => config.type_field.is_some(),
                    Field::TypeConstraint => config.type_constraint.is_some(),
                    _ => false,
                };
                if already_set {
                    return Err(p.refuse(
                        keyword.line,
                        &format!("The keyword {} appeared twice.", keyword.image),
                    ));
                }
                if section.field == Field::CheckDeadlock {
                    config.check_deadlock = Some(val_tok.image == "TRUE");
                } else {
                    match section.field {
                        Field::Init => config.init = Some(val_tok.image.clone()),
                        Field::Next => config.next = Some(val_tok.image.clone()),
                        Field::Spec => config.spec = Some(val_tok.image.clone()),
                        Field::View => config.view = Some(val_tok.image.clone()),
                        Field::Symmetry => config.symmetry = Some(val_tok.image.clone()),
                        Field::TypeField => config.type_field = Some(val_tok.image.clone()),
                        Field::TypeConstraint => {
                            config.type_constraint = Some(val_tok.image.clone())
                        }
                        _ => {}
                    }
                    if lookup_section(&val_tok.image).is_some() {
                        let msg = p.cannot(
                            val_tok.line,
                            &format!(
                                "TLC would read the keyword {} as the name after {}.",
                                val_tok.image, section.key
                            ),
                        );
                        p.defer(msg);
                    } else if section.undefined_noun.is_some() {
                        p.defined(&val_tok, section.undefined_noun);
                    }
                }
                t = p.next_tok();
            }
        }
        let end_idx = if t.image.is_empty() {
            tokens.len()
        } else {
            p.at.saturating_sub(1)
        };
        let images = tokens[begin..end_idx]
            .iter()
            .map(|tok| tok.image.clone())
            .collect();
        config.sections.push(ConfigSection {
            key: section.key.to_string(),
            tokens: images,
        });
    }

    if let Some(err) = p.deferred {
        return Err(err);
    }
    Ok(config)
}
