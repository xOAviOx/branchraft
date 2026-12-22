use branchraft_domain::Generation;
use branchraft_providers::fixture::{Fixture, Scenario};
use branchraft_runtime::{
    Adapter, Error, Event, Frame, Hold, Key, Mode, Outcome, Runtime, Size, Viewer,
};
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};
use tempfile::tempdir;

const SIZE: Size = Size { cols: 80, rows: 24 };
const WAIT: Duration = Duration::from_secs(5);
fn key(name: &str) -> Key {
    Key {
        project: "project".to_string().try_into().unwrap(),
        run: name.to_owned().try_into().unwrap(),
        generation: Generation::FIRST,
    }
}
fn fixture(scenario: Scenario) -> Fixture {
    Fixture::approved(
        Path::new(env!("CARGO_BIN_EXE_branchraft-fixture-cli")),
        scenario,
    )
    .unwrap()
}
fn until(mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < WAIT, "fixture timed out");
        thread::sleep(Duration::from_millis(5));
    }
}
fn visible(v: &Viewer, text: &str) {
    until(|| v.screen().text.contains(text))
}

#[test]
fn independent_terminals_resize_transfer_and_reconnect() {
    let dir = tempdir().unwrap();
    let mut rt = Runtime::default();
    let f = fixture(Scenario::Normal);
    let (a, b) = (key("a"), key("b"));
    for k in [&a, &b] {
        rt.spawn(k.clone(), dir.path(), &f, Mode::Interactive(SIZE))
            .unwrap();
    }
    assert!(matches!(
        rt.spawn(a.clone(), dir.path(), &f, Mode::Interactive(SIZE)),
        Err(Error::Busy)
    ));
    let first = rt.get(&a).unwrap();
    let second = rt.get(&b).unwrap();
    let v = first.attach().unwrap();
    let w = first.attach().unwrap();
    let other = second.attach().unwrap();
    visible(&v, "size 80x24");
    visible(&other, "ready");
    assert!(v.screen().text.contains("こんにちは 🦀"));
    let old = v.foreground().unwrap();
    let separate = other.foreground().unwrap();
    assert_eq!(other.input(&old, 1, b"forbidden\n"), Err(Error::Lease));
    let text = "blue 界🦀\n";
    assert_eq!(v.input(&old, 1, text.as_bytes()), Ok(text.len()));
    assert_eq!(v.input(&old, 1, text.as_bytes()), Err(Error::Sequence));
    visible(&w, "echo blue 界🦀");
    assert!(!other.screen().text.contains("blue"));
    let current = w.foreground().unwrap();
    assert_eq!(v.input(&old, 2, b"forbidden\n"), Err(Error::Lease));
    assert_eq!(w.resize(&old, SIZE), Err(Error::Lease));
    let size = Size { cols: 96, rows: 30 };
    w.resize(&current, size).unwrap();
    w.input(&current, 1, b"size\n").unwrap();
    visible(&v, "size 96x30");
    assert_eq!(v.screen().size, size);
    w.input(&current, 2, b"alt\n").unwrap();
    visible(&w, "alternate 界");
    assert!(v.screen().alternate);
    w.input(&current, 3, b"back\n").unwrap();
    visible(&v, "back");
    assert!(!v.screen().alternate);
    w.input(&current, 4, b"delay\n").unwrap();
    drop(v);
    drop(w);
    other.input(&separate, 1, b"green\n").unwrap();
    visible(&other, "echo green");
    let mut reconnected = first.attach().unwrap();
    visible(&reconnected, "continued");
    let Some(Frame::Redraw(screen)) = reconnected.poll() else {
        panic!("missing redraw")
    };
    assert!(screen.partial);
    assert!(!screen.text.contains("green") && !screen.text.contains("forbidden"));
    assert_eq!(screen.text.matches("echo blue").count(), 1);
    assert!(reconnected.poll().is_none());
    assert_eq!(reconnected.input(&current, 5, b"quit\n"), Err(Error::Lease));
    let lease = reconnected.foreground().unwrap();
    reconnected.input(&lease, 1, b"quit\n").unwrap();
    other.input(&separate, 2, b"quit\n").unwrap();
    for k in [&a, &b] {
        let exit = rt.get(k).unwrap().wait(WAIT).unwrap();
        assert_eq!(exit.outcome, Outcome::InteractiveExit, "{exit:?}");
        assert!(exit.group_closed);
        assert_eq!(rt.retire(k).unwrap(), exit);
        assert!(rt.get(k).is_none());
    }
    assert_eq!(
        reconnected.input(&lease, 2, b"ignored\n"),
        Err(Error::Closed)
    );
}

