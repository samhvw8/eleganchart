use serde_json::Value;

use super::ir::{
    Decl, DeclKind, Event, Facts, Goal, GoalClosedBy, GoalFinal, Hyp, Message, MessageSeverity,
    Outside, Place, Root, RootWhere, Script, SorryUse, Span, Step, FORMAT_VERSION,
};

fn fail<T>(where_path: &str, expected: &str) -> Result<T, String> {
    Err(format!(
        "Invalid facts JSON at {where_path}: expected {expected}."
    ))
}

fn as_obj<'a>(
    v: &'a Value,
    where_path: &str,
) -> Result<&'a serde_json::Map<String, Value>, String> {
    v.as_object()
        .ok_or_else(|| format!("Invalid facts JSON at {where_path}: expected an object."))
}

fn field<'a>(
    obj: &'a serde_json::Map<String, Value>,
    key: &str,
) -> &'a Value {
    obj.get(key).unwrap_or(&Value::Null)
}

fn as_str<'a>(v: &'a Value, where_path: &str) -> Result<&'a str, String> {
    v.as_str()
        .ok_or_else(|| format!("Invalid facts JSON at {where_path}: expected a string."))
}

fn opt_str(v: &Value, where_path: &str) -> Result<Option<String>, String> {
    if v.is_null() {
        Ok(None)
    } else {
        Ok(Some(as_str(v, where_path)?.to_string()))
    }
}

fn as_bool(v: &Value, where_path: &str) -> Result<bool, String> {
    v.as_bool()
        .ok_or_else(|| format!("Invalid facts JSON at {where_path}: expected a boolean."))
}

fn as_int(v: &Value, where_path: &str) -> Result<i64, String> {
    if let Some(n) = v.as_i64() {
        return Ok(n);
    }
    if let Some(n) = v.as_u64() {
        if let Ok(i) = i64::try_from(n) {
            return Ok(i);
        }
    }
    if let Some(f) = v.as_f64() {
        if f.is_finite() && f.fract() == 0.0 && f >= (i64::MIN as f64) && f <= (i64::MAX as f64) {
            return Ok(f as i64);
        }
    }
    fail(where_path, "an integer")
}

fn opt_int(v: &Value, where_path: &str) -> Result<Option<i64>, String> {
    if v.is_null() {
        Ok(None)
    } else {
        Ok(Some(as_int(v, where_path)?))
    }
}

fn as_arr<'a>(v: &'a Value, where_path: &str) -> Result<&'a Vec<Value>, String> {
    v.as_array()
        .ok_or_else(|| format!("Invalid facts JSON at {where_path}: expected an array."))
}

fn str_arr(v: &Value, where_path: &str) -> Result<Vec<String>, String> {
    let items = as_arr(v, where_path)?;
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        out.push(as_str(item, &format!("{where_path}[{i}]"))?.to_string());
    }
    Ok(out)
}

fn int_arr(v: &Value, where_path: &str) -> Result<Vec<i64>, String> {
    let items = as_arr(v, where_path)?;
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        out.push(as_int(item, &format!("{where_path}[{i}]"))?);
    }
    Ok(out)
}

fn usize_arr(v: &Value, where_path: &str) -> Result<Vec<usize>, String> {
    let items = as_arr(v, where_path)?;
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let n = as_int(item, &format!("{where_path}[{i}]"))?;
        let idx = usize::try_from(n)
            .map_err(|_| format!("Invalid facts JSON at {where_path}[{i}]: expected a non-negative integer."))?;
        out.push(idx);
    }
    Ok(out)
}

fn decl_kind(v: &Value, where_path: &str) -> Result<DeclKind, String> {
    let s = as_str(v, where_path)?;
    DeclKind::from_str_checked(s).ok_or_else(|| {
        format!(
            "Invalid facts JSON at {where_path}: expected one of theorem, axiom, def, opaque, inductive, constructor, recursor, quot."
        )
    })
}

fn parse_place(v: &Value, where_path: &str) -> Result<Place, String> {
    let o = as_obj(v, where_path)?;
    Ok(Place {
        line: as_int(field(o, "line"), &format!("{where_path}.line"))?,
        column: as_int(field(o, "column"), &format!("{where_path}.column"))?,
    })
}

