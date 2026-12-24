//! A static macOS interpreter registry. No PATH search, shell or user program.
use crate::{sha, source};
use rustix::fs::{Mode, OFlags, open, openat};
use serde::Serialize;
use std::{
    fs::{self, File},
    io::Read,
    os::unix::fs::MetadataExt,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub(crate) type Result<T> = std::result::Result<T, &'static str>;
pub(crate) type Sample = (u32, u32);
pub(crate) type Observation = (Option<bool>, Option<u32>);

#[derive(Serialize)]
struct Definition {
    executable: &'static str,
    sandbox: &'static str,
    sandbox_policy: &'static str,
    argv: [&'static str; 3],
    environment: [(&'static str, &'static str); 2],
    timeout_ms: u64,
    output_limit: u64,
    working_directory: &'static str,
}
const INTERPRETER: Definition = Definition {
    executable: "/usr/bin/osascript",
    sandbox: "/usr/bin/sandbox-exec",
    sandbox_policy: "(version 1) (allow default) (deny network*)",
    argv: ["-l", "JavaScript", "-e"],
    environment: [("LANG", "C"), ("TZ", "UTC")],
    timeout_ms: 3000,
    output_limit: 16384,
    working_directory: "empty private directory per invocation",
};
const HARNESS: &str = include_str!("../../../tools/probes/shipping.js");
const UNAVAILABLE: &str = "Trusted JavaScript runtime unavailable";
const MISSING: &str = "Required fixture module missing or unsupported";
const MODIFIED: &str = "Fixture changed during verification";

pub(crate) fn digest() -> Result<String> {
    let binary = fs::read(INTERPRETER.executable).map_err(|_| UNAVAILABLE)?;
    let sandbox = fs::read(INTERPRETER.sandbox).map_err(|_| UNAVAILABLE)?;
    let modules =
        ["cart", "quote"].map(|name| ["before", "after"].map(|variant| source(name, variant)));
    let manifest = (
        "shipping-checks-v1",
        INTERPRETER,
        sha(binary),
        sha(sandbox),
        std::env::consts::ARCH,
        modules,
        HARNESS,
        include_str!("lib.rs"),
        include_str!("runner.rs"),
        include_str!("probe.rs"),
    );
    Ok(sha(serde_json::to_vec(&manifest).expect("static manifest")))
}

#[derive(PartialEq, Eq)]
pub(crate) struct Modules {
    pub(crate) cart: Option<&'static str>,
    pub(crate) quote: Option<&'static str>,
}
impl Modules {
    pub(crate) fn read(root: &Path, id: &str) -> Result<Self> {
        let flags = OFlags::DIRECTORY | OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let dir = open(root, flags, Mode::empty()).map_err(|_| MISSING)?;
        let src = openat(dir, "src", flags, Mode::empty()).map_err(|_| MISSING)?;
        let read = |name: &str| -> Result<&'static str> {
            let fd = openat(
                &src,
                format!("{name}.ts"),
                OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|_| MISSING)?;
            let file = File::from(fd);
            let meta = file.metadata().map_err(|_| MISSING)?;
            if !meta.is_file() || meta.len() > 2048 || meta.nlink() != 1 {
                return Err(MISSING);
            }
            let mut bytes = vec![];
            file.take(2049)
                .read_to_end(&mut bytes)
                .map_err(|_| MISSING)?;
            ["before", "after"]
                .into_iter()
                .filter_map(|p| source(name, p))
                .find(|module| module.as_bytes() == bytes)
                .ok_or(MISSING)
        };
        Ok(Self {
            cart: (id != "quote-unit").then(|| read("cart")).transpose()?,
            quote: (id != "cart-unit").then(|| read("quote")).transpose()?,
        })
    }

    // Sources are constants from include_str!, never the bytes read from disk.
    fn script(&self, points: &[Sample]) -> String {
        let function = |module: Option<&'static str>| {
            module.and_then(|s| s.strip_prefix("export ")).unwrap_or("")
        };
        let args = serde_json::to_string(points).expect("bounded integer pairs");
        format!(
            "'use strict';\n{}\n{}\n{}\nJSON.stringify(observe({args}))",
            function(self.cart),
            function(self.quote),
            HARNESS
        )
    }
    pub(crate) fn run(
        &self,
        root: &Path,
        id: &str,
        points: &[Sample],
    ) -> Result<(Vec<Observation>, String)> {
        let script = self.script(points);
        let raw = execute(&script)?;
        if Self::read(root, id)? != *self {
            return Err(MODIFIED);
        }
        let rounds = self.decode(&raw, points.len())?;
        Ok((rounds, sha(script)))
    }

    fn decode(&self, raw: &[u8], count: usize) -> Result<Vec<Observation>> {
        let rounds: Vec<Observation> =
            serde_json::from_slice(raw).map_err(|_| "Malformed observation")?;
        if rounds.len() != count
            || rounds.iter().any(|r| {
                r.0.is_some() != self.cart.is_some() || r.1.is_some() != self.quote.is_some()
            })
        {
            return Err("Invalid observation coverage");
        }
        Ok(rounds)
    }
}