#[test]
fn managed_evidence_and_exit_must_agree() {
    use Scenario::*;
    let dir = tempdir().unwrap();
    let mut rt = Runtime::default();
    for (scenario, want) in [
        (Normal, Outcome::Reported),
        (Split, Outcome::Reported),
        (Codex, Outcome::Reported),
        (Claude, Outcome::Reported),
        (Permission, Outcome::Held(Hold::Permission)),
        (Quota, Outcome::Held(Hold::Quota)),
        (Missing, Outcome::Inconclusive),
        (Malformed, Outcome::Inconclusive),
        (Partial, Outcome::Inconclusive),
        (Oversized, Outcome::Inconclusive),
        (Error, Outcome::Failed),
        (Nonzero, Outcome::Failed),
        (Diagnostics, Outcome::Reported),
        (Scope, Outcome::Failed),
        (Shipping, Outcome::Reported),
    ] {
        let k = key("job");
        let run = rt
            .spawn(k.clone(), dir.path(), &fixture(scenario), Mode::Managed)
            .unwrap();
        assert!(run.attach().is_err());
        let exit = run.wait(WAIT).unwrap();
        assert_eq!(exit.outcome, want, "{scenario:?} {exit:?}");
        assert_eq!(exit.code, Some(if scenario == Nonzero { 7 } else { 0 }));
        assert!(exit.group_closed);
        match scenario {
            Normal | Split => assert_eq!(run.usage()[0].reading.tokens.unwrap().output, 3),
            Codex => assert_eq!(run.usage()[0].reading.tokens.unwrap().cached, 4),
            Claude => assert_eq!(run.usage()[0].id.as_str(), "resp_2"),
            Diagnostics => {
                assert!(exit.stderr_bytes > 128 * 1024);
                assert!(!format!("{exit:?}{:?}", run.events()).contains("canary"));
            }
            _ => {}
        }
        assert_eq!(rt.retire(&k).unwrap(), exit);
    }
}

#[test]
fn stop_overrides_a_report_and_does_not_delete_work() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("work.txt");
    fs::write(&path, "unsaved").unwrap();
    for scenario in [Scenario::Timeout, Scenario::Interrupted] {
        let mut rt = Runtime::default();
        let run = rt
            .spawn(key("job"), dir.path(), &fixture(scenario), Mode::Managed)
            .unwrap();
        let expected = if scenario == Scenario::Timeout {
            Event::Started
        } else {
            Event::Result(true)
        };
        until(|| run.events().contains(&expected));
        assert!(run.wait(Duration::from_millis(20)).is_none());
        run.interrupt();
        let exit = run.stop().unwrap();
        assert_eq!(exit.outcome, Outcome::Interrupted);
        assert!(
            exit.group_closed && !exit.escalated && exit.signal.is_some(),
            "{exit:?}"
        );
        assert_eq!(run.stop().unwrap(), exit);
        assert_eq!(fs::read_to_string(&path).unwrap(), "unsaved");
    }
}
fn output(viewer: &mut Viewer) -> Vec<u8> {
    let mut bytes = Vec::new();
    while let Some(frame) = viewer.poll() {
        let Frame::Output { bytes: part, .. } = frame else {
            panic!("unexpected redraw")
        };
        assert!(part.len() <= 16384);
        bytes.extend(part);
    }
    bytes
}

