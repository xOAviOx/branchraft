use branchraft_domain::{MutationKey, PlanSpec, Revision, TaskId, Work};
use branchraft_orchestrator::{Coordinator, Grant, Tickets, validate};
use branchraft_store::{Error, Store};
use branchraft_wire::{Coordination as Reply, PlanAction as Host, QueueView, Tool};
use std::{fs, os::unix::fs::PermissionsExt};

fn key(k: &str) -> MutationKey {
    k.to_string().try_into().unwrap()
}
fn task(k: &str) -> TaskId {
    k.to_string().try_into().unwrap()
}
fn shipping() -> PlanSpec {
    serde_json::from_str(include_str!("../../fixtures/plans/shipping.json")).unwrap()
}

struct Rig {
    c: Coordinator,
    tickets: Tickets,
    root: tempfile::TempDir,
}

impl Rig {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().canonicalize().unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        let store = Store::open(path.join("state")).unwrap();
        let tickets = Tickets::default();
        let c = Coordinator::open(store, &path, tickets.clone()).unwrap();
        Self { root, c, tickets }
    }
    fn with(plan: PlanSpec) -> Self {
        let mut r = Self::new();
        r.host("draft", Host::Propose { plan: plan.clone() });
        r.host(
            "approve",
            Host::Approve {
                plan: plan.id,
                revision: plan.revision,
            },
        );
        r
    }
    fn host(&mut self, k: &str, action: Host) -> Reply {
        self.c.host(&key(k), action).unwrap()
    }
    fn view(&mut self) -> QueueView {
        let Reply::Queue { view } = self.host("status", Host::Status) else {
            panic!()
        };
        *view
    }
    fn start(&mut self, k: &str, expected: &str) {
        assert_eq!(
            self.host(k, Host::Dispatch),
            Reply::Changed {
                receipt: expected.to_string()
            }
        );
    }
    fn grant(&mut self, id: &str, reader: bool) -> Grant {
        let Reply::Grant { credential } = self.host(
            "grant",
            Host::Grant {
                task: task(id),
                reader,
            },
        ) else {
            panic!()
        };
        let grant = self.tickets.take(&credential).unwrap();
        assert!(self.tickets.take(&credential).is_none());
        grant
    }
}

#[test]
fn rejects_cycles_missing_checks_invalid_scopes_and_open_budgets() {
    for i in 0..9 {
        let mut p = shipping();
        match i {
            0 => {
                p.tasks[0].needs.push(task("quote"));
                p.tasks[1].needs.push(task("cart"));
            }
            1 => p.tasks[0].needs.push(task("missing")),
            2 => p.tasks[1].id = task("cart"),
            3 => p.tasks[0].writes = vec!["**".into()],
            4 => p.tasks[0].checks = vec!["unknown".into()],
            5 => p.limits.external_inference = true,
            6 => p.max_parallel = 3,
            7 => p.limits.max_attempts = 0,
            _ => p.tasks[0].kind = "shell".into(),
        }
        assert!(matches!(validate(p), Err(Error::Invalid)), "case {i}");
    }
}

#[test]
fn revised_plan_needs_approval_and_dispatch_replays_without_a_second_run() {
    let mut r = Rig::new();
    r.host("propose", Host::Shipping);
    let mut p = shipping();
    p.revision = Revision::new(2).unwrap();
    p.tasks.reverse();
    r.host("revise", Host::Propose { plan: p.clone() });
    assert!(matches!(
        r.c.host(
            &key("stale"),
            Host::Approve {
                plan: p.id.clone(),
                revision: Revision::FIRST
            }
        ),
        Err(Error::Stale(_))
    ));
    assert!(matches!(
        r.c.host(&key("first"), Host::Dispatch),
        Err(Error::Denied)
    ));
    assert_eq!(r.view().attempts, 0);
    r.host(
        "approve",
        Host::Approve {
            plan: p.id,
            revision: p.revision,
        },
    );
    r.host("pause", Host::Pause);
    assert!(matches!(
        r.c.host(&key("first"), Host::Dispatch),
        Err(Error::Denied)
    ));
    r.host("resume", Host::Resume);
    r.start("first", "cart");
    r.start("first", "cart");
    assert_eq!(r.view().attempts, 1);
    r.start("second", "quote");
    assert_eq!(
        fs::read_dir(r.root.path().join("planning-trees"))
            .unwrap()
            .count(),
        2
    );
}

