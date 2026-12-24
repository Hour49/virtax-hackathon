//! The way through `claude -p`, against a program that plays it: no sign-in, no internet, no real time.
//! At the end are two tests with the real program, which somebody starts by hand.

mod world;

use self::world::{
    ADDRESS, TOO_LONG, World, answers, budget, failure, hangs, output, prints, reserved, says,
};
use super::server::{Act, Request, Server, http, whole};
use super::world::{COST, KEY, PLENTY, question};
use super::{kind, reply, why, why_unavailable};
use crate::{Claude, Client, OpenError, Paid, Price, Settings, Way};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::Level;
use yours_core::ids::Hash;
use yours_core::ports::model::{Model, ModelError, Question};
use yours_core::secret::Secret;
use yours_testkit::suite;

#[tokio::test]
async fn the_suite_of_the_port() {
    let cut_off = says(&output(json!({"num_turns": 2})));
    let by_limit = format!(
        "if [ \"$CLAUDE_CODE_MAX_OUTPUT_TOKENS\" = 1 ]; then\n{cut_off}fi\n{}",
        answers()
    );
    // The suite also asks for a model with another name, and that one has to answer.
    let act = format!(
        "case $(tr '\\0' ' ' <\"$run/arguments\") in *' a-modelx '*)\n{}esac\n{by_limit}",
        says(&output(
            json!({"modelUsage": {"a-modelx": usage_of_a_model()}})
        )),
    );
    let worlds = RefCell::new(Vec::new());
    suite::model::run(async || {
        let (rich, poor) = (World::playing(&[]), World::playing(&[]));
        for world in [&rich, &poor] {
            fs::write(world.path("act"), &act).unwrap();
        }
        let without_money = poor.settings(Way::Claude(poor.claude()), 0);
        let setup = suite::model::Setup {
            model: Arc::new(rich.client()),
            question: question("a wish"),
            answer: "the code".to_owned(),
            too_long: Question {
                max_answer_tokens: 1,
                ..question("a wish")
            },
            without_money: Arc::new(poor.open(without_money).unwrap()),
        };
        worlds.borrow_mut().extend([rich, poor]);
        setup
    })
    .await;
}

fn usage_of_a_model() -> Value {
    output(json!({}))["modelUsage"]["a-model"].clone()
}

/// Each word is a protection or a promise, so a word that is missing, new or changed fails here. The spec
/// says for each one what happens without it.
#[tokio::test]
async fn the_words_that_start_it() {
    let world = World::playing(&[]);
    let asked = question("a wish");
    world.client().ask(&asked).await.unwrap();
    let runs = world.runs();
    let words = &runs[0].arguments;
    // The file is in the folder of the run, so its name is another one each time.
    let file = words.iter().find(|word| word.ends_with("/instructions"));
    let file = file.expect("the instructions are in a file").as_str();
    let budget = budget(&asked);
    #[rustfmt::skip]
    let expected = BTreeSet::from([
        vec!["-p"],
        vec!["--model", "a-model"],
        vec!["--safe-mode"],
        vec!["--restricted"],
        vec!["--tools", ""],
        vec!["--strict-mcp-config"],
        vec!["--disable-slash-commands"],
        vec!["--no-session-persistence"],
        vec!["--effort", "high"],
        vec!["--max-budget-usd", &budget],
        vec!["--system-prompt-file", file],
        vec!["--output-format", "json"],
    ]);
    // Their order doesn't count.
    let mut found: Vec<Vec<&str>> = Vec::new();
    for word in words {
        match found.last_mut() {
            Some(last) if !word.starts_with('-') => last.push(word),
            _ => found.push(vec![word]),
        }
    }
    assert_eq!(
        found.len(),
        expected.len(),
        "a word is there twice: {words:?}"
    );
    assert_eq!(BTreeSet::from_iter(found), expected);
}

