//! Replay both protocol fixtures. Never look on PATH or in a user profile.
use branchraft_domain::{Generation, meter::allocation};
use branchraft_providers::{Profile, Provider};
use branchraft_runtime::{Key, Mode, Outcome, Runtime};
use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let base = tmp.path().canonicalize()?;
    fs::set_permissions(&base, fs::Permissions::from_mode(0o700))?;
    let work = base.join("work");
    fs::create_dir(&work)?;
    let make_key = |name: &str| Key {
        project: "demo".to_owned().try_into().unwrap(),
        run: name.to_owned().try_into().unwrap(),
        generation: Generation::FIRST,
    };
    println!("Synthetic provider replay. No live model or confirmed charges.");
    for (provider, name) in [(Provider::Codex, "codex"), (Provider::Claude, "claude")] {
        let path = base.join(name);
        fs::write(&path, include_bytes!("../../../fixtures/providers/shim.sh"))?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        let mut rt = Runtime::default();
        let mut profile = Profile::enabled_shim(provider, &path)?.prompt("duplicate")?;
        for attempt in ["initial", "resumed"] {
            let key = make_key(attempt);
            let s = rt.spawn(key.clone(), &work, &profile, Mode::Managed)?;
            let exit = s.wait(Duration::from_secs(6)).ok_or("timed out")?;
            if exit.outcome != Outcome::Reported {
                return Err("inconclusive replay".into());
            }
            let usage = allocation(&s.usage()).ok_or("counter conflict")?;
            let tokens = usage.tokens.ok_or("missing fixture tokens")?;
            let estimate = usage
                .estimate_usd_micros
                .map(|n| format!("{n} micro-USD"))
                .unwrap_or_else(|| "unknown".to_string());
            println!(
                "{name} {attempt} | input {} ({} uncached, {} cached, {} cache write) | output {} | estimated cost {estimate}",
                tokens.input,
                tokens.uncached().ok_or("cache mismatch")?,
                tokens.cached,
                tokens.cache_write,
                tokens.output
            );
            if provider == Provider::Codex || attempt == "resumed" {
                break;
            }
            profile = Profile::enabled_shim(provider, &path)?
                .prompt("resumed")?
                .resume_from(s)?;
            rt.retire(&key)?;
        }
    }
    Ok(())
}
