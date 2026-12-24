use crate::Decoder;
use branchraft_domain::{
    UsageId,
    meter::{Reading, Source},
};
use branchraft_runtime::{
    Adapter, Capabilities, Error, Event, Key, Launch, Mode, Outcome, Result, Session,
};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

const SHIM: &[u8] = include_bytes!("../../../fixtures/providers/shim.sh");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Codex,
    Claude,
}

impl Provider {
    fn name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }
    pub(crate) fn source(self) -> Source {
        match self {
            Self::Codex => Source::CodexShim,
            Self::Claude => Source::ClaudeShim,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Compatibility {
    Synthetic,
    Unverified,
}

pub struct Detected {
    pub version: String,
    pub compatibility: Compatibility,
    pub capabilities: Capabilities,
}

/// Parse help captured from the selected executable. No PATH resolution and no
/// execution here. A matching version string alone never authorizes a launch.
impl Detected {
    pub fn inspect(
        provider: Provider,
        version: &str,
        help: &str,
        exec: &str,
        resume: &str,
    ) -> Result<Self> {
        let version = match provider {
            Provider::Codex => version.trim().strip_prefix("codex-cli "),
            Provider::Claude => version.trim().strip_suffix(" (Claude Code)"),
        }
        .ok_or(Error::Profile)?;
        if version.is_empty()
            || version.len() > 64
            || !version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b))
        {
            return Err(Error::Profile);
        }
        let has = |text: &str, flag: &str| {
            text.split(|c: char| c.is_whitespace() || ",[]|".contains(c))
                .any(|field| field == flag)
        };
        let (managed, native) = match provider {
            Provider::Codex => (
                has(help, "exec")
                    && ["--json", "--sandbox", "workspace-write", "-"]
                        .iter()
                        .all(|f| has(exec, f)),
                has(exec, "resume") && has(resume, "SESSION_ID") && has(resume, "-"),
            ),
            Provider::Claude => (
                ["-p", "--output-format", "stream-json", "--verbose"]
                    .iter()
                    .all(|f| has(help, f)),
                has(help, "--resume"),
            ),
        };
        Ok(Self {
            version: version.into(),
            compatibility: Compatibility::Unverified,
            capabilities: Capabilities {
                interactive: !help.trim().is_empty(),
                managed,
                resume: managed && native,
            },
        })
    }
}

#[derive(Clone)]
pub(crate) struct Prior {
    key: Key,
    pub session: UsageId,
    pub baseline: Option<Reading>,
}

/// An adapter for exactly the checked-in shim. Live support requires a
/// separate human-approved profile, which the daemon does not yet offer.
pub struct Profile {
    provider: Provider,
    path: PathBuf,
    info: Detected,
    input: Option<Vec<u8>>,
    prior: Option<Prior>,
}

fn verify(path: &Path, provider: Provider) -> Result<()> {
    let m = path.symlink_metadata().map_err(|_| Error::Profile)?;
    if !path.is_absolute()
        || path.canonicalize().map_err(|_| Error::Profile)? != path
        || path.file_name().and_then(|n| n.to_str()) != Some(provider.name())
        || !m.is_file()
        || m.permissions().mode() & 0o122 != 0o100
        || m.len() != SHIM.len() as u64
        || fs::read(path).map_err(|_| Error::Profile)? != SHIM
    {
        return Err(Error::Profile);
    }
    Ok(())
}

impl Profile {
    pub fn enabled_shim(provider: Provider, path: &Path) -> Result<Self> {
        let probe = |args: &[&str]| -> Result<String> {
            verify(path, provider)?;
            let out = Command::new(path)
                .args(args)
                .current_dir(path.parent().ok_or(Error::Profile)?)
                .env_clear()
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .map_err(|_| Error::Profile)?;
            if !out.status.success() || out.stdout.len() > 8192 {
                return Err(Error::Profile);
            }
            String::from_utf8(out.stdout).map_err(|_| Error::Profile)
        };
        let version = probe(&["--version"])?;
        let help = probe(&["--help"])?;
        let (exec, resume) = if provider == Provider::Codex {
            (
                probe(&["exec", "--help"])?,
                probe(&["exec", "resume", "--help"])?,
            )
        } else {
            (String::new(), String::new())
        };
        let mut info = Detected::inspect(provider, &version, &help, &exec, &resume)?;
        if info.version != "0.0.0-branchraft" {
            return Err(Error::Profile);
        }
        info.compatibility = Compatibility::Synthetic;
        Ok(Self {
            provider,
            path: path.to_owned(),
            info,
            input: None,
            prior: None,
        })
    }