fn opt_place(v: &Value, where_path: &str) -> Result<Option<Place>, String> {
    if v.is_null() {
        Ok(None)
    } else {
        Ok(Some(parse_place(v, where_path)?))
    }
}

fn parse_span(v: &Value, where_path: &str) -> Result<Span, String> {
    let o = as_obj(v, where_path)?;
    Ok(Span {
        line: as_int(field(o, "line"), &format!("{where_path}.line"))?,
        column: as_int(field(o, "column"), &format!("{where_path}.column"))?,
        end_line: as_int(field(o, "endLine"), &format!("{where_path}.endLine"))?,
        end_column: as_int(field(o, "endColumn"), &format!("{where_path}.endColumn"))?,
    })
}

fn parse_sorry_use(v: &Value, where_path: &str) -> Result<SorryUse, String> {
    let o = as_obj(v, where_path)?;
    Ok(SorryUse {
        synthetic: as_bool(field(o, "synthetic"), &format!("{where_path}.synthetic"))?,
        at: opt_place(field(o, "at"), &format!("{where_path}.at"))?,
        owner: opt_str(field(o, "in"), &format!("{where_path}.in"))?,
    })
}

fn parse_decl(v: &Value, where_path: &str) -> Result<Decl, String> {
    let o = as_obj(v, where_path)?;
    let sorries_raw = as_arr(field(o, "sorries"), &format!("{where_path}.sorries"))?;
    let mut sorries = Vec::with_capacity(sorries_raw.len());
    for (i, item) in sorries_raw.iter().enumerate() {
        sorries.push(parse_sorry_use(item, &format!("{where_path}.sorries[{i}]"))?);
    }
    Ok(Decl {
        name: as_str(field(o, "name"), &format!("{where_path}.name"))?.to_string(),
        user_name: as_str(field(o, "userName"), &format!("{where_path}.userName"))?.to_string(),
        kind: decl_kind(field(o, "kind"), &format!("{where_path}.kind"))?,
        visible: as_bool(field(o, "visible"), &format!("{where_path}.visible"))?,
        is_user_def: as_bool(field(o, "isUserDef"), &format!("{where_path}.isUserDef"))?,
        module: as_str(field(o, "module"), &format!("{where_path}.module"))?.to_string(),
        line: opt_int(field(o, "line"), &format!("{where_path}.line"))?,
        doc: opt_str(field(o, "doc"), &format!("{where_path}.doc"))?,
        statement: as_str(field(o, "statement"), &format!("{where_path}.statement"))?.to_string(),
        group: str_arr(field(o, "group"), &format!("{where_path}.group"))?,
        uses: str_arr(field(o, "uses"), &format!("{where_path}.uses"))?,
        sorries,
    })
}

fn parse_outside(v: &Value, where_path: &str) -> Result<Outside, String> {
    let o = as_obj(v, where_path)?;
    Ok(Outside {
        name: as_str(field(o, "name"), &format!("{where_path}.name"))?.to_string(),
        kind: decl_kind(field(o, "kind"), &format!("{where_path}.kind"))?,
        home: as_str(field(o, "home"), &format!("{where_path}.home"))?.to_string(),
        axioms: str_arr(field(o, "axioms"), &format!("{where_path}.axioms"))?,
    })
}

fn parse_hyp(v: &Value, where_path: &str) -> Result<Hyp, String> {
    let o = as_obj(v, where_path)?;
    Ok(Hyp {
        name: as_str(field(o, "name"), &format!("{where_path}.name"))?.to_string(),
        ty: as_str(field(o, "type"), &format!("{where_path}.type"))?.to_string(),
        value: opt_str(field(o, "value"), &format!("{where_path}.value"))?,
    })
}

fn parse_goal_final(v: &Value, where_path: &str) -> Result<GoalFinal, String> {
    match as_str(v, where_path)? {
        "assigned" => Ok(GoalFinal::Assigned),
        "open" => Ok(GoalFinal::Open),
        "gone" => Ok(GoalFinal::Gone),
        _ => fail(where_path, "assigned, open, or gone"),
    }
}

fn parse_goal_closed_by(v: &Value, where_path: &str) -> Result<Option<GoalClosedBy>, String> {
    if v.is_null() {
        return Ok(None);
    }
    match as_str(v, where_path)? {
        "proof" => Ok(Some(GoalClosedBy::Proof)),
        "sorry" => Ok(Some(GoalClosedBy::Sorry)),
        "error" => Ok(Some(GoalClosedBy::Error)),
        _ => fail(where_path, "proof, sorry, error, or null"),
    }
}

