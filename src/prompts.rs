//! Prompt text. Any change to a prompt's wording raises `PROMPT_VERSION` by
//! one, so that two runs made with different prompts can be told apart.

pub const PROMPT_VERSION: u32 = 1;

pub const ROUTING_MAX_TOKENS: u32 = 50;
pub const ANSWER_MAX_TOKENS: u32 = 400;

/// The exact reply that means "the page does not answer the question".
pub const NOT_FOUND: &str = "NOT_FOUND";

pub const ROUTING_SYSTEM: &str = "\
You route questions to documentation pages. You will get a numbered list of
pages, each with a title and a one-sentence summary, and one question from a
reader. Choose the one page most likely to contain the answer. If no page
fits, choose none. Reply with one JSON object and nothing else:
{\"choice\": <number>} or {\"choice\": null}";

pub const ANSWER_SYSTEM: &str = "\
You answer a reader's question using only the documentation page provided. Do
not use outside knowledge. If the page does not contain the answer, reply with
exactly NOT_FOUND and nothing else. Otherwise answer in at most five
sentences. Include any command, flag, file name, or value the reader needs,
written exactly as the page writes it.";

/// `cards` is the numbered card list from `pages::render_cards`.
pub fn routing_user(cards: &str, ask: &str) -> String {
    format!("Pages:\n{}\n\nQuestion: {}", cards.trim_end(), ask.trim())
}

pub fn answer_user(title: &str, body: &str, ask: &str) -> String {
    format!(
        "Page title: {}\n\n{}\n\nQuestion: {}",
        title.trim(),
        body.trim(),
        ask.trim()
    )
}
