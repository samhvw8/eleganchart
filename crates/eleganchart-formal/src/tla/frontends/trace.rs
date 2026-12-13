use crate::tla::frontends::messages::{action_of, message_state, text_of};
use crate::tla::ir::{ec, Part, Trace, TraceEntry};

pub fn read_trace(messages: &[Part]) -> Result<Trace, String> {
    let mut seq: Vec<TraceEntry> = Vec::new();
    for part in messages {
        let Part::Message(m) = part else {
            continue;
        };
        if m.code == ec::TLC_STATE_PRINT3 {
            return Ok(Trace {
                loop_idx: seq.len().checked_sub(1),
                seq,
            });
        }
        if m.code == ec::TLC_BACK_TO_STATE {
            let text = text_of(m);
            if let Some(colon) = text.find(": Back to state: ") {
                let prefix = &text[..colon];
                if !prefix.is_empty() && prefix.bytes().all(|b| b.is_ascii_digit()) {
                    let one_based: usize = prefix.parse().unwrap_or(1);
                    let loop_idx = one_based.saturating_sub(1);
                    let vars = seq.get(loop_idx).and_then(|e| e.vars.clone());
                    seq.push(TraceEntry {
                        action: action_of(m).unwrap_or_default(),
                        vars,
                    });
                    return Ok(Trace {
                        seq,
                        loop_idx: Some(loop_idx),
                    });
                }
            }
        }
        if m.code == ec::TLC_STATE_PRINT2 {
            if let Some(action) = action_of(m) {
                seq.push(TraceEntry {
                    action,
                    vars: Some(message_state(m)?),
                });
                continue;
            }
        }
        if m.code == ec::TLC_INVARIANT_VIOLATED_INITIAL
            || m.code == ec::TLC_PROPERTY_VIOLATED_INITIAL
        {
            seq.push(TraceEntry {
                action: String::new(),
                vars: Some(message_state(m)?),
            });
        }
    }
    Ok(Trace {
        seq,
        loop_idx: None,
    })
}
