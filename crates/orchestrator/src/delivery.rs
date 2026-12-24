//! Host-selected fixture journey. Every check uses immutable Git inputs.
use super::*;
use branchraft_checks::{self as checks, Evidence, Status};
use branchraft_domain::delivery::*;
use branchraft_policy::automation;
use branchraft_store::Verified;
use std::fs;
#[cfg(test)]
#[path = "delivery_tests.rs"]
mod tests;

fn hash(bytes: impl AsRef<[u8]>) -> String {
    local::hex(&Sha256::digest(bytes.as_ref()))
}
fn invalid() -> Error {
    Error::Invalid
}

impl Coordinator {
    fn delivery_view(&self) -> Result<DeliveryView> {
        let inputs = self.store.delivery_inputs(self.repo.project())?;
        Ok(DeliveryView {
            target: self.repo.target(),
            head: if self.store.delivery_owned(self.repo.project())? {
                Some(self.repo.integration_head().map_err(failure)?)
            } else {
                None
            },
            policy: inputs.policy,
            policy_revision: inputs.revision,
            proof: self
                .store
                .delivery_proof(self.repo.project(), None)?
                .map(|v| v.proof),
            paused: inputs.paused,
            automation: inputs.automation,
        })
    }
    fn shipping(&self) -> Result<()> {
        let s = self.schedule()?;
        if !s.approved
            || s.plan.tasks != validate(graph::shipping())?.tasks
            || s.children.iter().any(|(_, approved)| *approved)
        {
            return Err(Error::Denied);
        }
        Ok(())
    }
    /// Journal-driven recovery observes Git and never moves a ref.
    pub(super) fn recover_delivery(&self) -> Result<()> {
        if let Some(baseline) = self.store.delivery_initializing(self.repo.project())?
            && self.repo.integration_head().ok().as_deref() == Some(&baseline)
        {
            self.store.delivery_initialized(self.repo.project())?;
        }
        if !self.store.delivery_owned(self.repo.project())? {
            return Ok(());
        }
        let head = self.repo.integration_head().map_err(failure)?;
        for item in self.store.delivery_promotions(self.repo.project())? {
            self.store.delivery_finish(
                self.repo.project(),
                item.candidate,
                head == item.proposed,
            )?;
        }
        Ok(())
    }
    fn run_sources(&mut self, key: &MutationKey, policy: Option<ShippingPolicy>) -> Result<()> {
        let s = self.schedule()?;
        for (n, w) in s.plan.tasks.iter().enumerate() {
            let queued = self
                .schedule()?
                .tasks
                .into_iter()
                .find(|r| r.id == w.id)
                .ok_or(Error::Missing)?;
            if queued.state != TaskState::Queued {
                return Err(Error::Denied);
            }
            let name = w.id.as_str();
            let choose = policy
                .map(ShippingPolicy::label)
                .unwrap_or(if name == "cart" { "before" } else { "after" });
            let code = checks::source(name, choose).ok_or(Error::Denied)?;
            let k: MutationKey = format!("s_{}", token(&format!("{}/{n}", key.as_str())))
                .try_into()
                .map_err(|_| invalid())?;
            let id = format!("r_{}", token(k.as_str()))
                .try_into()
                .map_err(|_| invalid())?;
            let a = Assignment {
                key: k,
                task: w.id.clone(),
                expected: queued.revision,
                agent: w.agent.clone(),
                run: id,
                scopes: w.writes.clone(),
            };
            let Admission::Fresh(writer) = self.repo.admit(a).map_err(failure)? else {
                return Err(Error::Recovery);
            };
            fs::create_dir_all(writer.path().join("src"))?;
            fs::write(writer.path().join(format!("src/{name}.ts")), code)?;
            writer.freeze().map_err(failure)?;
        }
        Ok(())
    }

