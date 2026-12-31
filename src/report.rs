//! Renders a run as Markdown. Counts are always shown with their totals.

use crate::answer::AnswerStatus;
use crate::questions::Expected;
use crate::route::RouteStatus;
use crate::run::{QuestionResult, RunRecord};

/// The report for one run.
pub fn render_report(run: &RunRecord) -> String {
    let totals = &run.totals;
    let mut out = String::new();

    out.push_str(&format!("# Fingerpost run: {}\n\n", run.label));
    out.push_str(&format!(
        "{} · {} {} · prompts v{} · {} · {}\n\n",
        run.started_at.get(..10).unwrap_or(&run.started_at),
        run.provider,
        run.model,
        run.prompt_version,
        count(run.cards.len(), "page"),
        count(totals.questions, "question"),
    ));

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
