mod common;

use common::{FakeProvider, load, question};
use fingerpost::answer::{AnswerStatus, MAX_BODY_CHARS, answer};
use fingerpost::pages::{Page, parse_page};
use fingerpost::prompts;

const TIMER: &str = "set-the-keep-warm-timer.md";

fn pages() -> Vec<Page> {
    load("tests/fixtures/docs-good")
}

#[test]
fn pass_when_every_must_say_string_appears_ignoring_case() {
    let mut provider =
        FakeProvider::replying(&["Hold the warm button. The longest setting is 60 minutes."]);
    let q = question(
        "q1",
        "how long does it stay warm",
        &[TIMER],
        &["WARM", "60 minutes"],
    );
    let result = answer(&mut provider, &pages(), &q);
    assert_eq!(result.status, AnswerStatus::Pass);
    assert!(result.missing.is_empty());
    assert_eq!(
        result.text,
        "Hold the warm button. The longest setting is 60 minutes."
    );
}

#[test]
fn fail_lists_the_strings_that_are_absent() {
    let mut provider = FakeProvider::replying(&["Hold the button for two seconds."]);
    let q = question(
        "q1",
        "how long does it stay warm",
        &[TIMER],
        &["button", "WARM", "60"],
    );
    let result = answer(&mut provider, &pages(), &q);
    assert_eq!(result.status, AnswerStatus::Fail);
    assert_eq!(result.missing, ["WARM", "60"]);
    assert_eq!(result.text, "Hold the button for two seconds.");
}

#[test]
fn not_found_when_the_model_replies_not_found() {
    let mut provider = FakeProvider::replying(&["NOT_FOUND\n"]);
    let q = question("q1", "can it make coffee", &[TIMER], &["coffee"]);
    let result = answer(&mut provider, &pages(), &q);
    assert_eq!(result.status, AnswerStatus::NotFound);
    assert!(result.missing.is_empty());

    // A reply that explains itself and then gives the marker on a line of its
    // own is not found, even when the explanation holds a `must_say` string.
    let mut provider = FakeProvider::replying(&[
        "The page mentions coffee only in passing, so the answer is:\n\nNOT_FOUND\n",
    ]);
    let result = answer(&mut provider, &pages(), &q);
    assert_eq!(result.status, AnswerStatus::NotFound);
    assert!(result.missing.is_empty());

    let mut provider = FakeProvider::replying(&["NOT_FOUND\nThe page is about the timer."]);
    assert_eq!(
        answer(&mut provider, &pages(), &q).status,
        AnswerStatus::NotFound
    );

    // Only a whole line counts. A sentence that mentions it is an answer.
    let mut provider = FakeProvider::replying(&["NOT_FOUND, sorry."]);
    assert_eq!(
        answer(&mut provider, &pages(), &q).status,
        AnswerStatus::Fail
    );
}

#[test]
fn unchecked_when_the_question_has_no_must_say() {
    let mut provider = FakeProvider::replying(&["Press WARM again to add time."]);
    let q = question("q1", "how do I add time", &[TIMER], &[]);
    let result = answer(&mut provider, &pages(), &q);
    assert_eq!(result.status, AnswerStatus::Unchecked);
    assert_eq!(result.text, "Press WARM again to add time.");
}

#[test]
fn skipped_without_a_call_when_the_page_is_none() {
    let mut provider = FakeProvider::replying(&[]);
    let result = answer(
        &mut provider,
        &pages(),
        &question("q1", "can it make coffee", &[], &[]),
    );
    assert_eq!(result.status, AnswerStatus::Skipped);
    assert_eq!(provider.calls(), 0);
}

#[test]
fn error_without_a_call_when_the_page_is_too_long() {
    let at_limit = parse_page(
        "long.md",
        &format!("# Long\n{}", "x".repeat(MAX_BODY_CHARS - 7)),
    );
    assert_eq!(at_limit.body.chars().count(), MAX_BODY_CHARS);
    let mut provider = FakeProvider::replying(&["An answer."]);
    let q = question("q1", "anything", &["long.md"], &[]);
    assert_eq!(
        answer(&mut provider, &[at_limit], &q).status,
        AnswerStatus::Unchecked
    );

    let too_long = parse_page(
        "long.md",
        &format!("# Long\n{}", "x".repeat(MAX_BODY_CHARS - 6)),
    );
    let mut provider = FakeProvider::replying(&[]);
    let result = answer(&mut provider, &[too_long], &q);
    assert_eq!(result.status, AnswerStatus::Error);
    assert_eq!(result.reason.as_deref(), Some("page too long"));
    assert_eq!(provider.calls(), 0);
}

#[test]
fn error_on_a_provider_failure() {
    let mut provider = FakeProvider::scripted(vec![Err("connection reset".to_string())]);
    let q = question("q1", "how do I add time", &[TIMER], &["WARM"]);
    let result = answer(&mut provider, &pages(), &q);
    assert_eq!(result.status, AnswerStatus::Error);
    assert_eq!(
        result.reason.as_deref(),
        Some("provider failure: connection reset")
    );
    assert_eq!(provider.calls(), 1);
}

#[test]
fn a_page_list_uses_the_first_page() {
    let mut provider = FakeProvider::replying(&["Answer."]);
    let q = question(
        "q1",
        "scale",
        &["replace-the-filter.md", "descale-the-kettle.md"],
        &[],
    );
    answer(&mut provider, &pages(), &q);
    assert!(
        provider.requests[0]
            .user
            .starts_with("Page title: Replace the filter\n")
    );
}

#[test]
fn the_prompt_holds_the_title_the_body_and_the_question() {
    let page = parse_page(
        "boil.md",
        "---\ntitle: Boil water\nsummary: Not sent.\nowner: nobody\n---\n\n# Boil water\n\nPress the switch down.\n",
    );
    let mut provider = FakeProvider::replying(&["Press the switch down."]);
    answer(
        &mut provider,
        &[page],
        &question("q1", "how do I boil water", &["boil.md"], &[]),
    );
    let sent = &provider.requests[0];
    assert_eq!(sent.system, prompts::ANSWER_SYSTEM);
    assert_eq!(sent.max_tokens, 400);
    assert_eq!(
        sent.user,
        "Page title: Boil water\n\n# Boil water\n\nPress the switch down.\n\nQuestion: how do I boil water"
    );
}
