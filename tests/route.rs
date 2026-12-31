mod common;

use common::{FakeProvider, load, question};
use fingerpost::pages::{Card, build_cards};
use fingerpost::prompts;
use fingerpost::route::{Choice, RouteStatus, parse_choice, route};

fn cards() -> Vec<Card> {
    build_cards(&load("tests/fixtures/docs-good"))
}

const DESCALE: &str = "descale-the-kettle.md";
const FILTER: &str = "replace-the-filter.md";

#[test]
fn parser_reads_a_valid_number() {
    assert_eq!(parse_choice("{\"choice\": 2}", 3), Some(Choice::Card(2)));
    assert_eq!(parse_choice("  {\"choice\":1}\n", 3), Some(Choice::Card(1)));
}

#[test]
fn parser_reads_null() {
    assert_eq!(parse_choice("{\"choice\": null}", 3), Some(Choice::NoPage));
}

#[test]
fn parser_tolerates_one_code_fence() {
    assert_eq!(
        parse_choice("```json\n{\"choice\": 3}\n```", 3),
        Some(Choice::Card(3))
    );
    assert_eq!(
        parse_choice("```\n{\"choice\": null}\n```\n", 3),
        Some(Choice::NoPage)
    );
    assert_eq!(
        parse_choice("```{\"choice\": 1}```", 3),
        Some(Choice::Card(1))
    );
    assert_eq!(parse_choice("```\n```\n{\"choice\": 1}\n```\n```", 3), None);
}

#[test]
fn parser_rejects_prose_around_json() {
    assert_eq!(parse_choice("The best page is {\"choice\": 2}", 3), None);
    assert_eq!(
        parse_choice("{\"choice\": 2}\nIt covers waiting jobs.", 3),
        None
    );
    assert_eq!(parse_choice("2", 3), None);
    assert_eq!(parse_choice("", 3), None);
}

#[test]
fn parser_rejects_a_number_out_of_range() {
    assert_eq!(parse_choice("{\"choice\": 0}", 3), None);
    assert_eq!(parse_choice("{\"choice\": 4}", 3), None);
    assert_eq!(parse_choice("{\"choice\": -1}", 3), None);
}

#[test]
fn parser_rejects_other_shapes() {
    for raw in [
        "{\"choice\": \"2\"}",
        "{\"choice\": 2.0}",
        "{\"choice\": [2]}",
        "{\"choice\": 2, \"why\": \"x\"}",
        "{\"page\": 2}",
        "{}",
        "[{\"choice\": 2}]",
    ] {
        assert_eq!(parse_choice(raw, 3), None, "{raw}");
    }
}

#[test]
fn hit_when_the_model_chooses_the_expected_page() {
    let mut provider = FakeProvider::replying(&["{\"choice\": 1}"]);
    let result = route(
        &mut provider,
        &cards(),
        &question("q1", "how do I remove scale", &[DESCALE], &[]),
    );
    assert_eq!(result.status, RouteStatus::Hit);
    assert_eq!(result.chosen.as_deref(), Some(DESCALE));
    assert_eq!(result.raw, "{\"choice\": 1}");
    assert_eq!(result.reason, None);
    assert_eq!(provider.calls(), 1);
}

#[test]
fn miss_when_the_model_chooses_another_page_or_none() {
    let q = question("q1", "how do I remove scale", &[DESCALE], &[]);

    let mut provider = FakeProvider::replying(&["{\"choice\": 2}"]);
    let result = route(&mut provider, &cards(), &q);
    assert_eq!(result.status, RouteStatus::Miss);
    assert_eq!(result.chosen.as_deref(), Some(FILTER));

    let mut provider = FakeProvider::replying(&["{\"choice\": null}"]);
    let result = route(&mut provider, &cards(), &q);
    assert_eq!(result.status, RouteStatus::Miss);
    assert_eq!(result.chosen, None);
}

#[test]
fn a_page_list_accepts_any_of_its_pages() {
    let q = question("q1", "the water tastes of scale", &[FILTER, DESCALE], &[]);
    for (reply, expected) in [
        ("{\"choice\": 1}", RouteStatus::Hit),
        ("{\"choice\": 2}", RouteStatus::Hit),
        ("{\"choice\": 3}", RouteStatus::Miss),
    ] {
        let mut provider = FakeProvider::replying(&[reply]);
        assert_eq!(
            route(&mut provider, &cards(), &q).status,
            expected,
            "{reply}"
        );
    }
}

#[test]
fn page_none_is_a_hit_only_when_the_model_chooses_null() {
    let q = question("q1", "can it make coffee", &[], &[]);

    let mut provider = FakeProvider::replying(&["{\"choice\": null}"]);
    let result = route(&mut provider, &cards(), &q);
    assert_eq!(result.status, RouteStatus::Hit);
    assert_eq!(result.chosen, None);

    let mut provider = FakeProvider::replying(&["{\"choice\": 3}"]);
    let result = route(&mut provider, &cards(), &q);
    assert_eq!(result.status, RouteStatus::Miss);
    assert_eq!(result.chosen.as_deref(), Some("set-the-keep-warm-timer.md"));
}

#[test]
fn malformed_output_is_retried_once() {
    let mut provider = FakeProvider::replying(&["I think page 1.", "{\"choice\": 1}"]);
    let result = route(
        &mut provider,
        &cards(),
        &question("q1", "scale", &[DESCALE], &[]),
    );
    assert_eq!(result.status, RouteStatus::Hit);
    assert_eq!(result.raw, "{\"choice\": 1}");
    assert_eq!(provider.calls(), 2);
    assert_eq!(provider.requests[0], provider.requests[1]);
}

#[test]
fn malformed_output_twice_is_an_error() {
    let mut provider = FakeProvider::replying(&["I think page 1.", "{\"choice\": 9}"]);
    let result = route(
        &mut provider,
        &cards(),
        &question("q1", "scale", &[DESCALE], &[]),
    );
    assert_eq!(result.status, RouteStatus::Error);
    assert_eq!(result.chosen, None);
    assert_eq!(result.raw, "{\"choice\": 9}");
    assert_eq!(result.reason.as_deref(), Some("malformed output twice"));
    assert_eq!(provider.calls(), 2);
}

#[test]
fn a_provider_failure_is_an_error() {
    let mut provider = FakeProvider::scripted(vec![Err("rate limited".to_string())]);
    let result = route(
        &mut provider,
        &cards(),
        &question("q1", "scale", &[DESCALE], &[]),
    );
    assert_eq!(result.status, RouteStatus::Error);
    assert_eq!(
        result.reason.as_deref(),
        Some("provider failure: rate limited")
    );
    assert_eq!(provider.calls(), 1);
}

#[test]
fn the_prompt_shows_cards_and_the_question_and_no_page_ids() {
    let mut provider = FakeProvider::replying(&["{\"choice\": 1}"]);
    route(
        &mut provider,
        &cards(),
        &question("q1", "how do I remove scale", &[DESCALE], &[]),
    );
    let sent = &provider.requests[0];
    assert_eq!(sent.system, prompts::ROUTING_SYSTEM);
    assert_eq!(sent.max_tokens, 50);
    assert_eq!(
        sent.user,
        "\
Pages:
[1] Descale the kettle — Remove limescale from the kettle with citric acid so that it boils quickly again.
[2] Replace the filter — Swap the kettle's mesh spout filter for a new one when it is torn or clogged.
[3] Set the keep-warm timer — Keep boiled water hot for up to 60 minutes with the kettle's keep-warm button.

Question: how do I remove scale"
    );
    assert!(!sent.user.contains(".md"));
}
