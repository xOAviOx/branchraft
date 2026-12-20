use Authority::*;
use branchraft_domain::*;

#[test]
fn identifiers_reject_control_characters_and_path_syntax() {
    for s in [
        "",
        "-x",
        ".git",
        "a/b",
        "a\n",
        "a b",
        "a\0b",
        "√",
        &"a".repeat(65),
    ] {
        assert!(ProjectId::try_from(s.to_owned()).is_err(), "{s:?}");
    }
    assert!(PlanId::try_from("a".repeat(64)).is_ok());
    assert_eq!(
        serde_json::from_str::<TaskId>(r#""task_1-A""#)
            .unwrap()
            .as_str(),
        "task_1-A"
    );
}

#[test]
fn counters_are_bounded_and_numeric_precision_is_preserved() {
    assert!(Revision::new(0).is_none());
    assert!(Generation::new(u32::MAX).unwrap().next().is_none());
    assert_eq!(Revision::FIRST.next().unwrap().get(), 2);
    let decimal = r#""9007199254740993""#;
    let amount = serde_json::from_str::<MicroUnits>(decimal).unwrap();
    assert_eq!(serde_json::to_string(&amount).unwrap(), decimal);
    for value in [
        "0",
        "1.1",
        r#""+2""#,
        r#""02""#,
        r#""-1""#,
        r#""10000000000000000000""#,
    ] {
        assert!(serde_json::from_str::<TokenCount>(value).is_err());
    }
    let max = Sequence::try_from("9999999999999999999".to_owned()).unwrap();
    assert!(max.next().is_none());
}

#[test]
fn only_human_can_approve_and_only_integrator_can_promote() {
    use CandidateState::*;
    for role in [Agent, Runtime, Human, Verifier, Scheduler, Integrator] {
        assert_eq!(Eligible.permits(role, Approved), role == Human);
        assert_eq!(Approved.permits(role, Promoted), role == Integrator);
        assert!(!Checking.permits(role, Approved));
        for state in [Promoted, Rejected, Inconclusive, Stale] {
            for next in [
                Building,
                Checking,
                Eligible,
                Approved,
                Promoted,
                Rejected,
                Inconclusive,
                Stale,
            ] {
                assert!(!state.permits(role, next));
            }
        }
    }
}

#[test]
fn worker_exit_cannot_accept_a_task_or_restart_a_frozen_run() {
    use TaskState::*;
    for (from, actor, to) in [
        (Draft, Human, Approved),
        (Approved, Scheduler, Queued),
        (Queued, Scheduler, Assigned),
        (Assigned, Scheduler, Checking),
        (Checking, Verifier, Review),
        (Review, Integrator, Accepted),
        (Review, Scheduler, Blocked),
        (Blocked, Scheduler, Queued),
    ] {
        assert!(from.permits(actor, to));
        assert!(!from.permits(Agent, to));
    }
    assert!(!Review.permits(Runtime, Accepted));
    assert!(!Blocked.permits(Scheduler, Approved));
    assert!(RunState::Running.permits(Human, RunState::Stopping));
    assert!(RunState::Stopping.permits(Integrator, RunState::Frozen));
    assert!(!RunState::Frozen.permits(Runtime, RunState::Running));
}