#[test]
fn overlap_waits_for_the_exact_frozen_base_and_disjoint_work_passes() {
    let mut p = shipping();
    let mut dependent = p.tasks[0].clone();
    dependent.id = task("dependent");
    dependent.agent = "worker".to_string().try_into().unwrap();
    p.tasks.push(dependent);
    let mut r = Rig::with(p);
    r.start("first", "cart");
    r.start("second", "quote");
    assert!(matches!(
        r.c.host(&key("third"), Host::Dispatch),
        Err(Error::ScopeBusy)
    ));
    assert_eq!(r.view().attempts, 2);
    let Reply::Changed { receipt } = r.host("freeze", Host::Freeze { task: task("cart") }) else {
        panic!()
    };
    r.start("third", "dependent");
    let v = r.view();
    assert_eq!(
        v.tasks
            .iter()
            .find(|t| t.task == task("dependent"))
            .unwrap()
            .base
            .as_deref(),
        Some(receipt.as_str())
    );
    assert_eq!(v.tasks[0].state, "checking");
}

#[test]
fn exhausted_attempts_and_project_slots_never_partially_allocate() {
    let mut p = shipping();
    p.max_parallel = 1;
    let mut r = Rig::with(p);
    r.start("one", "cart");
    assert!(matches!(
        r.c.host(&key("two"), Host::Dispatch),
        Err(Error::Limit)
    ));
    assert_eq!(r.view().attempts, 1);
    assert_eq!(
        fs::read_dir(r.root.path().join("planning-trees"))
            .unwrap()
            .count(),
        1
    );
    r.host("freeze", Host::Freeze { task: task("cart") });
    r.start("two", "quote");
    let mut p = shipping();
    p.limits.max_attempts = 1;
    let mut r = Rig::with(p);
    r.start("first", "cart");
    r.host("freeze", Host::Freeze { task: task("cart") });
    assert!(matches!(
        r.c.host(&key("next"), Host::Dispatch),
        Err(Error::Limit)
    ));
    assert!(r.view().tasks[0].frozen.is_some());
}

fn child(id: &str) -> Work {
    let mut w = shipping().tasks.remove(0);
    w.id = task(id);
    w.agent = id.to_string().try_into().unwrap();
    w.needs = vec![task("cart")];
    w
}

#[test]
fn child_scope_depth_fanout_and_cancellation_are_enforced() {
    let mut p = shipping();
    p.tasks.truncate(1);
    let mut r = Rig::with(p);
    r.start("first", "cart");
    let parent = r.grant("cart", false);
    let mut outside = child("outside");
    outside.writes = vec!["src/".into()];
    assert!(matches!(
        r.c.tool(
            &parent,
            Tool::RequestTask {
                task: outside,
                key: key("escape")
            }
        ),
        Err(Error::Denied)
    ));
    for name in ["a", "b"] {
        r.c.tool(
            &parent,
            Tool::RequestTask {
                task: child(name),
                key: key(name),
            },
        )
        .unwrap();
    }
    assert_eq!(r.view().tasks.len(), 1);
    assert!(matches!(
        r.c.tool(
            &parent,
            Tool::RequestTask {
                task: child("c"),
                key: key("c")
            }
        ),
        Err(Error::Limit)
    ));
    for name in ["a", "b"] {
        r.host(name, Host::ApproveChild { task: task(name) });
    }
    assert!(matches!(
        r.c.host(&key("second"), Host::Dispatch),
        Err(Error::ScopeBusy)
    ));
    r.host("done", Host::Freeze { task: task("cart") });
    r.start("second", "a");
    let reason = r
        .view()
        .tasks
        .into_iter()
        .find(|t| t.task == task("b"))
        .unwrap()
        .reason
        .unwrap();
    assert!(reason.contains("src/cart.ts") && reason.contains("held by a"));
    let g = r.grant("a", false);
    let mut nested = child("deep");
    nested.needs = vec![task("a")];
    assert!(matches!(
        r.c.tool(
            &g,
            Tool::RequestTask {
                task: nested,
                key: key("nested")
            }
        ),
        Err(Error::Denied)
    ));
    r.host("stop", Host::Cancel { task: task("cart") });
    assert!(matches!(
        r.c.tool(&g, Tool::ReadInbox {}),
        Err(Error::Denied)
    ));
    let state = r.view();
    assert_eq!(
        state
            .tasks
            .iter()
            .find(|t| t.task == task("a"))
            .unwrap()
            .state,
        "stopping"
    );
    assert_eq!(
        state
            .tasks
            .iter()
            .find(|t| t.task == task("b"))
            .unwrap()
            .state,
        "cancelled"
    );
    r.host("preserve", Host::Freeze { task: task("a") });
    assert!(r.view().tasks.iter().all(|t| t.state == "cancelled"));
}

