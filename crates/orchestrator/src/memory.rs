use super::*;
use branchraft_policy::memory::{Handoff, preview};

impl Coordinator {
    /// Inventory only. Never traverse backups or send private paths to a client.
    pub(super) fn purge_preview(&self) -> Result<Reply> {
        let (revisions, artifacts, database_backups) =
            self.store.memory_inventory(self.repo.project())?;
        let mut retained_snapshots = vec![];
        let mut worktrees = vec![];
        let mut dirty_or_unverified = vec![];
        for record in self.repo.inventory().map_err(failure)? {
            let id = record.job.run;
            if record.phase == branchraft_store::Phase::Frozen {
                retained_snapshots.push(id.clone());
            }
            if !self.repo.inspect(&id).is_ok_and(|changes| changes.clean()) {
                dirty_or_unverified.push(id.clone());
            }
            worktrees.push(id);
        }
        Ok(Reply::Retention {
            revisions,
            artifacts,
            database_backups,
            retained_snapshots,
            dirty_or_unverified,
            worktrees,
        })
    }

    pub(super) fn page(&self, run: &RunId, page: u16) -> Result<Reply> {
        let briefing = self
            .store
            .briefing(self.repo.project(), run)?
            .into_iter()
            .find(|b| b.page == page)
            .ok_or(Error::Invalid)?;
        Ok(Reply::Briefing {
            briefing: Box::new(briefing),
        })
    }

    pub(super) fn handoff(&self, id: &TaskId) -> Result<Reply> {
        let s = self.schedule()?;
        let r = run(&s, id)?;
        let pages = self.store.briefing(self.repo.project(), &r.job.run)?;
        let changes = if r.frozen.is_some() {
            self.repo.frozen_paths(&r.job.run).map_err(failure)?
        } else {
            vec![]
        };
        let proof = self
            .store
            .handoff_evidence(self.repo.project(), &r.job.run)?;
        let markdown = preview(Handoff {
            pages: &pages,
            frozen: r.frozen.as_deref(),
            reason: r.reason.as_deref(),
            changes: &changes,
            checks: &proof.checks,
            evidence: &proof.evidence,
            report: proof.report.as_deref(),
            combined: &s.plan.combined_checks,
        })
        .ok_or(Error::Limit)?;
        Ok(Reply::Handoff { markdown })
    }
}