    pub fn detected(&self) -> &Detected {
        &self.info
    }

    pub fn prompt(mut self, prompt: &str) -> Result<Self> {
        if prompt.trim().is_empty() || prompt.len() >= 64 * 1024 || prompt.contains('\0') {
            return Err(Error::Invalid);
        }
        self.input = Some(format!("{prompt}\n").into_bytes());
        Ok(self)
    }

    /// Require a closed predecessor and a provider-issued opaque session ID.
    /// An interrupted predecessor cannot establish an exact cumulative baseline.
    pub fn resume_from(mut self, session: &Session) -> Result<Self> {
        if !self.info.capabilities.resume {
            return Err(Error::Profile);
        }
        let exit = session
            .wait(Duration::ZERO)
            .filter(|e| e.group_closed)
            .ok_or(Error::Profile)?;
        if !matches!(exit.outcome, Outcome::Reported | Outcome::Interrupted) {
            return Err(Error::Profile);
        }
        let id = session
            .events()
            .into_iter()
            .find_map(|e| match e {
                Event::ProviderSession { source, id } if source == self.provider.source() => {
                    Some(id)
                }
                _ => None,
            })
            .ok_or(Error::Profile)?;
        let baseline = if exit.outcome == Outcome::Reported {
            session.usage().last().map(|u| u.reading)
        } else {
            None
        };
        self.prior = Some(Prior {
            key: exit.key,
            session: id,
            baseline,
        });
        Ok(self)
    }

    fn managed(&self) -> Result<Launch> {
        if !self.capabilities().managed || self.input.is_none() {
            return Err(Error::Profile);
        }
        let mut args = match self.provider {
            Provider::Codex => vec!["exec", "--json", "--sandbox", "workspace-write"],
            Provider::Claude => vec!["-p", "--output-format", "stream-json", "--verbose"],
        };
        if let Some(prior) = &self.prior {
            if !self.capabilities().resume {
                return Err(Error::Profile);
            }
            args.push(if self.provider == Provider::Codex {
                "resume"
            } else {
                "--resume"
            });
            args.push(prior.session.as_str());
        }
        if self.provider == Provider::Codex {
            args.push("-");
        }
        Ok(Launch {
            executable: self.path.clone(),
            args: args.into_iter().map(String::from).collect(),
            stdin: self.input.clone(),
            parser: Some(Box::new(Decoder::with_prior(
                self.provider,
                self.prior.clone(),
            ))),
        })
    }
}

impl Adapter for Profile {
    fn probe(&self) -> Result<()> {
        verify(&self.path, self.provider)
    }
    fn authorize(&self, key: &Key) -> Result<()> {
        if self
            .prior
            .as_ref()
            .is_some_and(|p| p.key.project != key.project || p.key.run == key.run)
        {
            return Err(Error::Profile);
        }
        Ok(())
    }
    fn capabilities(&self) -> Capabilities {
        let c = &self.info.capabilities;
        Capabilities {
            interactive: c.interactive && self.prior.is_none(),
            managed: c.managed,
            resume: c.resume,
        }
    }
    fn prepare(&self, mode: Mode) -> Result<Launch> {
        self.probe()?;
        match mode {
            Mode::Managed => self.managed(),
            Mode::Interactive(_) if self.capabilities().interactive && self.input.is_none() => {
                Ok(Launch {
                    executable: self.path.clone(),
                    args: vec![],
                    stdin: None,
                    parser: None,
                })
            }
            _ => Err(Error::Profile),
        }
    }
    fn resume_spec(&self) -> Option<Launch> {
        self.prior.as_ref()?;
        self.prepare(Mode::Managed).ok()
    }
}
