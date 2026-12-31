use fingerpost::questions::{Expected, parse_questions, questions_hash};

const PAGES: [&str; 2] = ["why-is-my-job-waiting.md", "guides/run-your-first-job.md"];

const GOOD: &str = "\
- id: q01
  ask: why is my job stuck
  page: why-is-my-job-waiting.md
  must_say: [\"squeue\", \"REASON\"]

- id: q02
  ask: how do I get more GPUs
  page: none

- id: q03
  ask: how do I start
  page: [guides/run-your-first-job.md, why-is-my-job-waiting.md]
  must_say: sbatch
";

fn errors(yaml: &str) -> Vec<String> {
    parse_questions(yaml, &PAGES).unwrap_err()
}

#[test]
fn reads_a_valid_question_set() {
    let questions = parse_questions(GOOD, &PAGES).unwrap();
    assert_eq!(questions.len(), 3);
    assert_eq!(questions[0].id, "q01");
    assert_eq!(questions[0].ask, "why is my job stuck");
    assert_eq!(
        questions[0].page,
        Expected::Pages(vec!["why-is-my-job-waiting.md".to_string()])
    );
    assert_eq!(questions[0].must_say, ["squeue", "REASON"]);
    assert_eq!(questions[1].page, Expected::NoPage);
    assert!(questions[1].must_say.is_empty());
    assert_eq!(questions[2].page.pages().len(), 2);
    assert_eq!(questions[2].must_say, ["sbatch"]);
}

#[test]
fn duplicate_ids_name_the_question() {
    let found = errors("- {id: q01, ask: a, page: none}\n- {id: q01, ask: b, page: none}\n");
    assert_eq!(found.len(), 1);
    assert!(found[0].starts_with("question `q01`: the id is used more than once"));
}

#[test]
fn each_missing_key_names_the_question() {
    let no_ask = errors("- {id: q07, page: none}\n");
    assert_eq!(no_ask.len(), 1);
    assert!(
        no_ask[0].starts_with("question `q07`: no `ask`"),
        "{no_ask:?}"
    );

    let no_page = errors("- {id: q08, ask: a}\n");
    assert!(
        no_page[0].starts_with("question `q08`: no `page`"),
        "{no_page:?}"
    );

    // With no id to go by, the question is named by its place in the file.
    let no_id = errors("- {id: q01, ask: a, page: none}\n- {ask: b, page: none}\n");
    assert_eq!(no_id.len(), 1);
    assert!(no_id[0].starts_with("question 2: no `id`"), "{no_id:?}");
}

#[test]
fn a_page_outside_the_docs_root_names_the_question_and_the_page() {
    let found = errors("- {id: q09, ask: a, page: job-states.md}\n");
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("question `q09`: the page `job-states.md` is not in the docs root")
    );

    let in_list = errors("- {id: q10, ask: a, page: [why-is-my-job-waiting.md, gone.md]}\n");
    assert_eq!(in_list.len(), 1);
    assert!(in_list[0].contains("`gone.md`"));
}

#[test]
fn every_problem_is_reported_at_once() {
    let found = errors(
        "- {id: q01, page: gone.md}\n- {id: q02, ask: b, page: none, must_says: [x]}\n- just text\n",
    );
    assert_eq!(found.len(), 4, "{found:?}");
    assert!(found[0].contains("question `q01`: no `ask`"));
    assert!(found[1].contains("question `q01`: the page `gone.md`"));
    assert!(found[2].contains("question `q02`: unknown key `must_says`"));
    assert!(found[3].starts_with("question 3: "));
}

#[test]
fn bad_must_say_and_page_shapes_name_the_question() {
    let nested = errors("- {id: q01, ask: a, page: none, must_say: [[x]]}\n");
    assert!(nested[0].starts_with("question `q01`: `must_say`"));

    let empty = errors("- {id: q02, ask: a, page: none, must_say: [\"\"]}\n");
    assert!(empty[0].starts_with("question `q02`: `must_say`"));

    let mixed = errors("- {id: q03, ask: a, page: [none, why-is-my-job-waiting.md]}\n");
    assert!(mixed[0].starts_with("question `q03`: `none` cannot sit in a list"));

    let map = errors("- {id: q04, ask: a, page: {x: y}}\n");
    assert!(map[0].starts_with("question `q04`: `page` must be"));
}

#[test]
fn a_file_that_is_not_a_list_of_questions_is_rejected() {
    assert!(errors("")[0].contains("empty"));
    assert!(errors("[]")[0].contains("empty"));
    assert!(errors("id: q01\nask: a\n")[0].contains("not a list"));
    assert!(errors("- id: [unclosed\n")[0].contains("not valid YAML"));
}

#[test]
fn numbers_are_read_as_text() {
    let questions = parse_questions(
        "- {id: 7, ask: what is the limit, page: none, must_say: [60]}\n",
        &PAGES,
    )
    .unwrap();
    assert_eq!(questions[0].id, "7");
    assert_eq!(questions[0].must_say, ["60"]);
}

#[test]
fn the_hash_covers_id_ask_page_and_must_say_in_file_order() {
    let base = parse_questions(GOOD, &PAGES).unwrap();
    let hash = questions_hash(&base);
    assert!(hash.starts_with("sha256:"));
    assert_eq!(hash.len(), "sha256:".len() + 64);
    assert_eq!(
        hash,
        questions_hash(&parse_questions(GOOD, &PAGES).unwrap())
    );

    for (from, to) in [
        ("id: q02", "id: q2"),
        ("why is my job stuck", "why is my job stuck?"),
        ("page: none", "page: why-is-my-job-waiting.md"),
        ("\"REASON\"", "\"reason\""),
    ] {
        let changed = parse_questions(&GOOD.replace(from, to), &PAGES).unwrap();
        assert_ne!(hash, questions_hash(&changed), "{from} -> {to}");
    }

    let mut reordered = base.clone();
    reordered.swap(0, 1);
    assert_ne!(hash, questions_hash(&reordered));
}

#[test]
fn the_hash_ignores_comments_and_layout() {
    let flow = "\
# The same three questions, laid out another way.
- {id: q01, ask: why is my job stuck, page: why-is-my-job-waiting.md, must_say: [squeue, REASON]}
- {id: q02, ask: how do I get more GPUs, page: none}
- {id: q03, ask: how do I start, page: [guides/run-your-first-job.md, why-is-my-job-waiting.md], must_say: [sbatch]}
";
    assert_eq!(
        questions_hash(&parse_questions(GOOD, &PAGES).unwrap()),
        questions_hash(&parse_questions(flow, &PAGES).unwrap())
    );
}

#[test]
fn the_hash_of_a_known_set_is_stable() {
    // Hashed text: [["q01","why is my job stuck",["a.md"],["squeue"]],["q02","gpus",[],[]]]
    let questions =
        parse_questions("- {id: q01, ask: why is my job stuck, page: a.md, must_say: [squeue]}\n- {id: q02, ask: gpus, page: none}\n", &["a.md"])
            .unwrap();
    assert_eq!(
        questions_hash(&questions),
        "sha256:95215403d35c907369e0a3c5d1b6bb4e40b950a966b2374f48c4157fe0c533db"
    );
}
