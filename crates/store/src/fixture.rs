//! Reusable, provider-free fixtures for runtime and daemon integration tests.
use crate::{Project, Result, Store};
use branchraft_domain::ProjectId;
use std::{fs::DirBuilder, os::unix::fs::DirBuilderExt, path::Path};

/// Open an empty project in a new directory under the caller's temporary root.
/// Never reuse a live store or inspect the real checkout.
///
/// ```
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let root = tempfile::tempdir()?;
/// let (store, project) = branchraft_store::fixture::open(root.path().join("state"))?;
/// assert_eq!(store.snapshot(&project)?.cursor.get(), 0);
/// # Ok(()) }
/// ```
pub fn open(fresh_home: impl AsRef<Path>) -> Result<(Store, ProjectId)> {
    DirBuilder::new().mode(0o700).create(&fresh_home)?;
    let store = Store::open(fresh_home)?;
    let project = ProjectId::try_from("p1".to_owned()).expect("valid fixture project");
    store.register(Project {
        id: project.clone(),
        common_dir: "/fixture/p1/.git".into(),
        device: "local".into(),
        baseline_oid: "a".repeat(40),
        integration_ref: "refs/heads/branchraft/integration".into(),
    })?;
    Ok((store, project))
}
