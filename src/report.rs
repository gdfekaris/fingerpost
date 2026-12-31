//! Renders a run, or two runs side by side, as Markdown. Counts are always
//! shown with their totals.

use crate::answer::AnswerStatus;
use crate::questions::Expected;
use crate::route::RouteStatus;
use crate::run::{QuestionResult, RunRecord};

/// The report for one run.
pub fn render_report(run: &RunRecord) -> String {
    let totals = &run.totals;
    let mut out = String::new();

    out.push_str(&format!("# Fingerpost run: {}\n\n", run.label));
    out.push_str(&format!("{}\n\n", describe(run)));

    out.push_str(&format!(
        "Routing: {}/{}\n",
        totals.route_hit, totals.questions
    ));
    out.push_str(&format!(
        "Answers: {}/{} checked · {} unchecked · {} not applicable\n",
        totals.answer_pass, totals.answer_checked, totals.answer_unchecked, totals.answer_skipped
    ));
    let answer_errors = run
        .results
        .iter()
        .filter(|result| result.answer.status == AnswerStatus::Error)
        .count();
    if totals.route_error + answer_errors > 0 {
        out.push_str(&format!(
            "Errors: {} routing · {} answer\n",
            totals.route_error, answer_errors
        ));
    }

    out.push_str("\n| ID | Question | Expected page | Routed to | Routing | Answer |\n");
    out.push_str("|---|---|---|---|---|---|\n");
    for result in &run.results {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            cell(&result.id),
            cell(&result.ask),
            cell(&expected_pages(&result.page)),
            cell(&routed_to(result)),
            result.route.status.as_str(),
            result.answer.status.as_str(),
        ));
    }

    out.push_str("\n## Misses\n\n");
    let misses = misses(&run.results);
    if misses.is_empty() {
        out.push_str("None.\n");
    }
    for miss in misses {
        out.push_str(&format!("- {miss}\n"));
    }

    out.push_str("\n## Answers to read\n\n");
    let to_read: Vec<&QuestionResult> = run
        .results
        .iter()
        .filter(|result| {
            matches!(
                result.answer.status,
                AnswerStatus::Fail | AnswerStatus::Unchecked
            )
        })
        .collect();
    if to_read.is_empty() {
        out.push_str("None. No answer has the status `fail` or `unchecked`.\n\n");
    }
    for result in to_read {
        out.push_str(&format!(
            "### {} · {}\n\nQuestion: {}\n\n{}\n\n",
            result.id,
            result.answer.status.as_str(),
            result.ask,
            quote(&result.answer.text),
        ));
    }

    out.push_str(&format!(
        "{} is a small sample. Each question ran once; model output can vary\nbetween runs.\n",
        count(totals.questions, "question"),
    ));
    out
}

/// The date, provider, model, prompts version, and sizes of a run.
fn describe(run: &RunRecord) -> String {
    format!(
        "{} · {} {} · prompts v{} · {} · {}",
        run.started_at.get(..10).unwrap_or(&run.started_at),
        run.provider,
        run.model,
        run.prompt_version,
        count(run.cards.len(), "page"),
        count(run.totals.questions, "question"),
    )
}

