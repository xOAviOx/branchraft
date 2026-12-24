use branchraft_domain::Failure;
use branchraft_wire::{fixture::Stub, *};

const REQUESTS: &[u8] = include_bytes!("../../../fixtures/protocol/requests.jsonl");
const RESPONSES: &[u8] = include_bytes!("../../../fixtures/protocol/responses.jsonl");
const DAEMON: &[u8] = include_bytes!("../../../fixtures/protocol/daemon.jsonl");
const PLANS: &[u8] = include_bytes!("../../../fixtures/protocol/plans.jsonl");
const DELIVERY: &[u8] = include_bytes!("../../../fixtures/protocol/delivery.jsonl");
const ROUTING: &[u8] = include_bytes!("../../../fixtures/protocol/routing.jsonl");
const MEMORY: &[u8] = include_bytes!("../../../fixtures/protocol/memory.jsonl");
const MEASURED: &[u8] = include_bytes!("../../../fixtures/protocol/measured.jsonl");
const USAGE: &[u8] = include_bytes!("../../../fixtures/protocol/usage.jsonl");

fn request(line: &[u8]) -> Request {
    let Frame::Request(request) = decode(line).unwrap() else {
        panic!("not a request")
    };
    request
}

#[test]
fn golden_frames_are_canonical() {
    for stream in [
        REQUESTS, RESPONSES, USAGE, DAEMON, PLANS, MEASURED, MEMORY, ROUTING, DELIVERY,
    ] {
        for line in stream.split_inclusive(|c| *c == b'\n') {
            let parsed = decode(line).unwrap();
            assert_eq!(encode(&parsed).unwrap(), line);
        }
    }
}

#[test]
fn rejected_corpus() {
    for line in
        include_bytes!("../../../fixtures/protocol/rejected.txt").split_inclusive(|c| *c == b'\n')
    {
        assert!(
            decode(line).is_err(),
            "accepted {}",
            String::from_utf8_lossy(line)
        );
    }
}

#[test]
fn byte_boundaries_and_utf8_are_strict() {
    let first = REQUESTS.split_inclusive(|c| *c == b'\n').next().unwrap();
    let mut exact = vec![b' '; MAX_FRAME - first.len()];
    exact.extend(first);
    assert!(decode(&exact).is_ok());
    exact.insert(0, b' ');
    assert_eq!(decode(&exact), Err(CodecError::TooLarge));
    assert_eq!(
        decode(&first[..first.len() - 1]),
        Err(CodecError::MissingDelimiter)
    );
    assert!(decode(b"\xff\n").is_err());
    assert!(decode(&[first, first].concat()).is_err());
}

#[test]
fn lost_replies_do_not_duplicate_mutations_or_events() {
    let mut peer = Stub::default();
    let mut result = Vec::new();
    for line in REQUESTS.split_inclusive(|c| *c == b'\n') {
        for frame in peer.handle(request(line)) {
            result.extend(encode(&frame).unwrap());
        }
    }
    assert_eq!(result, RESPONSES);
}

#[test]
fn failed_hello_cannot_authorize_a_snapshot_or_leak_a_credential() {
    let mut peer = Stub::default();
    let mut lines = REQUESTS.split_inclusive(|c| *c == b'\n');
    let hello = request(lines.next().unwrap());
    let snap = request(lines.next().unwrap());
    for (versions, credential, code) in [
        (vec![2], "fixture-only", Failure::VersionMismatch),
        (vec![1], "secret", Failure::Unauthorized),
    ] {
        let mut req = hello.clone();
        if let Request::Hello { params, .. } = &mut req {
            params.credential = credential.to_string();
            params.versions = versions;
        }
        assert!(!format!("{req:?}").contains(credential));
        assert!(matches!(&peer.handle(req)[..],[Frame::Error(r)] if r.error.code==code));
        assert!(
            matches!(&peer.handle(snap.clone())[..],[Frame::Error(r)] if r.error.code==Failure::Unauthorized)
        );
    }
}