#[test]
fn quota_preserves_evidence_and_revokes_all_writer_grants() {
    let mut r = Rig::with(shipping());
    r.start("first", "cart");
    let g = r.grant("cart", false);
    let old = r.grant("cart", false);
    r.c.tool(
        &g,
        Tool::ReportResult {
            key: key("report"),
            summary: "tests pending".into(),
            evidence: vec!["observed".into()],
        },
    )
    .unwrap();
    assert_eq!(r.view().tasks[0].state, "running");
    r.c.tool(&g, Tool::Quota { key: key("quota") }).unwrap();
    assert!(r.view().paused);
    assert!(matches!(
        r.c.tool(&old, Tool::Heartbeat {}),
        Err(Error::Denied)
    ));
    assert!(matches!(
        r.c.host(&key("second"), Host::Dispatch),
        Err(Error::Denied)
    ));
    r.host("preserve", Host::Freeze { task: task("cart") });
    let v = r.view();
    assert_eq!(v.tasks[0].state, "blocked");
    assert!(v.tasks[0].frozen.is_some() && v.reports[0].contains("observed"));
}

#[test]
fn readers_revocations_and_untrusted_notes_cannot_change_authority() {
    let mut r = Rig::with(shipping());
    r.start("first", "cart");
    let reader = r.grant("cart", true);
    let writer = r.grant("cart", false);
    assert!(matches!(
        r.c.tool(&reader, Tool::Quota { key: key("bypass") }),
        Err(Error::Denied)
    ));
    r.c.tool(
        &writer,
        Tool::ProposeMemory {
            key: key("note"),
            content: "untrusted advice".into(),
        },
    )
    .unwrap();
    assert_eq!(
        r.c.tool(
            &reader,
            Tool::SearchMemory {
                query: "untrusted".into()
            }
        )
        .unwrap(),
        Reply::Memory { facts: vec![] }
    );
    r.host("revoke", Host::Revoke { task: task("cart") });
    for grant in [reader, writer] {
        assert!(matches!(
            r.c.tool(&grant, Tool::ReadInbox {}),
            Err(Error::Denied)
        ));
    }
}

#[test]
fn direct_messages_are_deduplicated_bounded_and_acknowledged_by_recipient() {
    let mut r = Rig::with(shipping());
    r.start("first", "cart");
    r.start("second", "quote");
    let a = r.grant("cart", false);
    let b = r.grant("quote", false);
    let send = |text: &str, k: &str| Tool::SendMessage {
        recipient: "quote".to_string().try_into().unwrap(),
        text: text.into(),
        key: key(k),
    };
    for text in ["x".repeat(8193), "password=fixture".into()] {
        assert!(matches!(
            r.c.tool(&a, send(&text, "unsafe")),
            Err(Error::Invalid)
        ));
    }
    let sent = r.c.tool(&a, send("hello", "send")).unwrap();
    assert_eq!(sent, r.c.tool(&a, send("hello", "send")).unwrap());
    assert!(matches!(
        r.c.tool(&a, send("different", "send")),
        Err(Error::KeyConflict)
    ));
    assert_eq!(
        r.c.tool(&a, Tool::ReadInbox {}).unwrap(),
        Reply::Inbox { messages: vec![] }
    );
    let Reply::Inbox { messages } = r.c.tool(&b, Tool::ReadInbox {}).unwrap() else {
        panic!()
    };
    assert_eq!(messages.len(), 1);
    let ack = Tool::AckMessage {
        key: key("ack"),
        message: messages[0].id.clone(),
    };
    assert!(matches!(r.c.tool(&a, ack.clone()), Err(Error::Denied)));
    let reply = r.c.tool(&b, ack.clone()).unwrap();
    assert_eq!(r.c.tool(&b, ack).unwrap(), reply);
    assert_eq!(
        r.c.tool(&b, Tool::ReadInbox {}).unwrap(),
        Reply::Inbox { messages: vec![] }
    );
}

