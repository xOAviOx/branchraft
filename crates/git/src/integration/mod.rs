//! Only the private integration ref may move. Candidate construction uses a
//! disposable detached checkout and an alternate index. Never check out H in
//! the source worktree, even when Git cannot resolve a three-way application.
use crate::{Error, Repository, Result, repo};
use branchraft_domain::RunId;
use std::path::Path;

impl Repository {
    pub fn target(&self) -> String {
        format!(
            "refs/heads/branchraft/integration/{}",
            self.project.as_str()
        )
    }
    pub fn baseline(&self) -> &str {
        &self.base
    }

    fn preflight_delivery(&self) -> Result<()> {
        self.verify_location(&self.source)?;
        if repo::head(&self.source)? != self.base || repo::dirty(&self.source)? {
            return Err(Error::Stale);
        }
        let target = self.target();
        self.check_ref_path(&target, false)?;
        let list = repo::output(repo::git(
            &self.source,
            &["worktree", "list", "--porcelain", "-z"],
        ))?;
        let busy = format!("branch {target}");
        if repo::records(&list)?.any(|s| s == busy) {
            return Err(Error::Ownership);
        }
        Ok(())
    }

    pub fn integration_head(&self) -> Result<String> {
        self.verify_location(&self.source)?;
        self.check_ref_path(&self.target(), false)?;
        repo::oid(repo::line(repo::git(
            &self.source,
            &["show-ref", "--hash", "--verify", &self.target()],
        ))?)
    }

    pub fn initialization_available(&self) -> Result<()> {
        self.preflight_delivery()?;
        if repo::line(repo::git(
            &self.source,
            &["show-ref", "--hash", "--verify", &self.target()],
        ))
        .is_ok()
        {
            return Err(Error::Ownership);
        }
        Ok(())
    }

    /// Fails on an existing loose, symbolic or packed ref, even at our base.
    pub fn initialize_target(&self) -> Result<()> {
        self.preflight_delivery()?;
        let name = self.target();
        self.check_ref_path(&name, true)?;
        repo::output(repo::git(
            &self.source,
            &[
                "update-ref",
                "--no-deref",
                &name,
                &self.base,
                &"0".repeat(self.base.len()),
            ],
        ))?;
        if self.integration_head()? != self.base {
            return Err(Error::Stale);
        }
        Ok(())
    }

    /// A check receives a detached checkout with no shared index. A changed
    /// checkout is retained for inspection and cannot supply valid evidence.
    pub fn checkout_for_check<T>(&self, oid: &str, check: impl FnOnce(&Path) -> T) -> Result<T> {
        self.verify_location(&self.source)?;
        repo::oid(oid.to_owned())?;
        repo::check_tree(&self.source, oid)?;
        let dir = tempfile::tempdir_in(&self.root)?.keep();
        let path = repo::str_path(&dir)?;
        repo::output(repo::git(
            &self.source,
            &["worktree", "add", "--detach", "--", path, oid],
        ))?;
        let identity = repo::id(&dir)?;
        let verify = || -> Result<()> {
            self.verify_location(&dir)?;
            if repo::id(&dir)? != identity
                || repo::head(&dir)? != oid
                || repo::line(repo::git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]))? != "HEAD"
                || !repo::status(&dir)?.clean()
                || repo::dirty(&dir)?
            {
                return Err(Error::Dirty);
            }
            Ok(())
        };
        verify()?;
        let value = check(&dir);
        verify()?;
        repo::output(repo::git(&self.source, &["worktree", "remove", "--", path]))?;
        Ok(value)
    }

    pub fn assemble(&self, head: &str, runs: &[RunId]) -> Result<String> {
        self.preflight_delivery()?;
        if self.integration_head()? != head || runs.is_empty() || runs.len() > 32 {
            return Err(Error::Stale);
        }
        let mut sources = vec![];
        for run in runs {
            let frozen = self.reconcile(run)?.oid;
            sources.push((self.record(run)?.base, frozen));
        }
        let oid = self.checkout_for_check(head, |root| -> Result<String> {
            let tmp = tempfile::tempdir_in(&self.root)?;
            let scratch = |args: &[&str]| {
                let mut cmd = repo::git(root, args);
                cmd.env("GIT_INDEX_FILE", tmp.path().join("index"));
                cmd
            };
            let mut tree = head.to_owned();
            for (base, frozen) in &sources {
                repo::output(scratch(&["read-tree", "-i", "-m", base, &tree, frozen]))?;
                if !repo::output(scratch(&["ls-files", "-u", "-z"]))?.is_empty() {
                    return Err(Error::Scope);
                }
                tree = repo::oid(repo::line(scratch(&["write-tree"]))?)?;
                repo::check_tree(root, &tree)?;
            }
            let mut cmd = repo::git(
                root,
                &[
                    "commit-tree",
                    &tree,
                    "-p",
                    head,
                    "-m",
                    "Branchraft reviewed integration",
                ],
            );
            cmd.env("GIT_AUTHOR_DATE", "@946684800 +0000")
                .env("GIT_COMMITTER_DATE", "@946684800 +0000");
            repo::oid(repo::line(cmd)?)
        })??;
        let reference = format!("refs/branchraft/candidates/{oid}");
        self.check_ref_path(&reference, false)?;
        if repo::line(repo::git(
            &self.source,
            &["show-ref", "--hash", "--verify", &reference],
        ))
        .ok()
        .as_deref()
            != Some(&oid)
        {
            repo::output(repo::git(
                &self.source,
                &[
                    "update-ref",
                    "--no-deref",
                    &reference,
                    &oid,
                    &"0".repeat(oid.len()),
                ],
            ))?;
        }
        Ok(oid)
    }

    pub fn exact_diff(&self, head: &str, oid: &str) -> Result<(Vec<String>, String)> {
        for value in [head, oid] {
            repo::oid(value.to_owned())?;
        }
        let files = repo::tree_changes(&self.source, head, oid)?;
        let data = repo::output(repo::git(
            &self.source,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--no-renames",
                "--no-relative",
                head,
                oid,
                "--",
            ],
        ))?;
        if data.len() > 32768 {
            return Err(Error::Limit);
        }
        Ok((files, String::from_utf8(data).map_err(|_| Error::Invalid)?))
    }

    pub fn check_promotion(&self, h: &str, c: &str) -> Result<()> {
        self.preflight_delivery()?;
        repo::oid(c.to_owned())?;
        let reference = format!("refs/branchraft/candidates/{c}");
        self.check_ref_path(&reference, false)?;
        if self.integration_head()? != h
            || repo::line(repo::git(
                &self.source,
                &["show-ref", "--hash", "--verify", &reference],
            ))? != c
            || repo::line(repo::git(&self.source, &["rev-list", "--parents", "-1", c]))?
                != format!("{c} {h}")
        {
            return Err(Error::Stale);
        }
        Ok(())
    }

    /// Called only between durable intent and resolution by the integrator.
    pub fn advance_integration(&self, h: &str, c: &str) -> Result<()> {
        self.check_promotion(h, c)?;
        repo::output(repo::git(
            &self.source,
            &["update-ref", "--no-deref", &self.target(), c, h],
        ))?;
        Ok(())
    }
}
