use crate::{Error, Repository, Result, Writer, repo, scopes};
use branchraft_domain::RunId;
use branchraft_store::{Ownership, Phase, TreeStep};
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub oid: String,
    pub reference: String,
}

fn reference(record: &Ownership) -> Result<String> {
    if record.owner.len() != 48 || !record.owner.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(Error::Ownership);
    }
    Ok(format!("refs/branchraft/runs/{}", record.owner))
}

impl Writer {
    /// Consumes the only synchronous writer. No transport or background
    /// process can write through this fixture API after submission.
    pub fn freeze(self) -> Result<Snapshot> {
        let repo = self.repository;
        let record = repo.record(&self.run)?;
        let oid = match repo.prepare(&record) {
            Ok(oid) => oid,
            Err(e) => {
                let reason = if matches!(e, Error::Scope) {
                    "scope_violation"
                } else {
                    "inspection_failed"
                };
                repo.hold(&record, reason)?;
                return Err(e);
            }
        };
        repo.advance(&record, TreeStep::Seal { oid: oid.clone() })?;
        // Past the intent, failures are uncertain. Never retry the Git mutation.
        let name = reference(&record)?;
        repo.verify(&record)?;
        repo.check_ref_path(&name, true)?;
        repo::output(repo::git(
            &self.path,
            &[
                "update-ref",
                "--no-deref",
                &name,
                &oid,
                &"0".repeat(oid.len()),
            ],
        ))?;
        repo.reconcile(&self.run)
    }
}

impl Repository {
    // Git also supports symbolic references. A snapshot must be a direct
    // ref under the original common directory, including during recovery.
    pub(super) fn check_ref_path(&self, name: &str, creating: bool) -> Result<()> {
        let mut path = self.common.clone();
        let mut parts = name.split('/').peekable();
        while let Some(part) = parts.next() {
            path.push(part);
            match path.symlink_metadata() {
                Ok(m) if parts.peek().is_some() && m.is_dir() => continue,
                Ok(m)
                    if parts.peek().is_none()
                        && !creating
                        && m.is_file()
                        && m.len() <= 65
                        && repo::oid(std::fs::read_to_string(&path)?.trim_end().to_owned())
                            .is_ok() =>
                {
                    return Ok(());
                }
                Ok(_) => return Err(Error::Unconfirmed),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(e.into()),
            }
        }
        Err(Error::Unconfirmed)
    }

    fn prepare(&self, record: &Ownership) -> Result<String> {
        if record.phase != Phase::Ready {
            return Err(Error::Ownership);
        }
        let root = Path::new(&record.path);
        let changes = self.inspect(&record.job.run)?;
        if !changes.allowed() {
            return Err(Error::Scope);
        }

        // Build from the final working files. Never change the real index,
        // retain intermediate commits as parents, or move the writer's HEAD.
        let tmp = tempfile::tempdir_in(&self.root)?;
        let index = tmp.path().join("index");
        let scratch = |args: &[&str]| {
            let mut cmd = repo::git(root, args);
            cmd.env("GIT_INDEX_FILE", &index);
            cmd
        };
        repo::output(scratch(&["read-tree", "HEAD"]))?;
        repo::output(scratch(&["add", "--all", "--", "."]))?;
        let tree = repo::oid(repo::line(scratch(&["write-tree"]))?)?;
        self.check_delta(root, record, &tree)?;
        self.verify(record)?;
        repo::oid(repo::line(repo::git(
            root,
            &[
                "commit-tree",
                &tree,
                "-p",
                &record.base,
                "-m",
                "Branchraft private snapshot",
            ],
        ))?)
    }

    fn check_delta(&self, root: &Path, record: &Ownership, tree: &str) -> Result<()> {
        repo::check_tree(root, tree)?;
        let scopes = scopes(record)?;
        for path in repo::tree_changes(root, &record.base, tree)? {
            if !repo::allowed(&scopes, self.case_sensitive, &path) {
                return Err(Error::Scope);
            }
        }
        Ok(())
    }

    /// Complete a published intent exactly once. Missing and unexpected refs
    /// keep their claims and evidence. This path never creates or moves refs.
    pub fn reconcile(&self, run: &RunId) -> Result<Snapshot> {
        let record = self.record(run)?;
        if !matches!(record.phase, Phase::Sealing | Phase::Frozen) {
            return Err(Error::Unconfirmed);
        }
        self.verify(&record)?;
        let root = Path::new(&record.path);
        let reference = reference(&record)?;
        self.check_ref_path(&reference, false)?;
        let oid = record.proposed.as_ref().ok_or(Error::Unconfirmed)?;
        if repo::line(repo::git(
            root,
            &["show-ref", "--hash", "--verify", &reference],
        ))
        .as_ref()
        .ok()
            != Some(oid)
            || repo::line(repo::git(root, &["rev-list", "--parents", "-1", oid]))?
                != format!("{} {}", oid, record.base)
        {
            return Err(Error::Unconfirmed);
        }
        self.check_delta(root, &record, oid)?;
        if record.phase == Phase::Sealing {
            self.advance(&record, TreeStep::Frozen { oid: oid.clone() })?;
        }
        Ok(Snapshot {
            oid: oid.clone(),
            reference,
        })
    }
}

impl Repository {
    /// A dependency base is private, unpromoted and immutable. Merge only
    /// file-level changes Git can resolve without a driver or checkout.
    pub(super) fn dependency_base(
        &self,
        runs: &[RunId],
    ) -> Result<Option<branchraft_store::DependencyBase>> {
        if runs.is_empty() {
            return Ok(None);
        }
        if runs.len() > 32 {
            return Err(Error::Limit);
        }
        let parents = runs
            .iter()
            .map(|run| self.reconcile(run).map(|s| s.oid))
            .collect::<Result<Vec<_>>>()?;
        let mut oid = parents[0].clone();
        for right in &parents[1..] {
            if &oid == right {
                continue;
            }
            let base = repo::oid(repo::line(repo::git(
                &self.source,
                &["merge-base", "--all", &oid, right],
            ))?)?;
            if &base == right {
                continue;
            }
            if base == oid {
                oid = right.clone();
                continue;
            }
            let dir = tempfile::tempdir_in(&self.root)?;
            let scratch = |args: &[&str]| {
                let mut c = repo::git(&self.source, args);
                c.env("GIT_INDEX_FILE", dir.path().join("index"));
                c
            };
            repo::output(scratch(&["read-tree", "-i", "-m", &base, &oid, right]))?;
            let tree = repo::oid(repo::line(scratch(&["write-tree"])).map_err(|_| Error::Scope)?)?;
            repo::check_tree(&self.source, &tree)?;
            let mut join = repo::git(
                &self.source,
                &[
                    "commit-tree",
                    &tree,
                    "-p",
                    &oid,
                    "-p",
                    right,
                    "-m",
                    "Branchraft dependency base",
                ],
            );
            // Keep a retry deterministic even across second boundaries.
            join.env("GIT_AUTHOR_DATE", "@946684800 +0000")
                .env("GIT_COMMITTER_DATE", "@946684800 +0000");
            oid = repo::oid(repo::line(join)?)?;
        }
        Ok(Some(branchraft_store::DependencyBase { parents, oid }))
    }
}
