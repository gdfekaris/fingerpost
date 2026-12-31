mod common;

use common::load;
use fingerpost::pages::{FrontMatter, LastTested, Source, build_cards, parse_page, render_cards};

#[test]
fn reads_front_matter_when_present() {
    let page = parse_page(
        "a.md",
        "---\ntitle: Check why a job is waiting\nsummary: Find out why.\nowner: gdfekaris\nlast_tested: 2026-12-31\nextra: kept\n---\n\n# Other heading\n\nBody text.\n",
    );
    assert_eq!(page.front_matter, FrontMatter::Valid);
    assert_eq!(page.title.as_deref(), Some("Check why a job is waiting"));
    assert_eq!(page.title_source, Source::FrontMatter);
    assert_eq!(page.summary.as_deref(), Some("Find out why."));
    assert_eq!(page.summary_source, Source::FrontMatter);
    assert_eq!(page.owner.as_deref(), Some("gdfekaris"));
    assert_eq!(page.body, "\n# Other heading\n\nBody text.\n");
}

#[test]
fn normalizes_last_tested_whether_quoted_or_not() {
    for written in ["2026-12-31", "\"2026-12-31\"", "'2026-12-31'"] {
        let page = parse_page("a.md", &format!("---\nlast_tested: {written}\n---\n"));
        let LastTested::Valid(date) = page.last_tested else {
            panic!("{written}: {:?}", page.last_tested);
        };
        assert_eq!(date.to_string(), "2026-12-31");
    }
}

#[test]
fn falls_back_when_front_matter_is_absent() {
    let page = parse_page(
        "a.md",
        "# Run your first job\n\nSubmit a batch\nscript.\n\nMore.\n",
    );
    assert_eq!(page.front_matter, FrontMatter::Absent);
    assert_eq!(page.title.as_deref(), Some("Run your first job"));
    assert_eq!(page.title_source, Source::Fallback);
    assert_eq!(page.summary.as_deref(), Some("Submit a batch script."));
    assert_eq!(page.summary_source, Source::Fallback);
    assert_eq!(page.owner, None);
    assert_eq!(page.last_tested, LastTested::Missing);
}

#[test]
fn reports_invalid_front_matter_and_still_reads_the_body() {
    let page = parse_page("a.md", "---\ntitle: [oops\n---\n\n# Real title\n\nText.\n");
    assert!(matches!(page.front_matter, FrontMatter::Invalid(_)));
    assert_eq!(page.title.as_deref(), Some("Real title"));

    let unclosed = parse_page("b.md", "---\ntitle: Never closed\n\n# Heading\n");
    assert!(matches!(unclosed.front_matter, FrontMatter::Invalid(_)));

    let list = parse_page("c.md", "---\n- a\n- b\n---\n");
    assert!(matches!(list.front_matter, FrontMatter::Invalid(_)));
}

#[test]
fn readme_that_opens_with_badges_skips_them() {
    let readme = "\
<p align=\"center\"><img src=\"logo.png\"></p>

# Gadget

[![build](https://ci.test/b.svg)](https://ci.test) ![license](https://x.test/l.svg)

## Install

- not this list
1. nor this one

| nor | this |
|---|---|

```
nor this code
```

Gadget turns   widgets into
sprockets.

A second paragraph.
";
    let page = parse_page("README.md", readme);
    assert_eq!(page.title.as_deref(), Some("Gadget"));
    assert_eq!(
        page.summary.as_deref(),
        Some("Gadget turns widgets into sprockets.")
    );
    assert_eq!(page.summary_source, Source::Fallback);
}

#[test]
fn page_with_no_level_one_heading_has_no_title() {
    let page = parse_page(
        "a.md",
        "## Only a section\n\nSome text.\n\n```\n# not a heading\n```\n",
    );
    assert_eq!(page.title, None);
    assert_eq!(page.title_source, Source::None);
    assert_eq!(page.summary.as_deref(), Some("Some text."));
    assert!(build_cards(&[page]).is_empty());
}

#[test]
fn underlined_headings_count() {
    let page = parse_page("a.md", "Gadget\n======\n\nSection\n-------\n\nThe text.\n");
    assert_eq!(page.title.as_deref(), Some("Gadget"));
    assert_eq!(page.summary.as_deref(), Some("The text."));
}

#[test]
fn fallback_summary_is_cut_at_300_characters_on_a_word_boundary() {
    let body = format!("# T\n\n{}\n", "word ".repeat(100));
    let summary = parse_page("a.md", &body).summary.unwrap();
    assert_eq!(summary.chars().count(), 299);
    assert!(summary.ends_with("word"));

    let body = format!("# T\n\n{}\n", "sevench ".repeat(60));
    let summary = parse_page("a.md", &body).summary.unwrap();
    assert_eq!(summary.chars().count(), 295);
    assert!(summary.ends_with("sevench"));
}

#[test]
fn page_with_no_paragraph_has_no_summary() {
    let page = parse_page("a.md", "# T\n\n- one\n- two\n");
    assert_eq!(page.summary, None);
    assert_eq!(page.summary_source, Source::None);
}

#[test]
fn cards_are_numbered_in_page_id_order() {
    let pages = [
        parse_page("b.md", "---\ntitle: Second\nsummary: Two.\n---\n"),
        parse_page("a.md", "# First\n"),
        parse_page("c.md", "no title\n"),
    ];
    let cards = build_cards(&pages);
    assert_eq!(render_cards(&cards), "[1] First\n[2] Second — Two.\n");
    assert_eq!(cards[0].page, "a.md");
    assert_eq!(cards[0].summary_source.as_str(), "none");
    assert_eq!(cards[1].title_source.as_str(), "front-matter");
}

#[test]
fn docs_good_gives_three_cards() {
    let cards = build_cards(&load("tests/fixtures/docs-good"));
    assert_eq!(
        render_cards(&cards),
        "\
[1] Descale the kettle — Remove limescale from the kettle with citric acid so that it boils quickly again.
[2] Replace the filter — Swap the kettle's mesh spout filter for a new one when it is torn or clogged.
[3] Set the keep-warm timer — Keep boiled water hot for up to 60 minutes with the kettle's keep-warm button.
"
    );
}