#[test]
fn queries_go_only_to_the_current_writer_and_never_replay() {
    let dir = tempdir().unwrap();
    let mut rt = Runtime::default();
    let session = rt
        .spawn(
            key("tty"),
            dir.path(),
            &fixture(Scenario::Normal),
            Mode::Interactive(SIZE),
        )
        .unwrap();
    let mut a = session.attach().unwrap();
    let mut b = session.attach().unwrap();
    visible(&a, "size 80x24");
    let lease = a.foreground().unwrap();
    assert!(matches!(a.poll(), Some(Frame::Redraw(_))));
    assert!(matches!(b.poll(), Some(Frame::Redraw(_))));
    a.input(&lease, 1, b"query\nunsafe-output\n").unwrap();
    visible(&a, "filtered");
    let writer = String::from_utf8(output(&mut a)).unwrap();
    let observer = String::from_utf8(output(&mut b)).unwrap();
    assert!(writer.contains("\x1b[6n"));
    assert!(!observer.contains('\x1b'));
    for text in [&writer, &observer] {
        assert!(text.contains("filtered"));
        assert!(
            !text.contains("hidden-body") && !text.contains("private") && !text.contains("]52")
        );
    }
    a.input(&lease, 2, b"query\n").unwrap();
    until(|| a.screen().text.matches("queried").count() == 2);
    let switched = b.foreground().unwrap();
    assert!(!output(&mut a).contains(&27));
    assert!(!output(&mut b).contains(&27));
    b.blur();
    assert_eq!(b.input(&switched, 1, b"forbidden\n"), Err(Error::Lease));
    let mut c = session.attach().unwrap();
    let Some(Frame::Redraw(redraw)) = c.poll() else {
        panic!("expected snapshot")
    };
    assert!(!redraw.text.contains('\x1b'));
    assert!(c.poll().is_none());
    assert!(session.stop().unwrap().group_closed);
}

#[test]
fn slow_subscriber_resyncs_while_another_run_stays_interactive() {
    let dir = tempdir().unwrap();
    let mut rt = Runtime::default();
    let f = fixture(Scenario::Normal);
    let a = rt
        .spawn(key("a"), dir.path(), &f, Mode::Interactive(SIZE))
        .unwrap()
        .attach()
        .unwrap();
    let mut slow = rt.get(&key("a")).unwrap().attach().unwrap();
    let b = rt
        .spawn(key("b"), dir.path(), &f, Mode::Interactive(SIZE))
        .unwrap()
        .attach()
        .unwrap();
    visible(&slow, "ready");
    visible(&b, "ready");
    assert!(matches!(slow.poll(), Some(Frame::Redraw(_))));
    a.input(&a.foreground().unwrap(), 1, b"burst\n").unwrap();
    b.input(&b.foreground().unwrap(), 1, b"responsive\n")
        .unwrap();
    visible(&b, "echo responsive");
    visible(&a, "burst-end");
    let Some(Frame::Redraw(snapshot)) = slow.poll() else {
        panic!("slow viewer should resync")
    };
    assert!(snapshot.retained_bytes <= 128 * 1024 && snapshot.partial);
    assert!(snapshot.text.contains("burst-end"));
    drop(slow);
    drop(a);
    let resumed = rt.get(&key("a")).unwrap().attach().unwrap();
    assert_eq!(resumed.screen().retained_bytes, 0);
    assert!(resumed.screen().text.contains("burst-end"));
}