fn execute(script: &str) -> Result<Vec<u8>> {
    let temp = tempfile::Builder::new()
        .prefix("branchraft-check-")
        .tempdir()
        .map_err(|_| "Cannot isolate check")?;
    let output = bounded(
        command(script, temp.path()),
        Duration::from_millis(INTERPRETER.timeout_ms),
        INTERPRETER.output_limit,
    )?;
    if fs::read_dir(temp.path())
        .map_err(|_| MODIFIED)?
        .next()
        .is_some()
    {
        return Err(MODIFIED);
    }
    Ok(output)
}

fn command(script: &str, directory: &Path) -> Command {
    // macOS requires a nested profile to retain the outer test's exact Unix
    // socket exception. This variable belongs to the trusted offline harness.
    // Normal daemon children have no such environment and deny all networking.
    let policy=std::env::var("BRANCHRAFT_TEST_ROOT").ok().filter(|s|
        s.starts_with("/private/tmp/") && !s.contains(['"', '\\', '\n', '\r'])
    ).map(|root|format!("(version 1) (allow default) (deny network*) (allow network* (local unix-socket (subpath \"{root}\")) (remote unix-socket (subpath \"{root}\")))"))
        .unwrap_or_else(||INTERPRETER.sandbox_policy.to_owned());
    let mut command = Command::new(INTERPRETER.sandbox);
    command
        .args(["-p", &policy, INTERPRETER.executable])
        .args(INTERPRETER.argv)
        .arg(script)
        .env_clear()
        .envs(INTERPRETER.environment)
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    command
}

// A failed launch or a bad response cannot become a pass. Never surface raw
// stderr, local filesystem paths, user text, environment or unknown output.
fn bounded(mut command: Command, timeout: Duration, limit: u64) -> Result<Vec<u8>> {
    let start = Instant::now();
    let mut child = command.spawn().map_err(|_| UNAVAILABLE)?;
    let mut stdout = child.stdout.take().expect("piped stdout").take(limit + 1);
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).map(|_| bytes)
    });
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                break if s.success() {
                    Ok(())
                } else {
                    Err("Trusted fixture process failed")
                };
            }
            Ok(None) if start.elapsed() < timeout => thread::sleep(Duration::from_millis(3)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break Err("Fixture deadline exceeded");
            }
        }
    };
    let bytes = reader
        .join()
        .map_err(|_| UNAVAILABLE)?
        .map_err(|_| UNAVAILABLE)?;
    status?;
    if bytes.len() as u64 > limit {
        return Err("Fixture output exceeded limit");
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observation_shape_and_coverage_are_required() {
        let both = Modules {
            cart: source("cart", "before"),
            quote: source("quote", "after"),
        };
        assert_eq!(
            both.decode(b"private malformed output", 1),
            Err("Malformed observation")
        );
        assert_eq!(
            both.decode(b"[[true,800]]", 2),
            Err("Invalid observation coverage")
        );
        assert_eq!(
            both.decode(b"[[null,800]]", 1),
            Err("Invalid observation coverage")
        );
        assert_eq!(both.decode(b"[[1,800]]", 1), Err("Malformed observation"));
        assert_eq!(
            both.decode(b"[[true,0]]", 1).unwrap(),
            vec![(Some(true), Some(0))]
        );
    }

    #[test]
    fn a_timed_out_or_flooding_process_is_reaped_and_redacted() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            bounded(
                {
                    let mut child = Command::new("/bin/sleep");
                    child
                        .arg("2")
                        .env_clear()
                        .current_dir(dir.path())
                        .stdin(Stdio::null())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null());
                    child
                },
                Duration::from_millis(100),
                100
            ),
            Err("Fixture deadline exceeded")
        );
        assert_eq!(
            bounded(
                command("'x'.repeat(2048)", dir.path()),
                Duration::from_secs(3),
                100
            ),
            Err("Fixture output exceeded limit")
        );
        assert_eq!(
            execute("throw Error('private marker')"),
            Err("Trusted fixture process failed")
        );
        assert_eq!(execute("JSON.stringify([1,2])").unwrap(), b"[1,2]\n");
    }
}