fn parse_goal(v: &Value, where_path: &str) -> Result<Goal, String> {
    let o = as_obj(v, where_path)?;
    Ok(Goal {
        id: as_int(field(o, "id"), &format!("{where_path}.id"))?,
        tag: opt_str(field(o, "tag"), &format!("{where_path}.tag"))?,
        hyps: usize_arr(field(o, "hyps"), &format!("{where_path}.hyps"))?,
        target: as_str(field(o, "target"), &format!("{where_path}.target"))?.to_string(),
        final_state: parse_goal_final(field(o, "final"), &format!("{where_path}.final"))?,
        closed_by: parse_goal_closed_by(field(o, "closedBy"), &format!("{where_path}.closedBy"))?,
    })
}

fn parse_step(v: &Value, where_path: &str) -> Result<Step, String> {
    let o = as_obj(v, where_path)?;
    Ok(Step {
        id: as_int(field(o, "id"), &format!("{where_path}.id"))?,
        kind: as_str(field(o, "kind"), &format!("{where_path}.kind"))?.to_string(),
        text: as_str(field(o, "text"), &format!("{where_path}.text"))?.to_string(),
        span: parse_span(field(o, "span"), &format!("{where_path}.span"))?,
        names: str_arr(field(o, "names"), &format!("{where_path}.names"))?,
    })
}

fn parse_reach_entry(v: &Value, where_path: &str) -> Result<(i64, Vec<i64>), String> {
    let pair = as_arr(v, where_path)?;
    if pair.len() != 2 {
        return fail(where_path, "a [goalId, goalId[]] pair");
    }
    Ok((
        as_int(&pair[0], &format!("{where_path}[0]"))?,
        int_arr(&pair[1], &format!("{where_path}[1]"))?,
    ))
}

fn parse_event(v: &Value, where_path: &str) -> Result<Event, String> {
    let o = as_obj(v, where_path)?;
    let reach_raw = as_arr(field(o, "reach"), &format!("{where_path}.reach"))?;
    let mut reach = Vec::with_capacity(reach_raw.len());
    for (i, item) in reach_raw.iter().enumerate() {
        reach.push(parse_reach_entry(item, &format!("{where_path}.reach[{i}]"))?);
    }
    let children_raw = as_arr(field(o, "children"), &format!("{where_path}.children"))?;
    let mut children = Vec::with_capacity(children_raw.len());
    for (i, item) in children_raw.iter().enumerate() {
        children.push(parse_event(item, &format!("{where_path}.children[{i}]"))?);
    }
    Ok(Event {
        step: as_int(field(o, "step"), &format!("{where_path}.step"))?,
        before: int_arr(field(o, "before"), &format!("{where_path}.before"))?,
        after: int_arr(field(o, "after"), &format!("{where_path}.after"))?,
        assigned: int_arr(field(o, "assigned"), &format!("{where_path}.assigned"))?,
        declared: int_arr(field(o, "declared"), &format!("{where_path}.declared"))?,
        reach,
        children,
    })
}

fn parse_root(v: &Value, where_path: &str) -> Result<Root, String> {
    let o = as_obj(v, where_path)?;
    let location = match as_str(field(o, "where"), &format!("{where_path}.where"))? {
        "body" => RootWhere::Body,
        "term" => RootWhere::Term,
        "termination" => RootWhere::Termination,
        _ => return fail(&format!("{where_path}.where"), "body, term, or termination"),
    };
    Ok(Root {
        goal: as_int(field(o, "goal"), &format!("{where_path}.goal"))?,
        location,
    })
}