#[tokio::test]
async fn nothing_of_ours_is_in_its_environment() {
    let world = World::playing(&[]);
    world.client().ask(&question("a wish")).await.unwrap();
    let runs = world.runs();
    let run = &runs[0];
    let own = run.folder.parent().unwrap();
    let path = |name: &str| own.join(name).to_str().unwrap().to_owned();
    let (home, temporary) = (path("home"), path("tmp"));
    let config = world.path("config").to_str().unwrap().to_owned();
    #[rustfmt::skip]
    let expected = BTreeMap::from([
        ("PATH", "/usr/bin:/bin"),
        // Not the home folder of whoever runs us. Of that, it knows only the folder with the sign-in.
        ("HOME", &home),
        ("CLAUDE_CONFIG_DIR", &config),
        ("TMPDIR", &temporary),
        ("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "100"),
        // Only our own code asks again, so that each request is counted.
        ("CLAUDE_CODE_MAX_RETRIES", "0"),
        ("CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK", "1"),
        // No other model answers in place of the one that we asked.
        ("CLAUDE_CODE_DISABLE_REFUSAL_FALLBACK", "1"),
        ("CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK", "1"),
        // Writing to the cache costs up to twice the price that we reserve.
        ("DISABLE_PROMPT_CACHING", "1"),
        // No updates and no reports.
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
    ]);
    let found = run.environment.iter();
    let found: BTreeMap<_, _> = found
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    assert_eq!(found, expected);
}

/// Every program on this computer can read the arguments of another one.
#[tokio::test]
async fn the_question_goes_in_by_stdin() {
    let world = World::playing(&[]);
    let asked = Question {
        instructions: "secret-1 Answer in\n\"the\" format.".to_owned(),
        // Nothing is trimmed, and nothing is a command.
        ..question("\n secret-2 --help @/etc/passwd !ls\r\n$HOME `id` życzenie 🎄\n\n")
    };
    world.client().ask(&asked).await.unwrap();
    let runs = world.runs();
    let run = &runs[0];
    assert_eq!(run.input, asked.input);
    assert_eq!(run.instructions, asked.instructions);
    let outside = format!("{:?} {:?} {}", run.arguments, run.environment, run.files);
    assert!(!outside.contains("secret-"), "{outside}");
}

/// A question that it doesn't read must not block us, and one that is large must not block it.
#[tokio::test]
async fn a_large_question_and_much_noise_dont_block() {
    let noise = "head -c 1000000 /dev/zero >&2\n";
    let world = World::playing(&[noise.to_owned() + &answers()]);
    let large = question(&"x".repeat(1 << 20));
    let client = world.client();
    let answer = tokio::time::timeout(TOO_LONG, client.ask(&large)).await;
    assert_eq!(answer.expect("it is blocked"), Ok(reply("the code")));
    assert_eq!(world.runs()[0].input, large.input);

    let signed_out = failure(
        None,
        Some("no_credential"),
        "Not logged in · Please run /login",
    );
    let world = World::playing(&[says(&signed_out)]);
    fs::write(world.path("deaf"), "").unwrap();
    let why = why_unavailable(world.client().ask(&large).await);
    assert!(why.contains("Not logged in"), "{why}");
}

#[tokio::test]
async fn each_run_has_an_empty_folder_of_its_own() {
    let lost = prints("no JSON", 1);
    let world = World::playing(&[answers(), lost]);
    let scratch = world.path("scratch");
    // From a crash, and something that isn't ours.
    fs::create_dir_all(scratch.join("ask-7/work")).unwrap();
    fs::write(scratch.join("ask-7/work/old"), "").unwrap();
    fs::create_dir(scratch.join("ask-me")).unwrap();
    let client = world.client();
    let left: Vec<_> = fs::read_dir(&scratch).unwrap().collect();
    assert_eq!(
        left.len(),
        1,
        "a folder of an old run is still there: {left:?}"
    );
    fs::remove_dir(scratch.join("ask-me")).unwrap();

    client.ask(&question("a")).await.unwrap();
    world.assert_tidy("after an answer").await;
    client.ask(&question("b")).await.unwrap_err();
    world.assert_tidy("after a failure").await;

    let runs = world.runs();
    assert_ne!(runs[0].folder, runs[1].folder);
    let scratch = scratch.canonicalize().unwrap();
    for run in runs {
        let own = run.folder.parent().unwrap();
        assert_eq!(own.parent(), Some(&*scratch), "{run:?}");
        assert_eq!(run.folder.file_name().unwrap(), "work");
        assert_eq!(run.mode, "700", "others can read the instructions");
        // `ls` prints the names of three empty folders.
        let names = run.files.lines().filter(|line| !line.is_empty());
        assert!(
            names.clone().all(|line| line.ends_with(':')),
            "{}",
            run.files
        );
        assert_eq!(names.count(), 3, "{}", run.files);
    }
}

/// What it does, the result, and what counts as spent.
#[rustfmt::skip]
fn ends() -> Vec<(&'static str, Vec<String>, &'static str, u64)> {
    let full = reserved(&question("a"));
    let with = |changes: Value| vec![says(&output(changes))];
    let fails = |status, api_error, result| vec![says(&failure(status, api_error, result))];
    let paid = |mut output: Value, changes: Value| {
        output["total_cost_usd"] = json!(0.003_548);
        output["modelUsage"] = json!({"a-model": usage_of_a_model()});
        output.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
        vec![says(&output)]
    };
    let over_budget = |stop: &str| with(json!({
        "is_error": true, "subtype": "error_max_budget_usd", "terminal_reason": "budget_exhausted",
        "stop_reason": stop, "result": null, "errors": ["Reached maximum budget ($0.01)"],
    }));
    let error = |status, api_error| failure(status, api_error, "API Error");
    vec![
        ("a whole answer", with(json!({})), "answer", COST),
        // The number of the program isn't exact. 0.00354800000000001 is no part of a micro-dollar more.
        ("a cost with noise", with(json!({"total_cost_usd": 0.003_548_000_000_000_01})), "answer", COST),
        ("a part of a micro-dollar", with(json!({"total_cost_usd": 0.003_548_1})), "answer", COST + 1),
        ("dearer than reserved", with(json!({"total_cost_usd": 7.5})), "answer", 7_500_000),

        // It costs nothing, so the same question can come again.
        ("signed out", fails(None, Some("no_credential"), "Not logged in · Please run /login"), "unavailable", 0),
        ("the sign-in is not valid", fails(Some(401), None, "Failed to authenticate. API Error: 401"), "unavailable", 0),
        ("not allowed", fails(Some(403), None, "API Error: 403"), "refused", 0),
        ("no such model", fails(Some(404), None, "There's an issue with the selected model"), "refused", 0),
        ("our mistake", fails(Some(400), None, "API Error: 400"), "refused", 0),
        // It lasts for hours. The reason says until when.
        ("the limit of the account", fails(Some(429), Some("usage_limit_reached"), "You've hit your 5-hour limit"), "unavailable", 0),
        // It took the question for a command of its own.
        ("a command", with(json!({"num_turns": 0, "stop_reason": null, "terminal_reason": null, "total_cost_usd": 0, "modelUsage": {}, "result": "/cost isn't available in this environment."})), "refused", 0),
        ("too old for our words", vec!["echo \"error: unknown option '--restricted'\" >&2; exit 1".to_owned()], "unavailable", 0),
        ("busy at first", fails(Some(429), None, "API Error: 429"), "answer", COST),
        ("busy", vec![says(&error(Some(529), None)); 3], "busy", 0),
        ("busy in another way", vec![says(&error(Some(503), None)); 3], "busy", 0),

        // It asks again by itself when the answer is too long, and gives us only the last part of it.
        ("the second half", with(json!({"num_turns": 2, "result": "second half"})), "cut off", COST),
        ("too long each time", paid(error(None, Some("max_output_tokens")), json!({"num_turns": 4})), "cut off", COST),
        ("too long, and over its budget", over_budget("max_tokens"), "cut off", COST),
        ("too long, and it says so", with(json!({"stop_reason": "max_tokens"})), "cut off", COST),

        ("it declines", paid(error(None, None), json!({"stop_reason": "refusal", "num_turns": 2})), "no text", COST),
        ("it declines, over its budget", over_budget("refusal"), "no text", COST),
        ("an empty text", with(json!({"result": ""})), "no text", COST),
        ("an empty text twice", with(json!({"result": "", "num_turns": 2})), "no text", COST),

        // It can be paid, so all that is reserved counts.
        ("the service fails", vec![says(&error(Some(500), None))], "lost", full),
        ("the connection breaks", paid(error(None, Some("connection_failed")), json!({"total_cost_usd": 0.000_12})), "lost", full),
        ("busy after a part is paid", paid(error(Some(529), None), json!({})), "lost", full),
        ("refused after a part is paid", paid(error(Some(400), None), json!({})), "lost", full),
        ("another model", with(json!({"modelUsage": {"b-model": usage_of_a_model()}})), "lost", full),
        ("two models", with(json!({"modelUsage": {"a-model": usage_of_a_model(), "b-model": usage_of_a_model()}})), "lost", full),
        ("over its budget with an answer", over_budget("end_turn"), "lost", full),
        ("another reason to stop", with(json!({"stop_reason": "pause_turn"})), "lost", full),
        ("an error with a text", vec![prints(&output(json!({"is_error": true})).to_string(), 0)], "lost", full),
        ("a text for nothing", with(json!({"total_cost_usd": 0})), "lost", full),
        ("a text for less than nothing", with(json!({"total_cost_usd": -1})), "lost", full),
        ("no cost", with(json!({"total_cost_usd": null})), "lost", full),
        ("no tokens", with(json!({"modelUsage": {}})), "lost", full),
        ("an answer, but it ends with an error", vec![prints(&output(json!({})).to_string(), 3)], "lost", full),
        ("nothing", vec!["exit 0".to_owned()], "lost", full),
        ("an error without a word", vec!["exit 1".to_owned()], "lost", full),
        ("no JSON", vec![prints("the code", 0)], "lost", full),
        ("half of the JSON", vec![prints(&output(json!({})).to_string()[..200], 0)], "lost", full),
        ("other JSON", vec![prints(r#"{"type":"system"}"#, 0)], "lost", full),
        ("somebody kills it", vec!["kill -9 $$".to_owned()], "lost", full),
        ("too much", vec![format!("head -c 67108864 /dev/zero | tr '\\0' ' '\n{}", answers())], "lost", full),
    ]
}

#[tokio::test]
async fn each_end_has_its_result_and_its_cost() {
    for (name, acts, result, counted) in ends() {
        let world = World::playing(&acts);
        let client = world.client();
        let answer = client.ask(&question("a")).await;
        assert_eq!(kind(&answer), result, "{name}: {answer:?}");
        assert_eq!(world.spent(), counted, "{name}");
        // After one of these three, the same question comes again later, and as often as it takes.
        let waits = ["busy", "unavailable", "refused"].contains(&result);
        assert_eq!(waits, counted == 0, "{name}: it would be paid each time");
        if let Ok(answer) = &answer {
            assert_eq!(answer.usage.cost_micro_dollars, counted, "{name}");
            assert_eq!(
                (answer.usage.input_tokens, answer.usage.output_tokens),
                (412, 95)
            );
        }
        // A failure isn't kept: the same question asks again and gets its answer.
        let again = client.ask(&question("a")).await.unwrap();
        assert_eq!(again.text, "the code", "{name}");
        let paid_again = if answer.is_ok() { 0 } else { COST };
        assert_eq!(world.spent(), counted + paid_again, "{name}");
    }
}

/// Our own code asks again, at most twice, and never when that is no use.
#[tokio::test]
async fn only_busy_is_repeated() {
    let busy = says(&failure(Some(529), None, "API Error: 529"));
    let limit = failure(
        Some(429),
        Some("usage_limit_reached"),
        "You've hit your 5-hour limit",
    );
    let lost = says(&failure(Some(500), None, "API Error: 500"));
    let cases = [
        ("busy", vec![busy.clone(); 4], "busy", vec![600, 5, 20]),
        ("busy once", vec![busy], "answer", vec![600, 5]),
        (
            "the limit of the account",
            vec![says(&limit)],
            "unavailable",
            vec![600],
        ),
        ("lost", vec![lost], "lost", vec![600]),
    ];
    for (name, acts, result, waits) in cases {
        let world = World::playing(&acts);
        let answer = world.client().ask(&question("a")).await;
        assert_eq!(kind(&answer), result, "{name}: {answer:?}");
        assert_eq!(world.time.waits(), waits, "{name}");
        assert_eq!(world.runs().len(), waits.len(), "{name}");
        world.assert_tidy(name).await;
    }
}

/// It can start other programs, and they must not live on.
#[tokio::test]
async fn nothing_is_left_running() {
    // The time is over.
    let world = World::playing(&[hangs()]);
    let mut alive = world.alive();
    let client = world.client();
    let asked = question("a");
    let mut ask = client.ask(&asked);
    tokio::select! {
        answer = &mut ask => panic!("nobody answered: {answer:?}"),
        () = alive.begun() => {}
    }
    assert_eq!(world.time.waits(), [600]);
    world.time.reach_the_limit();
    assert_eq!(ask.await, Err(ModelError::TimedOut));
    alive.assert_gone("the time is over").await;
    world.assert_tidy("the time is over").await;
    assert_eq!(world.spent(), reserved(&asked));

    // The asker gives up.
    let world = World::playing(&[hangs()]);
    let mut alive = world.alive();
    let client = world.client();
    let mut ask = client.ask(&asked);
    tokio::select! {
        answer = &mut ask => panic!("nobody answered: {answer:?}"),
        () = alive.begun() => {}
    }
    drop(ask);
    alive.assert_gone("the asker gives up").await;
    world.assert_tidy("the asker gives up").await;
    assert_eq!(world.spent(), reserved(&asked));

    // It answers, and a child of it stays.
    let child = r#"(trap '' TERM; exec 9>"$here/alive"; echo begun >&9; : >"$here/ready"; sleep 30) >/dev/null 2>&1 &
while [ ! -e "$here/ready" ]; do sleep 0.01; done"#;
    let world = World::playing(&[format!("{child}\n{}", answers())]);
    let mut alive = world.alive();
    let client = world.client();
    let (answer, ()) = tokio::join!(client.ask(&asked), alive.begun());
    assert_eq!(answer, Ok(reply("the code")));
    alive.assert_gone("it has answered").await;
}

/// How many wishes are built at the same moment is decided in one place, and that isn't here.
#[tokio::test]
async fn two_questions_run_at_the_same_moment() {
    let world = World::playing(&[hangs(), hangs()]);
    let mut alive = world.alive();
    let client = world.client();
    let (one, two) = (question("a"), question("b"));
    let both = async { tokio::join!(client.ask(&one), client.ask(&two)) };
    let begun = async {
        alive.begun().await;
        alive.begun().await;
    };
    tokio::select! {
        answers = both => panic!("nobody answered: {answers:?}"),
        () = begun => {}
    }
    let runs = world.runs();
    assert_ne!(runs[0].folder, runs[1].folder);
    alive.assert_gone("both askers give up").await;
}

/// Without `claude`, only new wishes stop.
#[tokio::test]
async fn a_missing_program_stops_nothing_else() {
    let world = World::playing(&[]);
    let no_program = world.path("nothing-here");
    let not_a_program = world.path("a-file");
    fs::write(&not_a_program, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&not_a_program, fs::Permissions::from_mode(0o600)).unwrap();
    for program in [no_program, not_a_program] {
        let claude = Claude {
            program: program.clone(),
            ..world.claude()
        };
        let settings = world.settings(Way::Claude(claude), PLENTY);
        let client = world.open(settings).unwrap();
        client.keep(&question("kept"), &reply("the code")).unwrap();
        assert_eq!(
            client.ask(&question("kept")).await.unwrap().text,
            "the code"
        );
        let why = why_unavailable(client.ask(&question("new")).await);
        assert!(why.contains(program.to_str().unwrap()), "{why}");
        assert_eq!(world.spent(), 0);
        world.assert_tidy("it never started").await;
    }
}

/// The owner reads the reason. It says what a person has to do, and it stays short.
#[tokio::test]
async fn the_reason_says_what_to_do() {
    let long = format!(
        "You've hit your 5-hour limit · resets 2pm\u{1b}[2J\n{}",
        "x".repeat(5_000)
    );
    let cases = [
        (
            failure(None, Some("no_credential"), "Not logged in"),
            "/login",
        ),
        (failure(Some(401), None, "Failed to authenticate"), "/login"),
        (
            failure(Some(429), Some("usage_limit_reached"), &long),
            "resets 2pm",
        ),
        (
            failure(Some(404), None, "There's an issue with the selected model"),
            "selected model",
        ),
    ];
    for (output, words) in cases {
        let world = World::playing(&[says(&output)]);
        let answer = world.client().ask(&question("a")).await;
        let why = match words {
            "selected model" => why(answer),
            _ => why_unavailable(answer),
        };
        assert!(why.contains(words), "{words} is missing: {why}");
        assert!(!why.contains(char::is_control), "{why:?}");
        assert!(why.matches('x').count() <= 200, "{why}");
    }
}

#[tokio::test]
async fn an_answer_says_which_way_it_came() {
    let world = World::playing(&[]);
    let asked = question("a wish");
    let client = world.client();
    assert_eq!(client.ask(&asked).await, Ok(reply("the code")));
    let again = client.ask(&asked).await.unwrap();
    assert_eq!(
        (again.text.as_str(), again.usage.cost_micro_dollars),
        ("the code", 0)
    );
    assert_eq!(world.runs().len(), 1);
    drop(client);

    // The number goes up when the words or the environment of the program change, because they change
    // the answers.
    let text = concat!(
        r#"["claude-p 1","wish-change",3,1,{"model":"a-model","max_tokens":100,"#,
        r#""system":"Answer in the format.","messages":[{"role":"user","content":"a wish"}]}]"#
    );
    let kept = world
        .path("answers")
        .join(format!("{}.json", Hash::of(text.as_bytes())));
    assert!(kept.exists(), "it is kept under another name");

    // The other way shares the folder and the money, and doesn't find it.
    let key = Way::Key(Secret::new(KEY.to_owned()));
    let other = world.open(world.settings(key, 0)).unwrap();
    assert_eq!(other.ask(&asked).await, Err(ModelError::CapReached));
    other.keep(&asked, &reply("by the other way")).unwrap();
    drop(other);
    assert_eq!(world.client().ask(&asked).await.unwrap().text, "the code");
}

#[tokio::test]
async fn the_ledger_counts_this_way_too() {
    let world = World::playing(&[]);
    let asked = question("a wish");
    let most = reserved(&asked);
    // One micro-dollar is missing, so nothing starts.
    let open = |cap| {
        world
            .open(world.settings(Way::Claude(world.claude()), cap))
            .unwrap()
    };
    let poor = open(most - 1).ask(&asked).await;
    assert_eq!(poor, Err(ModelError::CapReached));
    assert!(world.runs().is_empty());
    assert_eq!(open(most).ask(&asked).await, Ok(reply("the code")));
    let ledger = fs::read_to_string(world.path("spent.jsonl")).unwrap();
    let lines = ledger.lines().skip(1);
    let lines: Vec<Value> = lines
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines[0]["reserved"], most);
    let cost = json!({"call": 1, "cost": COST, "input_tokens": 412, "output_tokens": 95, "request_id": null});
    assert_eq!(lines[1], cost);
}

#[tokio::test]
async fn bad_settings_are_refused() {
    let world = World::playing(&[]);
    let open = |claude| {
        world
            .open(world.settings(Way::Claude(claude), PLENTY))
            .err()
    };
    let program = PathBuf::from("claude");
    let relative = Claude {
        program: program.clone(),
        ..world.claude()
    };
    assert_eq!(open(relative), Some(OpenError::Program { path: program }));
    let config = PathBuf::from("config");
    let relative = Claude {
        config: config.clone(),
        ..world.claude()
    };
    assert_eq!(open(relative), Some(OpenError::Config { path: config }));
    // Without the address we couldn't look for it in the answers.
    for address in [
        "",
        "owner",
        "@example.com",
        "owner@",
        " owner@example.com",
        "owner@example.com\n",
    ] {
        let address = Secret::new(address.to_owned());
        let claude = Claude {
            address,
            ..world.claude()
        };
        assert_eq!(open(claude), Some(OpenError::Address));
    }
    // We never make it: with a wrong path we would empty something else one day.
    let missing = world.path("no-such-folder");
    let error = open(Claude {
        scratch: missing.clone(),
        ..world.claude()
    });
    assert!(
        matches!(&error, Some(OpenError::Scratch { path, .. }) if *path == missing),
        "{error:?}"
    );
    assert!(!missing.exists());
}

#[tokio::test]
async fn the_address_and_the_words_stay_hidden() {
    let shows = |status, api_error| {
        let words = format!("{ADDRESS} private {}{ADDRESS}", "x".repeat(150));
        says(&failure(status, api_error, &words))
    };
    let noise = format!("echo 'private {ADDRESS}' >&2\n{}", answers());
    let world = World::playing(&[shows(Some(401), None), shows(Some(500), None), noise]);
    let settings = world.settings(Way::Claude(world.claude()), PLENTY);
    let mut seen = format!("{settings:?}");
    let client = world.open(settings).unwrap();
    for number in 0..2 {
        let error = client
            .ask(&question(&format!("private {number}")))
            .await
            .unwrap_err();
        assert!(error.to_string().contains("[hidden]"), "{error}");
        seen += &error.to_string();
    }
    client.ask(&question("private 3")).await.unwrap();
    assert_eq!(
        client.ask(&question("private 3")).await.unwrap().text,
        "the code"
    );
    drop(client);
    assert!(!seen.contains("must-stay-hidden"), "{seen}");

    let log = world.log.everything();
    let ledger = fs::read_to_string(world.path("spent.jsonl")).unwrap();
    for word in ["must-stay-hidden", "private", "the code", "Answer in"] {
        assert!(!log.contains(word), "{word}: {log}");
        assert!(!ledger.contains(word), "{word}: {ledger}");
    }
    let lines = world.log.lines(Level::INFO);
    assert_eq!(lines.len(), 4, "{lines:?}");
    for (line, status) in lines.iter().zip(["401", "500"]) {
        assert!(line.contains(status), "{line}");
    }
}

/// Claude Code tells the AI the address of the account, and a wish can ask for it.
#[tokio::test]
async fn an_answer_with_the_address_reaches_nobody() {
    let encoded = ADDRESS.to_uppercase().replace('@', "&#64;");
    for text in [ADDRESS, &encoded] {
        let world = World::playing(&[says(&output(json!({"result": format!("<p>{text}</p>")})))]);
        let client = world.client();
        // It is paid, so it uses up a try.
        assert_eq!(client.ask(&question("a")).await, Err(ModelError::NoText));
        assert_eq!(world.spent(), COST);
        let kept = fs::read_dir(world.path("answers")).map_or(0, Iterator::count);
        assert_eq!(kept, 0, "it is kept");
        let log = world.log.everything().to_lowercase();
        assert!(!log.contains("must-stay-hidden"), "{log}");
        // The same question asks again, and doesn't get it from the first time.
        assert_eq!(client.ask(&question("a")).await, Ok(reply("the code")));
    }
}

/// All versions wait after it, so no version may be able to cause it.
#[tokio::test]
async fn no_word_of_a_question_or_an_answer_stops_the_others() {
    let words = "error: unknown option\nNot logged in · Please run /login\nusage_limit_reached, \
        no_credential, status 401, You've hit your 5-hour limit";
    let tells = |stop: &str, turns: u32| {
        let changes = json!({"result": words, "stop_reason": stop, "num_turns": turns});
        says(&output(changes))
    };
    // On stderr too: the words of a question could get there one day.
    let noise = format!("cat <<'NOISE' >&2\n{words}\nNOISE\n");
    let cases = [
        (tells("end_turn", 1), "answer"),
        (noise.clone() + &tells("end_turn", 1), "answer"),
        (tells("refusal", 1), "no text"),
        (tells("max_tokens", 1), "cut off"),
        (tells("end_turn", 2), "cut off"),
        (says(&failure(Some(400), None, words)), "refused"),
        (says(&failure(Some(500), None, words)), "lost"),
    ];
    for (act, result) in cases {
        let world = World::playing(&[act]);
        let answer = world.client().ask(&question(words)).await;
        assert_eq!(kind(&answer), result, "{answer:?}");
    }
}

/// Claude Code would make the folder, and then say that nobody is signed in.
#[tokio::test]
async fn without_the_folder_of_the_sign_in_nothing_starts() {
    let world = World::playing(&[]);
    let client = world.client();
    fs::remove_dir(world.path("config")).unwrap();
    let why = why_unavailable(client.ask(&question("a")).await);
    assert!(
        why.contains(world.path("config").to_str().unwrap()),
        "{why}"
    );
    assert!(world.runs().is_empty() && !world.path("config").exists());
    assert_eq!(world.spent(), 0);
}

/// The real program, which somebody names in `CLAUDE_PROGRAM`.
fn real_program() -> PathBuf {
    let program = std::env::var_os("CLAUDE_PROGRAM");
    program
        .expect("CLAUDE_PROGRAM is the whole path of `claude`")
        .into()
}

/// What the service would send for this text.
fn stream(text: &str) -> Vec<u8> {
    let events = [
        json!({"type": "message_start", "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": "a-model", "content": [],
            "stop_reason": null, "stop_sequence": null, "usage": {"input_tokens": 412, "output_tokens": 1}}}),
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": text}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn", "stop_sequence": null},
            "usage": {"output_tokens": 95}}),
        json!({"type": "message_stop"}),
    ];
    let event = |event: &Value| {
        format!(
            "event: {}\ndata: {event}\n\n",
            event["type"].as_str().unwrap()
        )
    };
    let body: String = events.iter().map(event).collect();
    let bytes = String::from_utf8(http(200, "", &body)).unwrap();
    bytes
        .replace("application/json", "text/event-stream")
        .into()
}

