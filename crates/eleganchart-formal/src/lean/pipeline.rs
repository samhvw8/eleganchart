use std::collections::BTreeMap;

use eleganchart_core::RenderOptions;

use super::backends::{
    build_lemma_chart, build_proof_chart, build_report, render_flow, render_lean_html,
    render_lean_svg, LeanMeta, LeanMetaKind,
};
use super::ir::{
    span_contains_place, CompileOutput, Drawn, Facts, LeanView, Mark, MessageSeverity,
    RootDrawn, Verdict,
};
use super::passes::{
    analyze_proof_marks, analyze_trust, apply_lemma_view, attribute, budget_blocks,
    budget_lemmas, build_blocks, check_axioms, check_tree, contract, fold_siblings,
    inline_blocks, reduce_lemmas,
};

fn has_mark_in_block(block: &Drawn, mark: Mark) -> bool {
    if block.marks.contains(&mark) {
        return true;
    }
    block.into.iter().any(|child| has_mark_in_block(child, mark))
}

pub fn compile_lean(
    facts: &Facts,
    view: Option<&dyn LeanView>,
    tactics: bool,
    render_options: Option<&RenderOptions>,
) -> Result<CompileOutput, String> {
    let contracted = contract(facts)?;
    check_axioms(facts, &contracted)?;
    let initial_trust = analyze_trust(&contracted);

    let applied = apply_lemma_view(&contracted, &initial_trust, view)?;
    if applied.hidden_count > 0 {
        check_axioms(facts, &applied.graph)?;
    }
    let trust = if applied.hidden_count > 0 {
        analyze_trust(&applied.graph)
    } else {
        initial_trust.clone()
    };

    let reduced = reduce_lemmas(&applied.graph, &trust);
    check_axioms(facts, &reduced)?;
    let budgeted_lemmas = budget_lemmas(&reduced, &trust, None);

    let lemma_flow = build_lemma_chart(
        &budgeted_lemmas,
        &trust,
        facts,
        applied.hidden_count,
        view,
        &applied.labels,
        &applied.groups,
    );
    let lemmas_mmd = render_flow(&lemma_flow);

    let has_errors = facts.messages.iter().any(|m| {
        m.severity == MessageSeverity::Error && span_contains_place(facts.target_span, m.at)
    });
    let target_has_doubt = !trust.paths.is_empty()
        || trust
            .below
            .get(&facts.target)
            .map(|v| !v.is_empty())
            .unwrap_or(false);

    let mut tree = None;
    let mut all_blocks: Option<Vec<RootDrawn>> = None;
    let mut budgeted_proof = None;
    let mut proof_mmd: Option<String> = None;
    let mut proof_flow = None;
    let mut has_open_goals = false;
    let mut has_proof_findings = false;

    if let Some(ref script) = facts.script {
        if !script.roots.is_empty() && !script.steps.is_empty() {
            let attributed = attribute(script);
            check_tree(script, &attributed)?;
            let raw_blocks = build_blocks(&attributed);
            let (marked, unattributed_doubt) =
                analyze_proof_marks(&raw_blocks, script, &attributed, facts, &initial_trust);
            let inlined = inline_blocks(&marked, script);
            let folded = fold_siblings(&inlined, script);
            let budgeted = budget_blocks(&folded, None);

            has_open_goals = budgeted
                .roots
                .iter()
                .any(|r| has_mark_in_block(&r.block, Mark::Open));
            has_proof_findings = budgeted.roots.iter().any(|r| {
                has_mark_in_block(&r.block, Mark::Open)
                    || has_mark_in_block(&r.block, Mark::Sorry)
                    || has_mark_in_block(&r.block, Mark::Error)
                    || has_mark_in_block(&r.block, Mark::RestsOn)
            });

            let target_clean =
                !target_has_doubt && !has_errors && !has_open_goals && !has_proof_findings;
            let flow = build_proof_chart(
                &budgeted,
                script,
                facts,
                &contracted,
                target_clean,
                !unattributed_doubt,
                tactics,
                view,
            );
            let mmd = render_flow(&flow);

            tree = Some(attributed);
            all_blocks = Some(folded);
            budgeted_proof = Some(budgeted);
            proof_flow = Some(flow);
            proof_mmd = Some(mmd);
        }
    }

    let mut reasons: Vec<String> = Vec::new();
    if !trust.paths.is_empty() {
        reasons.push(format!(
            "{} unproven {}",
            trust.paths.len(),
            if trust.paths.len() == 1 {
                "path"
            } else {
                "paths"
            }
        ));
    }
    if has_open_goals {
        reasons.push("open goals".to_string());
    }
    if has_errors {
        reasons.push("failing steps".to_string());
    }
    if has_proof_findings && reasons.is_empty() {
        reasons.push("unproven proof steps".to_string());
    }

    let verdict = Verdict {
        clean: !target_has_doubt && !has_errors && !has_open_goals && !has_proof_findings,
        reasons,
    };

    let report = build_report(
        facts,
        &reduced,
        &budgeted_lemmas,
        &trust,
        &verdict,
        applied.hidden_count,
        facts.script.as_ref(),
        tree.as_ref(),
        all_blocks.as_deref(),
        budgeted_proof.as_ref(),
    );

    let exit = if verdict.clean { 0 } else { 1 };

    let mut files: BTreeMap<String, String> = BTreeMap::new();
    files.insert("report.md".to_string(), report.clone());
    files.insert("lemmas.mmd".to_string(), lemmas_mmd);

    let lemma_meta = LeanMeta {
        kind: LeanMetaKind::Lemmas,
        module: &facts.module,
        target: &facts.target,
        verdict: &verdict,
        axioms: &facts.axioms,
        hidden_by_view: applied.hidden_count,
        facts: Some(facts),
        graph: Some(&reduced),
        budgeted_lemmas: Some(&budgeted_lemmas),
        budgeted_proof: None,
        trust: Some(&trust),
    };
    files.insert(
        "lemmas.html".to_string(),
        render_lean_html(&lemma_flow, &lemma_meta, render_options)?,
    );
    files.insert(
        "lemmas.svg".to_string(),
        render_lean_svg(&lemma_flow, &lemma_meta, render_options)?,
    );

    if let (Some(p_mmd), Some(p_flow)) = (proof_mmd, proof_flow) {
        files.insert("proof.mmd".to_string(), p_mmd);
        let proof_meta = LeanMeta {
            kind: LeanMetaKind::Proof,
            module: &facts.module,
            target: &facts.target,
            verdict: &verdict,
            axioms: &facts.axioms,
            hidden_by_view: applied.hidden_count,
            facts: Some(facts),
            graph: Some(&contracted),
            budgeted_lemmas: None,
            budgeted_proof: budgeted_proof.as_ref(),
            trust: Some(&trust),
        };
        files.insert(
            "proof.html".to_string(),
            render_lean_html(&p_flow, &proof_meta, render_options)?,
        );
        files.insert(
            "proof.svg".to_string(),
            render_lean_svg(&p_flow, &proof_meta, render_options)?,
        );
    }

    let facts_json = serde_json::to_string_pretty(facts)
        .map_err(|e| format!("Failed serializing facts.json: {e}"))?;
    files.insert("facts.json".to_string(), facts_json);

    Ok(CompileOutput {
        report,
        files,
        exit,
    })
}
