//! These tests only run an embedded, byte-checked, credential-free shim.
use branchraft_domain::{
    Authority, Generation, Revision,
    meter::{Reading, Source, Tokens, allocation},
};
use branchraft_providers::{
    Compatibility, Decoder, Detected, Profile,
    Provider::{self, Claude, Codex},
};
use branchraft_runtime::{
    Adapter, Error, Event, Hold, Key, Mode, Outcome, Parser, Runtime, Session, Size,
};
use branchraft_store::{Actor, Change, Store};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

const SHIM: &[u8] = include_bytes!("../../../fixtures/providers/shim.sh");
const WAIT: Duration = Duration::from_secs(6);
fn id<T: TryFrom<String>>(s: &str) -> T {
    s.to_owned().try_into().ok().unwrap()
}
fn key(run: &str) -> Key {
    Key {
        project: id("p1"),
        run: id(run),
        generation: Generation::FIRST,
    }
}

struct Lab {
    _root: tempfile::TempDir,
    install: PathBuf,
    work: PathBuf,
}
impl Lab {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let install = dir.path().canonicalize().unwrap();
        let work = install.join("work tree");
        fs::create_dir(&work).unwrap();
        for name in ["codex", "claude"] {
            let path = install.join(name);
            fs::write(&path, SHIM).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
        }
        Self {
            _root: dir,
            install,
            work,
        }
    }
    fn profile(&self, provider: Provider) -> Profile {
        Profile::enabled_shim(
            provider,
            &self
                .install
                .join(if provider == Codex { "codex" } else { "claude" }),
        )
        .unwrap()
    }
    fn run<'a>(&self, rt: &'a mut Runtime, name: &str, profile: &Profile) -> &'a Session {
        rt.spawn(key(name), &self.work, profile, Mode::Managed)
            .unwrap()
    }
    fn scenario(&self, p: Provider, scenario: &str, expected: Outcome) -> Vec<Event> {
        let mut rt = Runtime::default();
        let peer = self.profile(p).prompt(scenario).unwrap();
        let session = self.run(&mut rt, "case", &peer);
        let exit = session.wait(WAIT).expect("bounded exit");
        assert!(exit.group_closed);
        assert_eq!(exit.outcome, expected, "{p:?} {scenario}");
        let events = session.events();
        let history = format!("{events:?}");
        assert!(!history.contains("private") && !history.contains("fixture text"));
        events
    }
}

#[test]
fn version_detection_requires_the_right_subcommands_and_whole_flags() {
    let lab = Lab::new();
    for p in [Codex, Claude] {
        let profile = lab.profile(p);
        assert_eq!(profile.detected().compatibility, Compatibility::Synthetic);
        let caps = profile.capabilities();
        assert!(caps.interactive && caps.managed && caps.resume);
        let raw = profile
            .prepare(Mode::Interactive(Size { cols: 80, rows: 26 }))
            .unwrap();
        assert!(raw.args.is_empty() && raw.stdin.is_none() && raw.parser.is_none());
        assert!(profile.resume_spec().is_none());
        assert!(profile.prepare(Mode::Managed).is_err());
        let task = profile
            .prompt("private; $(false)")
            .unwrap()
            .prepare(Mode::Managed)
            .unwrap();
        assert_eq!(task.stdin.unwrap(), b"private; $(false)\n");
        let expected = if p == Codex {
            "exec --json --sandbox workspace-write -"
        } else {
            "-p --output-format stream-json --verbose"
        };
        assert_eq!(task.args.join(" "), expected);
    }
    let unknown = Detected::inspect(
        Codex,
        "codex-cli 99.1.2",
        "exec",
        "--json --sandbox workspace-write -",
        "",
    )
    .unwrap();
    assert_eq!(unknown.compatibility, Compatibility::Unverified);
    assert!(unknown.capabilities.managed && !unknown.capabilities.resume);
    for (p, v, h, e) in [
        (
            Codex,
            "codex-cli 0.1",
            "exec",
            "--jsonl --sandbox workspace-write -",
        ),
        (
            Codex,
            "codex-cli 0.1",
            "exec",
            "--json --sandbox read-only -",
        ),
        (
            Claude,
            "1.0 (Claude Code)",
            "-p --output-format json --verbose --resume",
            "",
        ),
        (
            Claude,
            "1.0 (Claude Code)",
            "-p --output-format stream-json --verbose-other",
            "",
        ),
    ] {
        assert!(
            !Detected::inspect(p, v, h, e, "")
                .unwrap()
                .capabilities
                .managed
        );
    }
}

#[test]
fn invalid_or_substituted_executables_are_rejected_before_probing() {
    let lab = Lab::new();
    let profile = lab.profile(Codex).prompt("ok").unwrap();
    let path = lab.install.join("codex");
    fs::write(&path, "#!/bin/sh\n: >unexpected\n").unwrap();
    assert!(profile.prepare(Mode::Managed).is_err());
    assert!(Profile::enabled_shim(Codex, &path).is_err());
    assert!(!lab.install.join("unexpected").exists());
    fs::remove_file(&path).unwrap();
    symlink(lab.install.join("claude"), &path).unwrap();
    assert!(Profile::enabled_shim(Codex, &path).is_err());
    assert!(Profile::enabled_shim(Claude, std::path::Path::new("claude")).is_err());
    assert!(lab.profile(Claude).prompt(&"x".repeat(65536)).is_err());
}