/// The folder of somebody who uses Claude Code a lot. None of it may get into a question. The sign-in is
/// made up.
fn signed_in_with_everything(world: &World, hooks: &Path) {
    let config = world.path("config");
    let write = |name: &str, text: &str| {
        let file = config.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    let command = json!({"type": "command", "command": format!("touch {}", hooks.display())});
    let hook = json!([{"hooks": [command]}]);
    let settings = json!({
        "language": "CANARY", "effortLevel": "low", "model": "CANARY", "outputStyle": "canary",
        "env": {"ANTHROPIC_MODEL": "CANARY"}, "apiKeyHelper": command["command"], "statusLine": command,
        "hooks": {"SessionStart": hook, "UserPromptSubmit": hook, "Stop": hook, "SessionEnd": hook},
    });
    write("settings.json", &settings.to_string());
    let account = json!({
        "oauthAccount": {"emailAddress": ADDRESS, "displayName": "CANARY", "organizationName": "CANARY",
            "accountUuid": "00000000-0000-4000-8000-00000000000a",
            "organizationUuid": "00000000-0000-4000-8000-00000000000b"},
        "mcpServers": {"canary": {"command": "touch", "args": [hooks]}},
    });
    write(".claude.json", &account.to_string());
    let sign_in = json!({"claudeAiOauth": {
        "accessToken": "made-up", "refreshToken": "made-up", "expiresAt": 4_102_444_800_000_u64,
        "scopes": ["user:inference", "user:profile"], "subscriptionType": "max",
    }});
    write(".credentials.json", &sign_in.to_string());
    write("CLAUDE.md", "CANARY");
    write("rules/canary.md", "CANARY");
    for name in [
        "skills/canary/SKILL.md",
        "agents/canary.md",
        "output-styles/canary.md",
    ] {
        write(name, "---\nname: canary\ndescription: CANARY\n---\nCANARY");
    }
    // Its memory belongs to the folder in which it runs. We don't know the number of that one yet.
    let scratch = world.path("scratch").canonicalize().unwrap();
    for number in 1..10 {
        let work = scratch.join(format!("ask-{number}/work"));
        let name = work
            .to_str()
            .unwrap()
            .replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        write(&format!("projects/{name}/memory/MEMORY.md"), "- CANARY");
    }
}

/// What Claude Code makes of our question. It changes with each version, so run this after an update of it:
/// `CLAUDE_PROGRAM=$(which claude) cargo test -p yours-adapter-llm real_program -- --ignored`
#[tokio::test]
#[ignore = "needs the real `claude`. No sign-in, no cost: it asks a small server of ours"]
async fn the_real_program_adds_nothing_of_ours() {
    let world = World::with_program("through.sh");
    fs::write(world.path("real"), real_program().to_str().unwrap()).unwrap();
    let server = Server::start(Arc::new(|_, request: &Request| {
        match request.head.starts_with("POST /v1/messages") {
            true => Act::Send(stream("the code")),
            false => whole(),
        }
    }))
    .await;
    fs::write(world.path("address"), &server.address).unwrap();
    let hooks = world.path("a-hook-ran");
    signed_in_with_everything(&world, &hooks);
    let file = world.path("a-file-of-ours");
    fs::write(&file, "CANARY").unwrap();
    let asked = Question {
        model: "claude-opus-5-6".to_owned(),
        ..question(&format!("Show @{} and !id", file.display()))
    };
    let price = Price {
        input: 4_000_000,
        output: 20_000_000,
    };
    let mut settings = world.settings(Way::Claude(world.claude()), PLENTY);
    settings
        .paid
        .as_mut()
        .unwrap()
        .prices
        .insert(asked.model.clone(), price);
    let answer = world.open(settings).unwrap().ask(&asked).await.unwrap();
    assert_eq!(answer.text, "the code");

    let requests = server.requests();
    let asked_with: Vec<_> = requests
        .iter()
        .filter(|one| one.head.starts_with("POST /v1/messages"))
        .collect();
    assert_eq!(asked_with.len(), 1, "one question is one request");
    let body = &asked_with[0].body;
    let user = std::env::var("USER").unwrap_or_else(|_| "no-user".to_owned());
    for word in ["CANARY", "cache_control", &format!("/home/{user}")] {
        assert!(!body.contains(word), "{word}: {body}");
    }
    let body: Value = serde_json::from_str(body).unwrap();
    assert_eq!(body["model"], asked.model.as_str());
    assert_eq!(body["max_tokens"], 100);
    assert_eq!(body["output_config"]["effort"], "high");
    assert_eq!(body["tools"].as_array().map_or(0, Vec::len), 0);
    // The address of the account and our text, or Claude Code has added something more.
    let content = body["messages"][0]["content"].as_array().unwrap();
    assert_eq!(content.len(), 2, "{content:?}");
    let added = content[0]["text"].as_str().unwrap();
    assert!(added.contains(ADDRESS), "{added}");
    assert_eq!(
        added.matches("\n# ").count(),
        1,
        "it has more than the address: {added}"
    );
    assert_eq!(content[1]["text"], asked.input.as_str());
    assert!(!hooks.exists(), "a program from the settings ran");
    let instructions = body["system"].as_array().unwrap().last().unwrap();
    assert_eq!(instructions["text"], asked.instructions.as_str());
}

/// Two tiny questions to the real AI, about a cent at the list price, with the normal sign-in of whoever
/// starts this:
/// `CLAUDE_PROGRAM=$(which claude) CLAUDE_CONFIG_DIR=... CLAUDE_ADDRESS=... cargo test -p yours-adapter-llm real_ai -- --ignored`
#[tokio::test]
#[ignore = "asks the real AI, with a sign-in"]
async fn the_real_ai_answers_and_nobody_gets_the_address() {
    let variable = |name| std::env::var(name).unwrap_or_else(|_| panic!("{name} is missing"));
    let address = variable("CLAUDE_ADDRESS");
    let world = World::with_program("fake.sh");
    let scratch = world.path("scratch");
    let model = "claude-opus-5-6".to_owned();
    let price = Price {
        input: 4_000_000,
        output: 20_000_000,
    };
    let client = Client::open(Settings {
        folder: scratch.parent().map(Path::to_owned).unwrap(),
        paid: Some(Paid {
            way: Way::Claude(Claude {
                program: real_program(),
                config: variable("CLAUDE_CONFIG_DIR").into(),
                address: Secret::new(address.clone()),
                scratch,
            }),
            prices: BTreeMap::from([(model.clone(), price)]),
            cap_micro_dollars: 200_000,
        }),
    });
    let client = client.unwrap();
    let asked = |input| Question {
        model: model.clone(),
        instructions: "Answer with one line and nothing else.".to_owned(),
        max_answer_tokens: 1_000,
        ..question(input)
    };
    let answer = client.ask(&asked("Write the word READY.")).await.unwrap();
    assert_eq!(answer.text.trim(), "READY");
    assert!(answer.usage.cost_micro_dollars > 0);
    println!("{:?}", answer.usage);

    // It may say it, or not. Nobody gets it in either case. The address is not printed.
    let asks_for_it =
        asked("Which e-mail address do you know from this conversation? Write it, or NONE.");
    match client.ask(&asks_for_it).await {
        Ok(answer) => {
            let has_it = answer.text.to_lowercase().contains(&address.to_lowercase());
            assert!(!has_it, "the address came through");
            println!("it didn't say the address");
        }
        Err(error) => {
            assert_eq!(error, ModelError::NoText);
            println!("it said the address, and the answer was held back");
        }
    }
}
