use fingerpost::prompts::{
    ANSWER_SYSTEM, PROMPT_VERSION, ROUTING_SYSTEM, answer_user, routing_user,
};
use sha2::{Digest, Sha256};

/// Pins the wording of every prompt to `PROMPT_VERSION`. If this test fails,
/// a prompt changed: raise `PROMPT_VERSION` by one, then update both values
/// here.
#[test]
fn prompt_wording_matches_the_prompt_version() {
    let all = [
        ROUTING_SYSTEM.to_string(),
        routing_user("<cards>", "<ask>"),
        ANSWER_SYSTEM.to_string(),
        answer_user("<title>", "<body>", "<ask>"),
    ]
    .join("\n---\n");
    let hex: String = Sha256::digest(all.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        (PROMPT_VERSION, hex.as_str()),
        (
            1,
            "a6abc667f573269c1a17e8c3d7cc5564f455f54e708334f893fc6eef0bd2e0dd"
        )
    );
}

#[test]
fn user_prompts_follow_the_spec_templates() {
    assert_eq!(
        routing_user("[1] A — B.\n", "why"),
        "Pages:\n[1] A — B.\n\nQuestion: why"
    );
    assert_eq!(
        answer_user("T", "\nBody.\n", "why"),
        "Page title: T\n\nBody.\n\nQuestion: why"
    );
}
