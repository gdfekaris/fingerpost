use fingerpost::provider::anthropic::{Anthropic, DEFAULT_MODEL, build_body, read_reply};
use fingerpost::provider::{Provider, Request};
use std::time::Duration;

const FAKE_KEY: &str = "sk-ant-test-KNOWN-FAKE-KEY-0123456789";

const REQUEST: Request = Request {
    system: "You route questions.",
    user: "Question: why",
    max_tokens: 50,
};

#[test]
fn the_body_holds_the_model_the_prompts_and_the_limit() {
    let body = build_body("claude-haiku-5-5", &REQUEST);
    assert_eq!(
        body,
        serde_json::json!({
            "model": "claude-haiku-5-5",
            "max_tokens": 50,
            "system": "You route questions.",
            "messages": [{"role": "user", "content": "Question: why"}],
            "thinking": {"type": "disabled"},
        })
    );
    for sampling in ["temperature", "top_p", "top_k"] {
        assert!(body.get(sampling).is_none(), "{sampling} must not be sent");
    }
}

#[test]
fn a_reply_is_the_text_of_its_text_blocks() {
    let body = r#"{"content":[{"type":"thinking","thinking":""},{"type":"text","text":"{\"choice\": 2}"}],"stop_reason":"end_turn"}"#;
    assert_eq!(read_reply(200, body).unwrap(), "{\"choice\": 2}");

    let cut_off = r#"{"content":[{"type":"text","text":"Press the"}],"stop_reason":"max_tokens"}"#;
    assert_eq!(read_reply(200, cut_off).unwrap(), "Press the");

    let empty = r#"{"content":[],"stop_reason":"end_turn"}"#;
    assert_eq!(read_reply(200, empty).unwrap(), "");
}

#[test]
fn rate_limits_and_server_errors_can_be_retried() {
    let body = r#"{"type":"error","error":{"type":"rate_limit_error","message":"Slow down"}}"#;
    let failure = read_reply(429, body).unwrap_err();
    assert!(failure.retry);
    assert_eq!(failure.message, "HTTP 429 rate_limit_error: Slow down.");

    assert!(read_reply(500, "{}").unwrap_err().retry);
    assert!(
        read_reply(529, "<html>overloaded</html>")
            .unwrap_err()
            .retry
    );
}

#[test]
fn request_errors_are_not_retried_and_say_what_to_do() {
    let unauthorized =
        r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
    let failure = read_reply(401, unauthorized).unwrap_err();
    assert!(!failure.retry);
    assert!(
        failure
            .message
            .contains("Check that ANTHROPIC_API_KEY holds a valid key.")
    );

    let unknown_model =
        r#"{"type":"error","error":{"type":"not_found_error","message":"model: nope"}}"#;
    let failure = read_reply(404, unknown_model).unwrap_err();
    assert!(!failure.retry);
    assert!(failure.message.contains("--model"));

    assert!(!read_reply(400, "{}").unwrap_err().retry);
}

#[test]
fn a_refusal_or_a_non_json_reply_is_a_failure() {
    let refusal = r#"{"content":[],"stop_reason":"refusal"}"#;
    assert!(
        read_reply(200, refusal)
            .unwrap_err()
            .message
            .contains("declined")
    );
    assert!(
        read_reply(200, "not json")
            .unwrap_err()
            .message
            .contains("not JSON")
    );
}

#[test]
fn the_default_model_and_notes_are_recorded() {
    let provider = Anthropic::new(FAKE_KEY, DEFAULT_MODEL);
    assert_eq!(DEFAULT_MODEL, "claude-haiku-5-5");
    assert_eq!(provider.name(), "anthropic");
    assert_eq!(provider.model(), "claude-haiku-5-5");
    let notes = provider.notes().join(" ");
    assert!(notes.contains("No sampling parameter is sent"));
    assert!(notes.contains("Thinking is disabled"));
}

#[test]
fn the_key_is_hidden_from_debug_output_and_errors() {
    // Nothing listens on this local port, so the call fails without leaving
    // the machine.
    let mut provider = Anthropic::new(FAKE_KEY, DEFAULT_MODEL)
        .with_base_url("http://127.0.0.1:9")
        .with_retry_wait(Duration::ZERO);
    assert!(!format!("{provider:?}").contains(FAKE_KEY));

    let error = provider.complete(&REQUEST).unwrap_err();
    assert!(error.message.starts_with("network error"), "{error}");
    assert!(error.message.ends_with("(after one retry)"), "{error}");
    assert!(!error.message.contains(FAKE_KEY));
}