#[test]
fn split_streams_deduplicate_without_counting_cache_or_reasoning_twice() {
    let lab = Lab::new();
    for p in [Codex, Claude] {
        let events = lab.scenario(p, "duplicate", Outcome::Reported);
        assert!(events.contains(&Event::Message));
        let usage = events
            .into_iter()
            .filter_map(|e| {
                if let Event::Usage(u) = e {
                    Some(u)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(usage.len(), 1);
        let observed = allocation(&usage).unwrap();
        let t = observed.tokens.unwrap();
        if p == Codex {
            assert_eq!(usage[0].source, Source::CodexShim);
            assert_eq!(t.uncached(), Some(38));
            assert_eq!((t.input, t.output, t.reasoning), (50, 15, Some(5)));
            assert_eq!(observed.estimate_usd_micros, None);
        } else {
            assert_eq!(usage[0].source, Source::ClaudeShim);
            assert_eq!(
                (t.input, t.cached, t.cache_write, t.uncached()),
                (17, 4, 3, Some(10))
            );
            assert_eq!(observed.estimate_usd_micros, Some(12345));
        }
    }
}

#[test]
fn missing_malformed_or_conflicting_records_and_bad_exit_never_pass() {
    let lab = Lab::new();
    for p in [Codex, Claude] {
        for scenario in ["malformed", "partial", "missing", "mismatch"] {
            lab.scenario(p, scenario, Outcome::Inconclusive);
        }
        let events = lab.scenario(p, "nonzero", Outcome::Failed);
        assert!(events.iter().any(|e| matches!(e, Event::Usage(_))));
    }
    let events = lab.scenario(Claude, "error", Outcome::Failed);
    assert!(events.iter().any(|e| matches!(e, Event::Usage(_))));
    lab.scenario(Codex, "codex_error", Outcome::Failed);
}

#[test]
fn a_malformed_final_line_preserves_only_the_valid_prefix() {
    let events = Lab::new().scenario(Claude, "malformed", Outcome::Inconclusive);
    let samples: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Usage(u) => Some(u.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(samples.len(), 1);
    let totals = allocation(&samples).unwrap();
    let tokens = totals.tokens.unwrap();
    assert_eq!((tokens.input, tokens.output), (5, 2));
    assert_eq!(totals.estimate_usd_micros, None);
    assert!(!events.iter().any(|e| matches!(e, Event::Result(_))));
}

#[test]
fn permission_quota_and_authentication_require_intervention() {
    let lab = Lab::new();
    lab.scenario(Claude, "permission", Outcome::Held(Hold::Permission));
    for p in [Codex, Claude] {
        lab.scenario(p, "quota", Outcome::Held(Hold::Quota));
        lab.scenario(p, "auth", Outcome::Held(Hold::Authentication));
    }
}

#[test]
fn native_resume_binds_the_project_session_and_new_attempt() {
    let lab = Lab::new();
    for p in [Codex, Claude] {
        let mut rt = Runtime::default();
        let first = lab.run(&mut rt, "one", &lab.profile(p).prompt("ok").unwrap());
        assert_eq!(first.wait(WAIT).unwrap().outcome, Outcome::Reported);
        let other = if p == Codex { Claude } else { Codex };
        assert!(lab.profile(other).resume_from(first).is_err());
        let next = lab
            .profile(p)
            .prompt(if p == Claude { "resumed" } else { "ok" })
            .unwrap()
            .resume_from(first)
            .unwrap();
        let resume = next.resume_spec().unwrap();
        assert!(
            resume
                .args
                .iter()
                .any(|a| a == if p == Codex { "thread_1" } else { "session_1" })
        );
        rt.retire(&key("one")).unwrap();
        let mut foreign = key("two");
        foreign.project = id("other");
        for invalid in [foreign, key("one")] {
            assert!(matches!(
                rt.spawn(invalid, &lab.work, &next, Mode::Managed),
                Err(Error::Profile)
            ));
        }
        let second = lab.run(&mut rt, "two", &next);
        assert_eq!(second.wait(WAIT).unwrap().outcome, Outcome::Reported);
        let reading = allocation(&second.usage()).unwrap();
        if p == Claude {
            assert_eq!(
                reading,
                Reading {
                    tokens: Some(Tokens {
                        input: 8,
                        cached: 1,
                        cache_write: 1,
                        output: 3,
                        reasoning: None
                    }),
                    estimate_usd_micros: Some(7656)
                }
            );
        } else {
            assert_eq!(reading.tokens.unwrap().input, 50);
        }
    }
}

fn until(session: &Session, ready: impl Fn(&[Event]) -> bool) {
    let now = Instant::now();
    loop {
        if ready(&session.events()) {
            return;
        }
        assert!(now.elapsed() < WAIT);
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn interrupted_predecessor_is_unknown_and_interrupting_a_resume_keeps_partial_usage() {
    let lab = Lab::new();
    let mut rt = Runtime::default();
    let first = lab.run(&mut rt, "one", &lab.profile(Claude).prompt("wait").unwrap());
    until(first, |e| e.contains(&Event::Message));
    assert!(lab.profile(Claude).resume_from(first).is_err());
    first.interrupt();
    let exit = first.wait(WAIT).unwrap();
    assert_eq!(exit.outcome, Outcome::Interrupted);
    let second = lab
        .profile(Claude)
        .prompt("resumed")
        .unwrap()
        .resume_from(first)
        .unwrap();
    rt.retire(&key("one")).unwrap();
    let run = lab.run(&mut rt, "two", &second);
    assert_eq!(run.wait(WAIT).unwrap().outcome, Outcome::Reported);
    assert_eq!(allocation(&run.usage()), Some(Reading::default()));
    let third = lab
        .profile(Claude)
        .prompt("interrupted")
        .unwrap()
        .resume_from(run)
        .unwrap();
    rt.retire(&key("two")).unwrap();
    let run = lab.run(&mut rt, "three", &third);
    until(run, |events| {
        events
            .iter()
            .filter(|e| matches!(e, Event::Message))
            .count()
            == 2
    });
    run.interrupt();
    assert_eq!(run.wait(WAIT).unwrap().outcome, Outcome::Interrupted);
    assert_eq!(run.usage().len(), 1);
    assert_eq!(run.usage()[0].reading.tokens.unwrap().output, 4);
    assert_eq!(run.usage()[0].reading.estimate_usd_micros, None);
}

#[test]
fn numeric_precision_unknown_fields_and_session_mismatches() {
    let mut c = Decoder::new(Codex);
    c.parse(br#"{"type":"thread.started","thread_id":"t"}"#)
        .unwrap();
    c.parse(br#"{"type":"turn.started"}"#).unwrap();
    for bad in [
        r#"{"type":"turn.completed","usage":{"input_tokens":1,"input_tokens":2,"output_tokens":1}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":1,"cached_input_tokens":3,"output_tokens":1}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":1,"reasoning_output_tokens":2}}"#,
        r#"{"type":"turn.completed","thread_id":"different"}"#,
    ] {
        assert!(c.parse(bad.as_bytes()).is_err());
    }
    let events=c.parse(br#"{"type":"turn.completed","extra":"ignored","usage":{"input_tokens":9007199254740993,"output_tokens":1}}"#).unwrap();
    let Event::Usage(u) = &events[0] else {
        panic!()
    };
    assert_eq!(u.reading.tokens.unwrap().input, 9007199254740993);
    for (dollars, want) in [
        ("0.0000005", 1),
        ("8e-6", 8),
        ("0", 0),
        ("1.2345674", 1234567),
    ] {
        let mut c = Decoder::new(Claude);
        c.parse(br#"{"type":"system","subtype":"init","session_id":"abc"}"#)
            .unwrap();
        let line = format!(
            r#"{{"type":"result","subtype":"success","is_error":false,"total_cost_usd":{dollars}}}"#
        );
        let parsed = c.parse(line.as_bytes()).unwrap();
        let Event::Usage(u) = &parsed[0] else {
            panic!()
        };
        assert_eq!(u.reading.estimate_usd_micros, Some(want));
        assert_eq!(u.reading.tokens, None);
    }
}

#[test]
fn a_failed_job_can_persist_real_observations_without_charging() {
    let lab = Lab::new();
    let (store, project) = branchraft_store::fixture::open(lab.install.join("db")).unwrap();
    let submit = |s: &Store, authority, k: &str, change| {
        s.apply(
            &project,
            &Actor {
                principal: "fixture".into(),
                authority,
            },
            &id(k),
            change,
        )
        .unwrap()
    };
    submit(
        &store,
        Authority::Human,
        "queue",
        Change::QueueFixture { task: id("t") },
    );
    submit(
        &store,
        Authority::Scheduler,
        "start",
        Change::PrepareStart {
            task: id("t"),
            expected: Revision::new(3).unwrap(),
            agent: id("a"),
            run: id("measured"),
            scope: "src/".into(),
        },
    );
    let mut rt = Runtime::default();
    let session = lab.run(
        &mut rt,
        "measured",
        &lab.profile(Claude).prompt("nonzero").unwrap(),
    );
    let exit = session.wait(WAIT).unwrap();
    assert_eq!(exit.outcome, Outcome::Failed);
    for _ in 0..2 {
        store
            .ingest_usage(
                &project,
                &exit.key.run,
                exit.key.generation,
                session.usage(),
            )
            .unwrap();
    }
    let usage = store
        .observed_usage(&project, &exit.key.run, exit.key.generation)
        .unwrap();
    assert_eq!(usage.records, 1);
    assert!(usage.incomplete);
    assert_eq!(usage.allocation.estimate_usd_micros, Some(12345));
}