#[test]
fn stop_escalates_for_owned_group_and_preserves_work() {
    use nix::{errno::Errno, sys::signal::kill, unistd::Pid};
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("draft"), "local changes").unwrap();
    let mut rt = Runtime::default();
    let session = rt
        .spawn(
            key("tree"),
            dir.path(),
            &fixture(Scenario::Normal),
            Mode::Interactive(SIZE),
        )
        .unwrap();
    let viewer = session.attach().unwrap();
    visible(&viewer, "ready");
    let lease = viewer.foreground().unwrap();
    viewer.input(&lease, 1, b"tree\n").unwrap();
    visible(&viewer, "descendant ");
    let pid = viewer
        .screen()
        .text
        .lines()
        .find_map(|line| {
            line.strip_prefix("descendant ")
                .and_then(|n| n.parse::<i32>().ok())
        })
        .unwrap();
    assert_eq!(kill(Pid::from_raw(pid), None), Ok(()));
    let start = Instant::now();
    let exit = session.stop().unwrap();
    assert!(exit.escalated && exit.group_closed, "{exit:?}");
    assert!(start.elapsed() >= Duration::from_secs(5));
    assert_eq!(exit.outcome, Outcome::Interrupted);
    assert_eq!(kill(Pid::from_raw(pid), None), Err(Errno::ESRCH));
    assert_eq!(
        fs::read_to_string(dir.path().join("draft")).unwrap(),
        "local changes"
    );
}

#[test]
fn profile_size_and_capacity_fail_closed() {
    let dir = tempdir().unwrap();
    let mut rt = Runtime::default();
    let f = fixture(Scenario::Normal);
    assert!(f.capabilities().interactive && f.capabilities().managed && f.resume_spec().is_none());
    assert!(Fixture::approved(Path::new("branchraft-fixture-cli"), Scenario::Normal).is_err());
    assert!(Fixture::approved(Path::new("/bin/sh"), Scenario::Normal).is_err());
    assert!(matches!(
        rt.spawn(
            key("bad"),
            dir.path(),
            &f,
            Mode::Interactive(Size {
                cols: u16::MAX,
                rows: 1
            })
        ),
        Err(Error::Invalid)
    ));
    for name in ["one", "two", "three", "four"] {
        rt.spawn(key(name), dir.path(), &f, Mode::Interactive(SIZE))
            .unwrap();
    }
    assert!(matches!(
        rt.spawn(key("five"), dir.path(), &f, Mode::Managed),
        Err(Error::Busy)
    ));
    let first = rt.get(&key("one")).unwrap();
    let viewers = (0..16).map(|_| first.attach().unwrap()).collect::<Vec<_>>();
    assert!(matches!(first.attach(), Err(Error::Busy)));
    let lease = viewers[0].foreground().unwrap();
    assert_eq!(
        viewers[0].input(&lease, 1, &vec![0; 16385]),
        Err(Error::Invalid)
    );
    assert_eq!(viewers[0].input(&lease, 2, b"skip"), Err(Error::Sequence));
}

#[test]
fn managed_capacity_is_scoped_and_retirement_fences_old_handles() {
    let dir = tempdir().unwrap();
    let mut rt = Runtime::default();
    let f = fixture(Scenario::Timeout);
    for name in ["m1", "m2"] {
        rt.spawn(key(name), dir.path(), &f, Mode::Managed).unwrap();
    }
    assert!(matches!(
        rt.spawn(key("m3"), dir.path(), &f, Mode::Managed),
        Err(Error::Busy)
    ));
    let other = Key {
        project: "other".to_owned().try_into().unwrap(),
        ..key("m1")
    };
    rt.spawn(other, dir.path(), &f, Mode::Managed).unwrap();
    let k = key("tty");
    let tty = fixture(Scenario::Normal);
    let session = rt
        .spawn(k.clone(), dir.path(), &tty, Mode::Interactive(SIZE))
        .unwrap();
    let old = session.attach().unwrap();
    visible(&old, "ready");
    let old_lease = old.foreground().unwrap();
    assert!(session.stop().unwrap().group_closed);
    rt.retire(&k).unwrap();
    let next = Key {
        generation: k.generation.next().unwrap(),
        ..k
    };
    let live = rt
        .spawn(next, dir.path(), &tty, Mode::Interactive(SIZE))
        .unwrap()
        .attach()
        .unwrap();
    let _lease = live.foreground().unwrap();
    assert_eq!(live.input(&old_lease, 1, b"wrong\n"), Err(Error::Lease));
    assert_eq!(old.input(&old_lease, 1, b"wrong\n"), Err(Error::Closed));
    assert!(old.screen().text.contains("ready"));
}