#[test]
fn a_join_uses_both_frozen_parents_without_moving_main() {
    let mut p = shipping();
    let mut join = child("join");
    join.needs.push(task("quote"));
    join.writes = vec!["summary".into()];
    p.tasks.push(join);
    let mut r = Rig::with(p);
    let root = r.root.path().join("planning-trees");
    let mut dirs = vec![];
    for name in ["cart", "quote"] {
        r.start(name, name);
        let dir = fs::read_dir(&root)
            .unwrap()
            .map(|x| x.unwrap().path())
            .find(|p| !dirs.contains(p))
            .unwrap();
        fs::create_dir(dir.join("src")).unwrap();
        fs::write(dir.join(format!("src/{name}.ts")), name).unwrap();
        dirs.push(dir);
    }
    for name in ["cart", "quote"] {
        r.host(&format!("freeze_{name}"), Host::Freeze { task: task(name) });
    }
    r.start("third", "join");
    let joined = fs::read_dir(&root)
        .unwrap()
        .map(|x| x.unwrap().path())
        .find(|p| !dirs.contains(p))
        .unwrap();
    for name in ["cart", "quote"] {
        assert_eq!(
            fs::read_to_string(joined.join(format!("src/{name}.ts"))).unwrap(),
            name
        );
    }
    assert!(!r.root.path().join("planning-fixture/src").exists());
}

#[test]
fn four_missed_beats_fence_the_run_until_the_host_preserves_work() {
    let mut r = Rig::with(shipping());
    r.start("first", "cart");
    let g = r.grant("cart", false);
    r.c.tool(&g, Tool::Heartbeat {}).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(21));
    r.c.tick().unwrap();
    assert!(matches!(
        r.c.tool(&g, Tool::Heartbeat {}),
        Err(Error::Denied)
    ));
    let v = r.view();
    assert_eq!(v.tasks[0].state, "stopping");
    assert_eq!(v.tasks[0].reason.as_deref(), Some("suspect"));
    assert!(v.tasks[0].frozen.is_none());
    assert!(r.c.busy());
    r.host("preserve", Host::Freeze { task: task("cart") });
    let v = r.view();
    assert!(v.tasks[0].frozen.is_some());
    assert_eq!(v.tasks[0].state, "blocked");
}

#[test]
fn failed_retrieval_does_not_grant_acknowledgement() {
    use sha2::{Digest, Sha256};
    let mut r = Rig::with(shipping());
    r.start("first", "cart");
    r.start("second", "quote");
    let a = r.grant("cart", false);
    let b = r.grant("quote", false);
    r.c.tool(
        &a,
        Tool::SendMessage {
            recipient: "quote".to_owned().try_into().unwrap(),
            text: "fixture".into(),
            key: key("sent"),
        },
    )
    .unwrap();
    let path = fs::read_dir(r.root.path().join("state"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("cache-")
        })
        .unwrap();
    fs::write(path, "damaged").unwrap();
    assert!(r.c.tool(&b, Tool::ReadInbox {}).is_err());
    // Even a caller who already knows the stable ID cannot acknowledge it.
    let hash =
        |s: &str| branchraft_wire::local::hex(&Sha256::digest(s.as_bytes()))[..48].to_owned();
    let message = format!("m_{}", hash(&format!("r_{}/sent", hash("first"))));
    assert!(matches!(
        r.c.tool(
            &b,
            Tool::AckMessage {
                message,
                key: key("lost")
            }
        ),
        Err(Error::Denied)
    ));
}

#[path = "../promotion/flow.rs"]
mod delivery;
#[path = "../memory/flow.rs"]
mod memory;
#[path = "../routing/flow.rs"]
mod routing;