    fn verify_delivery(&self, key: &MutationKey) -> Result<()> {
        self.shipping()?;
        if !self.store.delivery_owned(self.repo.project())? {
            return Err(Error::Denied);
        }
        let i = self.store.delivery_inputs(self.repo.project())?;
        let s = self.schedule()?;
        if i.paused || i.runs.len() != s.plan.tasks.len() {
            return Err(Error::Denied);
        }
        let head = self.repo.integration_head().map_err(failure)?;
        let runids = i.runs.iter().map(|r| r.run.clone()).collect::<Vec<_>>();
        let oid = self.repo.assemble(&head, &runids).map_err(failure)?;
        let (paths, diff) = self.repo.exact_diff(&head, &oid).map_err(failure)?;
        if paths
            .iter()
            .any(|p| !matches!(p.as_str(), "src/cart.ts" | "src/quote.ts"))
        {
            return Err(Error::Denied);
        }
        let mut evidences = vec![];
        for r in &i.runs {
            let evidence = self
                .repo
                .checkout_for_check(&r.oid, |root| {
                    checks::evaluate(root, &r.work.checks, i.policy.map(ShippingPolicy::label))
                })
                .map_err(failure)?;
            evidences.push(evidence);
        }
        let combined = self
            .repo
            .checkout_for_check(&oid, |root| {
                checks::evaluate(
                    root,
                    &s.plan.combined_checks,
                    i.policy.map(ShippingPolicy::label),
                )
            })
            .map_err(failure)?;
        let proof = combined.probe.clone();
        evidences.push(combined);
        let registry = checks::registry_digest();
        let evidence = serde_json::to_string(&evidences)?;
        let digest = hash(serde_json::to_vec(&(
            1, &head, &oid, &i.context, &i.runs, &registry, &evidence,
        ))?);
        let no_progress = self
            .store
            .delivery_no_progress(self.repo.project(), oid.clone())?;
        let failed = no_progress || evidences.iter().any(|e| e.status() == Status::Failed);
        let incomplete = evidences.iter().any(|e| e.status() == Status::Inconclusive);
        let state = if failed {
            "rejected"
        } else if incomplete {
            "inconclusive"
        } else {
            "eligible"
        };
        let witness = proof
            .as_ref()
            .and_then(|p| p.first.as_ref().or(p.first_policy.as_ref()))
            .map(|w| {
                format!(
                    "Subtotal {} cents, coupon {} cents, cart {}, shipping {} cents, expected {:?}",
                    w.subtotal, w.coupon, w.unlocked, w.shipping_cents, w.expected
                )
            });
        let reason = if no_progress {
            "The bounded repair produced the same candidate"
        } else if failed {
            "A required check failed"
        } else if incomplete {
            "A required check needs a policy or complete observation"
        } else {
            "Every required check passed on this exact candidate"
        }
        .to_owned();
        let q = Proof {
            candidate: format!("c_{}", token(&format!("{}/{}", key.as_str(), digest))),
            digest,
            head,
            oid,
            state: state.into(),
            diff,
            checks: evidences
                .iter()
                .flat_map(|e| e.checks.iter())
                .map(|c| CheckResult {
                    name: c.id.clone(),
                    status: c.status.as_str().into(),
                    detail: c.detail.clone(),
                })
                .collect(),
            cases: proof.as_ref().map_or(0, |p| p.cases),
            disagreements: proof.as_ref().map_or(0, |p| p.disagreements),
            cart_failures: proof.as_ref().and_then(|p| p.cart_failures),
            quote_failures: proof.as_ref().and_then(|p| p.quote_failures),
            witness,
            reason,
        };
        self.store.delivery_save(
            self.repo.project(),
            Verified {
                proof: q,
                inputs: i,
                evidence,
                registry,
            },
        )
    }
    fn fresh_proof(&self, id: String, digest: String) -> Result<Verified> {
        let v = self.store.delivery_fresh(self.repo.project(), id, digest)?;
        if checks::registry_digest() != v.registry {
            return Err(Error::Denied);
        }
        self.repo
            .check_promotion(&v.proof.head, &v.proof.oid)
            .map_err(failure)?;
        let e: Vec<Evidence> = serde_json::from_str(&v.evidence)?;
        if !e.iter().all(Evidence::passed) {
            return Err(Error::Denied);
        }
        Ok(v)
    }
    fn promote(&self, id: String, digest: String) -> Result<()> {
        let v = self.fresh_proof(id.clone(), digest.clone())?;
        if v.proof.state == "promoted" {
            return Ok(());
        }
        if v.proof.state != "approved" {
            return Err(Error::Denied);
        }
        self.store
            .delivery_intent(self.repo.project(), id.clone(), digest)?;
        self.repo
            .advance_integration(&v.proof.head, &v.proof.oid)
            .map_err(failure)?;
        self.store.delivery_finish(self.repo.project(), id, true)
    }
    fn allow_automation(&self, v: &Verified) -> Result<()> {
        let i = self.store.delivery_inputs(self.repo.project())?;
        let (paths, _) = self
            .repo
            .exact_diff(&v.proof.head, &v.proof.oid)
            .map_err(failure)?;
        // The trusted fixture runner executes only reviewed constant modules,
        // with denied network and no provider. Its marginal spend is known zero.
        automation::decide(&automation::Inputs {
            enabled: i.automation,
            paused: i.paused,
            complete: v.proof.state == "eligible",
            head_matches: self.repo.integration_head().map_err(failure)? == v.proof.head,
            policy_matches: i.context == v.inputs.context,
            budget_known: true,
            contained: true,
            paths: &paths,
        })
        .map_err(|_| Error::Denied)
    }
    pub(super) fn delivery(&mut self, key: &MutationKey, command: DeliveryAction) -> Result<Reply> {
        if matches!(command, DeliveryAction::Inspect) && !self.schedule()?.approved {
            return Ok(Reply::Delivery {
                view: Box::new(DeliveryView {
                    target: self.repo.target(),
                    head: None,
                    policy: None,
                    policy_revision: 0,
                    proof: None,
                    paused: false,
                    automation: false,
                }),
            });
        }
        self.shipping()?;
        self.recover_delivery()?;
        let fingerprint = hash(serde_json::to_vec(&(1, &command))?);
        let read = matches!(command, DeliveryAction::Inspect);
        if !read
            && let Some(old) = self.store.delivery_receipt(
                self.repo.project(),
                key.clone(),
                fingerprint.clone(),
            )?
        {
            return Ok(Reply::Delivery {
                view: Box::new(serde_json::from_str(&old)?),
            });
        }
        use DeliveryAction::*;
        match command {
            Inspect => {}
            Initialize => {
                if self.store.delivery_owned(self.repo.project())? {
                    return Err(Error::Denied);
                }
                self.repo.initialization_available().map_err(failure)?;
                self.store
                    .delivery_register(self.repo.project(), self.repo.baseline().to_owned())?;
                self.repo.initialize_target().map_err(failure)?;
                self.store.delivery_initialized(self.repo.project())?;
            }
            Sample => {
                if !self.schedule()?.runs.is_empty() {
                    return Err(Error::Denied);
                }
                self.run_sources(key, None)?;
            }
            Verify => self.verify_delivery(key)?,
            Choose {
                policy,
                candidate,
                digest,
            } => {
                self.store
                    .delivery_choose(self.repo.project(), candidate, digest, policy)?;
                self.verify_delivery(key)?;
            }
            Repair { candidate, digest } => {
                let policy =
                    self.store
                        .delivery_repair_start(self.repo.project(), candidate, digest)?;
                self.run_sources(key, Some(policy))?;
                self.verify_delivery(key)?;
            }
            Approve { candidate, digest } => {
                self.fresh_proof(candidate.clone(), digest.clone())?;
                self.store
                    .delivery_approve(self.repo.project(), candidate, digest, false)?;
            }
            Promote { candidate, digest } => self.promote(candidate, digest)?,
            Automation { enabled } => self
                .store
                .delivery_automation(self.repo.project(), enabled)?,
            Automate { candidate, digest } => {
                let v = self.fresh_proof(candidate.clone(), digest.clone())?;
                self.allow_automation(&v)?;
                self.store.delivery_approve(
                    self.repo.project(),
                    candidate.clone(),
                    digest.clone(),
                    true,
                )?;
                self.promote(candidate, digest)?;
            }
        }
        let view = self.delivery_view()?;
        if !read {
            self.store.delivery_record_receipt(
                self.repo.project(),
                key.clone(),
                fingerprint,
                serde_json::to_string(&view)?,
            )?;
        }
        Ok(Reply::Delivery {
            view: Box::new(view),
        })
    }
}