/// The before-and-after report for two runs.
pub fn render_compare(before: &RunRecord, after: &RunRecord) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Fingerpost compare: {} → {}\n\n",
        before.label, after.label
    ));
    out.push_str(&format!("Before: {}\n", describe(before)));
    out.push_str(&format!("After: {}\n\n", describe(after)));
    out.push_str(&format!(
        "Routing: {}/{} → {}/{}\n",
        before.totals.route_hit,
        before.totals.questions,
        after.totals.route_hit,
        after.totals.questions
    ));
    out.push_str(&format!(
        "Answers: {}/{} → {}/{}\n",
        before.totals.answer_pass,
        before.totals.answer_checked,
        after.totals.answer_pass,
        after.totals.answer_checked
    ));

    // Every question in either run, in the order of the before run, then any
    // that only the after run has.
    let mut ids: Vec<&str> = before.results.iter().map(|r| r.id.as_str()).collect();
    for result in &after.results {
        if !ids.contains(&result.id.as_str()) {
            ids.push(&result.id);
        }
    }
    let find = |run: &'_ RunRecord, id: &str| -> Option<usize> {
        run.results.iter().position(|result| result.id == id)
    };
    let mut changed = Vec::new();
    let mut unchanged = Vec::new();
    for id in ids {
        let old = find(before, id).map(|index| &before.results[index]);
        let new = find(after, id).map(|index| &after.results[index]);
        let status = |result: Option<&QuestionResult>| match result {
            Some(result) => (result.route.status.as_str(), result.answer.status.as_str()),
            None => ("—", "—"),
        };
        let (route_before, answer_before) = status(old);
        let (route_after, answer_after) = status(new);
        let ask = new.or(old).map_or("", |result| result.ask.as_str());
        let row = format!(
            "| {} | {} | {route_before} | {route_after} | {answer_before} | {answer_after} |\n",
            cell(id),
            cell(ask),
        );
        if route_before == route_after && answer_before == answer_after {
            unchanged.push(row);
        } else {
            changed.push(row);
        }
    }
    out.push_str(&format!(
        "\n{} of {} changed status. Those rows come first.\n",
        changed.len(),
        count(changed.len() + unchanged.len(), "question"),
    ));
    out.push_str(
        "\n| ID | Question | Routing before | Routing after | Answer before | Answer after |\n",
    );
    out.push_str("|---|---|---|---|---|---|\n");
    for row in changed.iter().chain(&unchanged) {
        out.push_str(row);
    }

    out.push_str("\n## Cards that changed\n\n");
    let mut card_rows = Vec::new();
    let mut warnings = Vec::new();
    for old in &before.cards {
        let Some(new) = after.cards.iter().find(|card| card.page == old.page) else {
            warnings.push(format!(
                "The page {} is in the before run and not in the after run.",
                old.page
            ));
            continue;
        };
        if old.title != new.title {
            card_rows.push(format!(
                "| {} | title | {} | {} |\n",
                cell(&old.page),
                cell(&old.title),
                cell(&new.title)
            ));
        }
        if old.summary != new.summary {
            let shown = |summary: &Option<String>| match summary {
                Some(summary) => cell(summary),
                None => "(none)".to_string(),
            };
            card_rows.push(format!(
                "| {} | summary | {} | {} |\n",
                cell(&old.page),
                shown(&old.summary),
                shown(&new.summary)
            ));
        }
    }
    for new in &after.cards {
        if !before.cards.iter().any(|card| card.page == new.page) {
            warnings.push(format!(
                "The page {} is in the after run and not in the before run.",
                new.page
            ));
        }
    }
    if card_rows.is_empty() {
        out.push_str("None.\n");
    } else {
        out.push_str("| Page | Field | Before | After |\n|---|---|---|---|\n");
        for row in card_rows {
            out.push_str(&row);
        }
    }

    out.push_str("\n## Misses after\n\n");
    let after_misses = misses(&after.results);
    if after_misses.is_empty() {
        out.push_str("None.\n");
    }
    for miss in after_misses {
        out.push_str(&format!("- {miss}\n"));
    }

    out.push_str("\n## Warnings\n\n");
    let mut all_warnings = Vec::new();
    if before.questions_hash != after.questions_hash {
        all_warnings.push(
            "The two runs used different question sets (the questions hashes differ), so their scores do not compare like for like. Rerun both with the same questions file.".to_string(),
        );
    }
    if before.model != after.model {
        all_warnings.push(format!(
            "The two runs used different models: {} and {}.",
            before.model, after.model
        ));
    }
    if before.prompt_version != after.prompt_version {
        all_warnings.push(format!(
            "The two runs used different prompts: v{} and v{}.",
            before.prompt_version, after.prompt_version
        ));
    }
    all_warnings.append(&mut warnings);
    if all_warnings.is_empty() {
        out.push_str("None.\n");
    }
    for warning in all_warnings {
        out.push_str(&format!("- {warning}\n"));
    }

    let sample = if before.totals.questions == after.totals.questions {
        count(after.totals.questions, "question")
    } else {
        format!(
            "{} and {}",
            count(before.totals.questions, "question"),
            count(after.totals.questions, "question")
        )
    };
    let verb = if sample.contains(" and ") {
        "are"
    } else {
        "is"
    };
    out.push_str(&format!(
        "\n{sample} {verb} a small sample. Each question ran once in each run; model output\ncan vary between runs.\n"
    ));
    out
}

/// One line per miss or error, in question order.
fn misses(results: &[QuestionResult]) -> Vec<String> {
    let mut lines = Vec::new();
    for result in results {
        let id = &result.id;
        match result.route.status {
            RouteStatus::Hit => {}
            RouteStatus::Miss => {
                let expected = match &result.page {
                    Expected::NoPage => "no page".to_string(),
                    pages => expected_pages(pages),
                };
                let chose = match &result.route.chosen {
                    Some(page) => page.clone(),
                    None => "no page".to_string(),
                };
                lines.push(format!("{id} routing: expected {expected}, chose {chose}."));
            }
            RouteStatus::Error => lines.push(format!(
                "{id} routing: error, {}.",
                reason(result.route.reason.as_deref())
            )),
        }
        match result.answer.status {
            AnswerStatus::Pass | AnswerStatus::Unchecked | AnswerStatus::Skipped => {}
            AnswerStatus::Fail => {
                let missing: Vec<String> = result
                    .answer
                    .missing
                    .iter()
                    .map(|wanted| format!("\"{wanted}\""))
                    .collect();
                lines.push(format!("{id} answer: missing {}.", missing.join(", ")));
            }
            AnswerStatus::NotFound => lines.push(format!(
                "{id} answer: the model replied NOT_FOUND for {}.",
                result
                    .page
                    .pages()
                    .first()
                    .map_or("the expected page", String::as_str)
            )),
            AnswerStatus::Error => lines.push(format!(
                "{id} answer: error, {}.",
                reason(result.answer.reason.as_deref())
            )),
        }
    }
    lines
}

fn reason(reason: Option<&str>) -> &str {
    reason.unwrap_or("no reason recorded").trim_end_matches('.')
}

fn expected_pages(expected: &Expected) -> String {
    match expected {
        Expected::NoPage => "none".to_string(),
        Expected::Pages(pages) => pages.join(" or "),
    }
}

fn routed_to(result: &QuestionResult) -> String {
    match (&result.route.status, &result.route.chosen) {
        (RouteStatus::Error, _) => "—".to_string(),
        (_, Some(page)) => page.clone(),
        (_, None) => "none".to_string(),
    }
}

/// Text made safe for one table cell.
fn cell(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}

fn quote(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return "> (empty reply)".to_string();
    }
    text.lines()
        .map(|line| format!("> {line}").trim_end().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

fn count(number: usize, word: &str) -> String {
    if number == 1 {
        format!("1 {word}")
    } else {
        format!("{number} {word}s")
    }
}
