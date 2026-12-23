//! Local, fixture-only Git admission. Only a fresh admission returns a writer.
//! A retained directory is evidence, never permission to resume or remove it.
mod integration;
mod repo;
mod snapshot;

use branchraft_domain::{
    AgentId, Authority, MutationKey, ProjectId, Revision, RunId, Scope, TaskId,
};
use branchraft_store::{Actor, Change, Commit, Ownership, Project, Reservation, Store, TreeStep};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
};

pub use repo::Changes;
pub use snapshot::Snapshot;

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("private filesystem unavailable")]
    Io(#[from] std::io::Error),
    #[error("worktree journal unavailable")]
    Store(#[from] branchraft_store::Error),
    #[error("local Git operation failed")]
    Git,
    #[error("invalid Git path or record")]
    Invalid,
    #[error("unsupported Git configuration or file type")]
    Unsupported,
    #[error("inspection limit exceeded")]
    Limit,
    #[error("could not verify ownership")]
    Ownership,
    #[error("ambiguous repository path")]
    Alias,
    #[error("source has local edits")]
    Dirty,
    #[error("source baseline changed")]
    Stale,
    #[error("unsafe or undeclared change")]
    Scope,
    #[error("snapshot needs manual review")]
    Unconfirmed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DirtyPolicy {
    Refuse,
    CommittedOnly,
}

#[derive(Clone)]
pub struct Assignment {
    pub key: MutationKey,
    pub task: TaskId,
    pub expected: Revision,
    pub agent: AgentId,
    pub run: RunId,
    pub scopes: Vec<String>,
}

pub enum Admission {
    Fresh(Writer),
    Replayed(Ownership),
}

/// Only synchronous fixture writes are supported. Git is the only subprocess.
pub struct Writer {
    repository: Repository,
    run: RunId,
    path: PathBuf,
}

impl Writer {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn quarantine(self) -> Result<()> {
        self.repository
            .hold(&self.repository.record(&self.run)?, "manual_hold")
    }
}

#[derive(Clone)]
pub struct Repository {
    store: Store,
    project: ProjectId,
    source: PathBuf,
    common: PathBuf,
    root: PathBuf,
    root_id: String,
    device: String,
    base: String,
    policy: DirtyPolicy,
    case_sensitive: bool,
}

fn digest(s: &str) -> String {
    use std::fmt::Write;
    let mut name = String::with_capacity(48);
    for b in &Sha256::digest(s.as_bytes())[..24] {
        write!(&mut name, "{b:02x}").expect("writing to a String");
    }
    name
}

fn private_id(path: &Path) -> Result<String> {
    let m = path.symlink_metadata()?;
    if m.uid() != rustix::process::getuid().as_raw()
        || m.mode() & 0o077 != 0
        || path.canonicalize()? != path
    {
        return Err(Error::Ownership);
    }
    repo::id(path)
}

fn case_sensitive(root: &Path) -> Result<bool> {
    let file = tempfile::Builder::new()
        .prefix("br-Case-")
        .tempfile_in(root)?;
    let alt = file
        .path()
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(Error::Invalid)?
        .to_lowercase();
    Ok(!root.join(alt).try_exists()?)
}

impl Repository {
    /// Both paths must be absolute, canonical and outside one another.
    /// The caller supplies a trusted checkout and a dedicated private root.
    pub fn open(store: Store, source: &Path, root: &Path, policy: DirtyPolicy) -> Result<Self> {
        if !source.is_absolute()
            || !root.is_absolute()
            || source.canonicalize()? != source
            || root.starts_with(source)
            || source.starts_with(root)
        {
            return Err(Error::Invalid);
        }
        let common = repo::preflight(source)?;
        if root.starts_with(&common)
            || common.starts_with(root)
            || root
                .parent()
                .is_none_or(|p| p.canonicalize().as_deref().ok() != Some(p))
        {
            return Err(Error::Invalid);
        }
        repo::check_root(source, root)?;
        let device = repo::id(&common)?;
        let base = repo::head(source)?;
        repo::check_tree(source, &base)?;
        if policy == DirtyPolicy::Refuse && repo::dirty(source)? {
            return Err(Error::Dirty);
        }
        if !root.try_exists()? {
            fs::DirBuilder::new().mode(0o700).create(root)?;
        }
        let root_id = private_id(root)?;
        let case_sensitive = case_sensitive(root)?;
        let project: ProjectId = format!("p{}", digest(&device))
            .try_into()
            .map_err(|_| Error::Invalid)?;
        store.register(Project {
            id: project.clone(),
            common_dir: repo::str_path(&common)?.to_owned(),
            device: device.clone(),
            baseline_oid: base.clone(),
            integration_ref: format!("refs/heads/branchraft/integration/{}", project.as_str()),
        })?;
        Ok(Self {
            store,
            project,
            source: source.into(),
            common,
            root: root.into(),
            root_id,
            device,
            base,
            policy,
            case_sensitive,
        })
    }

    pub fn project(&self) -> &ProjectId {
        &self.project
    }

    pub fn inventory(&self) -> Result<Vec<Ownership>> {
        Ok(self.store.worktrees(&self.project)?)
    }

    fn record(&self, run: &RunId) -> Result<Ownership> {
        self.inventory()?
            .into_iter()
            .find(|o| o.job.run == *run)
            .ok_or(Error::Ownership)
    }

    fn destination(&self, run: &RunId) -> PathBuf {
        self.root.join(format!(
            "run-{}",
            digest(&format!("{}/{}", self.project.as_str(), run.as_str()))
        ))
    }

    fn verify_location(&self, checkout: &Path) -> Result<()> {
        if private_id(&self.root)? != self.root_id
            || repo::id(&self.common)? != self.device
            || repo::preflight(checkout)? != self.common
        {
            return Err(Error::Ownership);
        }
        Ok(())
    }

    pub fn admit(&self, assignment: Assignment) -> Result<Admission> {
        self.admit_after(assignment, &[])
    }

    pub fn admit_after(&self, assignment: Assignment, dependencies: &[RunId]) -> Result<Admission> {
        self.verify_location(&self.source)?;
        if repo::head(&self.source)? != self.base {
            return Err(Error::Stale);
        }
        repo::check_root(&self.source, &self.root)?;
        let dirty = repo::dirty(&self.source)?;
        if dirty && self.policy == DirtyPolicy::Refuse {
            return Err(Error::Dirty);
        }
        for raw in &assignment.scopes {
            let scope = Scope::parse(raw).ok_or(Error::Invalid)?;
            if repo::confidential(scope.path()) {
                return Err(Error::Scope);
            }
            repo::precheck_scope(&self.source, &scope)?;
        }
        let run = assignment.run;
        let path = self.destination(&run);
        let actor = Actor {
            principal: "git-scheduler".into(),
            authority: Authority::Scheduler,
        };
        let dependency = self.dependency_base(dependencies)?;
        let result = self.store.apply(
            &self.project,
            &actor,
            &assignment.key,
            Change::ReserveTree(Reservation {
                dependency,
                task: assignment.task,
                expected: assignment.expected,
                agent: assignment.agent,
                run: run.clone(),
                path: repo::str_path(&path)?.into(),
                base: self.base.clone(),
                scopes: assignment.scopes,
                dirty,
            }),
        )?;
        let record = self.record(&run)?;
        if matches!(result, Commit::Replayed(_)) {
            return Ok(Admission::Replayed(record));
        }
        if let Err(e) = self.create(&record) {
            self.hold(&record, "creation_failed")?;
            return Err(e);
        }
        Ok(Admission::Fresh(Writer {
            repository: self.clone(),
            run,
            path,
        }))
    }

    fn create(&self, record: &Ownership) -> Result<()> {
        let path = Path::new(&record.path);
        if path.try_exists()? || path.is_symlink() {
            return Err(Error::Ownership);
        }
        repo::output(repo::git(
            &self.source,
            &[
                "worktree",
                "add",
                "--detach",
                "--lock",
                "--reason",
                &record.owner,
                "--",
                &record.path,
                &record.base,
            ],
        ))?;
        let identity = self.verify(record)?;
        if repo::head(path)? != record.base {
            return Err(Error::Stale);
        }
        for scope in &record.scopes {
            repo::precheck_scope(path, &Scope::parse(scope).ok_or(Error::Invalid)?)?;
        }
        self.advance(record, TreeStep::Ready { identity })
    }

    /// Cross-check both Git pointers and the lock token, even on recovery.
    fn verify(&self, record: &Ownership) -> Result<String> {
        let path = Path::new(&record.path);
        if self.destination(&record.job.run) != path
            || repo::oid(record.base.clone()).is_err()
            || path.canonicalize()? != path
            || !path.join(".git").symlink_metadata()?.is_file()
        {
            return Err(Error::Ownership);
        }
        let identity = repo::id(path)?;
        if record.identity.as_ref().is_some_and(|old| *old != identity) {
            return Err(Error::Ownership);
        }
        self.verify_location(path)?;
        let admin = repo::git_path(path, "--git-dir")?;
        let lock = admin.join("locked");
        let pointer = admin.join("gitdir");
        if admin.parent() != Some(self.common.join("worktrees").as_path())
            || !lock.symlink_metadata()?.is_file()
            || !pointer.symlink_metadata()?.is_file()
            || fs::read_to_string(lock)?.trim_end() != record.owner
            || Path::new(fs::read_to_string(pointer)?.trim_end()) != path.join(".git")
            || repo::line(repo::git(path, &["rev-parse", "--abbrev-ref", "HEAD"]))? != "HEAD"
        {
            return Err(Error::Ownership);
        }
        Ok(identity)
    }

    fn advance(&self, record: &Ownership, step: TreeStep) -> Result<()> {
        let label = match &step {
            TreeStep::Ready { .. } => "ready",
            TreeStep::Hold { .. } => "hold",
            TreeStep::Seal { .. } => "seal",
            TreeStep::Frozen { .. } => "frozen",
        };
        let key = format!("{label}_{}", record.owner)
            .try_into()
            .map_err(|_| Error::Invalid)?;
        let actor = Actor {
            principal: "git-integrator".into(),
            authority: Authority::Integrator,
        };
        self.store.apply(
            &self.project,
            &actor,
            &key,
            Change::Worktree {
                run: record.job.run.clone(),
                generation: record.job.generation,
                step,
            },
        )?;
        Ok(())
    }

    fn hold(&self, record: &Ownership, reason: &str) -> Result<()> {
        self.advance(
            record,
            TreeStep::Hold {
                reason: reason.into(),
            },
        )
    }

    /// Compare immutable objects from the journal, never the post-freeze checkout.
    pub fn frozen_paths(&self, run: &RunId) -> Result<Vec<String>> {
        let record = self.record(run)?;
        self.verify(&record)?;
        if record.phase != branchraft_store::Phase::Frozen {
            return Err(Error::Stale);
        }
        let oid = repo::oid(record.proposed.ok_or(Error::Stale)?)?;
        let bytes = repo::output(repo::git(
            &self.source,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-renames",
                "--name-only",
                "-z",
                &record.base,
                &oid,
                "--",
            ],
        ))?;
        repo::records(&bytes)?
            .map(|s| {
                if Scope::parse(s).is_none() || sensitive(s) {
                    return Err(Error::Scope);
                }
                Ok(s.to_string())
            })
            .collect()
    }

    pub fn inspect(&self, run: &RunId) -> Result<Changes> {
        let record = self.record(run)?;
        self.verify(&record)?;
        repo::inspect(
            Path::new(&record.path),
            &record.base,
            &scopes(&record)?,
            self.case_sensitive,
        )
    }
}

fn scopes(record: &Ownership) -> Result<Vec<Scope>> {
    record
        .scopes
        .iter()
        .map(|s| Scope::parse(s).ok_or(Error::Invalid))
        .collect()
}

pub use repo::confidential as sensitive;

impl Repository {
    /// The fixture planner never receives a project path from an agent.
    pub fn fixture(store: Store, private_home: &Path) -> Result<Self> {
        private_id(private_home)?;
        let source = private_home.join("planning-fixture");
        if !source.try_exists()? {
            fs::DirBuilder::new().mode(0o700).create(&source)?;
            repo::output(repo::git(&source, &["init", "-b", "main"]))?;
            repo::output(repo::git(
                &source,
                &[
                    "commit",
                    "--allow-empty",
                    "-m",
                    "Branchraft fixture baseline",
                ],
            ))?;
        }
        private_id(&source)?;
        Self::open(
            store,
            &source,
            &private_home.join("planning-trees"),
            DirtyPolicy::Refuse,
        )
    }
}