fn parse_script(v: &Value, where_path: &str) -> Result<Script, String> {
    let o = as_obj(v, where_path)?;
    let partial_val = field(o, "partial");
    let partial = if partial_val.is_null() {
        false
    } else {
        as_bool(partial_val, &format!("{where_path}.partial"))?
    };

    let roots_raw = as_arr(field(o, "roots"), &format!("{where_path}.roots"))?;
    let mut roots = Vec::with_capacity(roots_raw.len());
    for (i, item) in roots_raw.iter().enumerate() {
        roots.push(parse_root(item, &format!("{where_path}.roots[{i}]"))?);
    }

    let goals_raw = as_arr(field(o, "goals"), &format!("{where_path}.goals"))?;
    let mut goals = Vec::with_capacity(goals_raw.len());
    for (i, item) in goals_raw.iter().enumerate() {
        goals.push(parse_goal(item, &format!("{where_path}.goals[{i}]"))?);
    }

    let hyps_raw = as_arr(field(o, "hyps"), &format!("{where_path}.hyps"))?;
    let mut hyps = Vec::with_capacity(hyps_raw.len());
    for (i, item) in hyps_raw.iter().enumerate() {
        hyps.push(parse_hyp(item, &format!("{where_path}.hyps[{i}]"))?);
    }

    let steps_raw = as_arr(field(o, "steps"), &format!("{where_path}.steps"))?;
    let mut steps = Vec::with_capacity(steps_raw.len());
    for (i, item) in steps_raw.iter().enumerate() {
        steps.push(parse_step(item, &format!("{where_path}.steps[{i}]"))?);
    }

    let events_raw = as_arr(field(o, "events"), &format!("{where_path}.events"))?;
    let mut events = Vec::with_capacity(events_raw.len());
    for (i, item) in events_raw.iter().enumerate() {
        events.push(parse_event(item, &format!("{where_path}.events[{i}]"))?);
    }

    Ok(Script {
        body_text: as_str(field(o, "bodyText"), &format!("{where_path}.bodyText"))?.to_string(),
        roots,
        goals,
        hyps,
        steps,
        events,
        partial,
    })
}

fn parse_message(v: &Value, where_path: &str) -> Result<Message, String> {
    let o = as_obj(v, where_path)?;
    let severity = match as_str(field(o, "severity"), &format!("{where_path}.severity"))? {
        "error" => MessageSeverity::Error,
        "warning" => MessageSeverity::Warning,
        _ => return fail(&format!("{where_path}.severity"), "error or warning"),
    };
    Ok(Message {
        severity,
        at: parse_place(field(o, "at"), &format!("{where_path}.at"))?,
        text: as_str(field(o, "text"), &format!("{where_path}.text"))?.to_string(),
    })
}

pub fn read_facts(raw: &Value) -> Result<Facts, String> {
    let o = as_obj(raw, "root")?;
    let fmt = as_int(field(o, "format"), "format")?;
    if fmt != FORMAT_VERSION {
        return fail("format", &format!("{FORMAT_VERSION}"));
    }

    let decls_raw = as_arr(field(o, "decls"), "decls")?;
    let mut decls = Vec::with_capacity(decls_raw.len());
    for (i, item) in decls_raw.iter().enumerate() {
        decls.push(parse_decl(item, &format!("decls[{i}]"))?);
    }

    let outside_raw = as_arr(field(o, "outside"), "outside")?;
    let mut outside = Vec::with_capacity(outside_raw.len());
    for (i, item) in outside_raw.iter().enumerate() {
        outside.push(parse_outside(item, &format!("outside[{i}]"))?);
    }

    let script_val = field(o, "script");
    let script = if script_val.is_null() {
        None
    } else {
        Some(parse_script(script_val, "script")?)
    };

    let msgs_raw = as_arr(field(o, "messages"), "messages")?;
    let mut messages = Vec::with_capacity(msgs_raw.len());
    for (i, item) in msgs_raw.iter().enumerate() {
        messages.push(parse_message(item, &format!("messages[{i}]"))?);
    }

    Ok(Facts {
        format: FORMAT_VERSION,
        lean: as_str(field(o, "lean"), "lean")?.to_string(),
        file: as_str(field(o, "file"), "file")?.to_string(),
        module: as_str(field(o, "module"), "module")?.to_string(),
        package: opt_str(field(o, "package"), "package")?,
        target: as_str(field(o, "target"), "target")?.to_string(),
        target_span: parse_span(field(o, "targetSpan"), "targetSpan")?,
        axioms: str_arr(field(o, "axioms"), "axioms")?,
        decls,
        outside,
        script,
        messages,
    })
}

pub fn parse_facts(text: &str) -> Result<Facts, String> {
    let parsed: Value =
        serde_json::from_str(text).map_err(|e| format!("Cannot parse facts JSON: {e}"))?;
    read_facts(&parsed)
}
