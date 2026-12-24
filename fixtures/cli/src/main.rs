//! Test-only child. Fixed scenarios and canned responses. Never invoke a shell.
use nix::sys::{
    signal::{SigSet, Signal},
    termios::{self, LocalFlags, SetArg},
};
use std::{
    env,
    io::{self, BufRead, IsTerminal, Write},
    process::{self, Command, Stdio},
    thread,
    time::Duration,
};

fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

fn dimensions() -> io::Result<()> {
    let w = rustix::termios::tcgetwinsize(io::stdout())?;
    println!("size {}x{}", w.ws_col, w.ws_row);
    Ok(())
}

fn interactive(guarded: bool) -> io::Result<()> {
    let stdin = io::stdin();
    let mut attrs = termios::tcgetattr(&stdin)?;
    if !guarded {
        attrs.local_flags.remove(LocalFlags::ECHO);
    }
    termios::tcsetattr(&stdin, SetArg::TCSANOW, &attrs)?;
    if guarded {
        println!("\n  \x1b[36;1m◇  Branchraft\x1b[0m    Interactive fixture");
        println!("  Local scratch session · ready");
        println!("\n  Type a line to echo it, size to inspect the terminal, or quit to exit.\n");
        print!("  \x1b[36m›\x1b[0m ");
        io::stdout().flush()?;
    } else {
        println!("ready · こんにちは 🦀");
        dimensions()?;
    }
    for line in stdin.lock().lines() {
        let line = line?;
        match line.as_str() {
            "size" => dimensions()?,
            "alt" => print!("\x1b[?1049h\x1b[2J\x1b[Halternate 界\r\n"),
            "back" => print!("\x1b[?1049lback\r\n"),
            "query" => print!("\x1b[6nqueried\r\n"),
            "unsafe-output" => {
                print!("\x1b]5");
                io::stdout().flush()?;
                pause(10);
                print!("2;c;hidden-body\x07\x1bPprivate\x1b\\filtered\r\n");
            }
            "delay" => {
                pause(75);
                println!("continued");
            }
            "burst" => {
                for i in 0..6000 {
                    println!("frame {i:04} {}", "x".repeat(52));
                }
                println!("burst-end");
            }
            "tree" if !guarded => return tree(),
            "quit" => return Ok(()),
            text => println!("echo {text}"),
        }
        if guarded {
            print!("  \x1b[36m›\x1b[0m ");
        }
        io::stdout().flush()?;
    }
    Ok(())
}

fn block_interrupt() -> io::Result<()> {
    let mut mask = SigSet::empty();
    mask.add(Signal::SIGINT);
    mask.thread_block()?;
    Ok(())
}

fn tree() -> io::Result<()> {
    // A real group member that outlives the grace period unless the group
    // is stopped. Inherit the blocked signal mask.
    block_interrupt()?;
    let mut child = Command::new(env::current_exe()?)
        .arg("sleeper")
        .env_clear()
        .stdin(Stdio::null())
        .spawn()?;
    println!("descendant {}", child.id());
    io::stdout().flush()?;
    child.wait()?;
    Ok(())
}

fn managed(scenario: &str) -> io::Result<()> {
    const START: &str = r#"{"type":"started"}"#;
    const RESULT: &str = r#"{"type":"result","ok":true}"#;
    match scenario {
        "split" => {
            let bytes =
                "{\"type\":\"started\"}\n{\"type\":\"activity\",\"text\":\"界\"}\n".as_bytes();
            for chunk in bytes.chunks(2) {
                io::stdout().write_all(chunk)?;
                io::stdout().flush()?;
                pause(2);
            }
        }
        "codex" | "claude" => {
            let data = if scenario == "codex" {
                include_str!("../codex.jsonl")
            } else {
                include_str!("../claude.jsonl")
            };
            io::stdout().write_all(data.as_bytes())?;
            return Ok(());
        }
        _ => println!("{START}"),
    }
    match scenario {
        "ok" | "split" => println!(r#"{{"type":"usage","id":"resp1","input":8,"output":3}}"#),
        "attention" | "limit" => {
            let reason = if scenario == "attention" {
                "permission"
            } else {
                "quota"
            };
            println!(r#"{{"type":"waiting","reason":"{reason}"}}"#);
            return Ok(());
        }
        "timeout" => loop {
            pause(1000)
        },
        "partial" => {
            print!("{{\"type\":\"result\",\"ok\":true}}");
            return Ok(());
        }
        "malformed" => println!("{{bad"),
        "oversized" => println!("{}", "x".repeat(65537)),
        "missing" => return Ok(()),
        "error" => {
            println!(r#"{{"type":"result","ok":false}}"#);
            return Ok(());
        }
        "nonzero" => {
            println!("{RESULT}");
            io::stdout().flush()?;
            process::exit(7);
        }
        "stderr" => {
            for _ in 0..1024 {
                eprintln!("sensitive-fixture-canary {}", "z".repeat(128));
            }
        }
        "interrupted" => {
            println!("{RESULT}");
            io::stdout().flush()?;
            loop {
                pause(1000)
            }
        }
        "scope" => {
            println!(r#"{{"type":"failure","reason":"scope"}}"#);
            return Ok(());
        }
        "shipping" => println!(r#"{{"type":"message","code":"shipping_disagreement"}}"#),
        _ => process::exit(64),
    }
    println!("{RESULT}");
    Ok(())
}

fn main() -> io::Result<()> {
    let mode = env::args().nth(1).unwrap_or_default();
    if mode == "sleeper" {
        loop {
            pause(1000)
        }
    }
    if env::vars_os().any(|(key, _)| {
        !matches!(
            key.to_str(),
            Some("HOME" | "TERM" | "LANG" | "SHELL" | "PWD" | "__CF_USER_TEXT_ENCODING")
        )
    }) {
        process::exit(78);
    }
    let guarded = mode.starts_with("owned-");
    let _lease = if guarded {
        let file = std::fs::File::options().write(true).open("writer.lock")?;
        if file.try_lock().is_err() || std::path::Path::new("revoked").try_exists()? {
            process::exit(75)
        }
        Some(file)
    } else {
        None
    };
    match mode.strip_prefix("owned-").unwrap_or(&mode) {
        "tty" if io::stdin().is_terminal() && io::stdout().is_terminal() => interactive(guarded),
        "job" if !io::stdout().is_terminal() => managed(&env::args().nth(2).unwrap_or_default()),
        _ => process::exit(64),
    }
}
