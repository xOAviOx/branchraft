use branchraft_domain::{Authority, Revision, TaskId};
use branchraft_git::{Admission, Assignment, DirtyPolicy, Repository, Writer};
use branchraft_store::{Actor, Change, Store};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("/usr/bin/git")
        .current_dir(root)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ALLOW_PROTOCOL", "")
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@localhost",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?} {:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim_end().to_owned()
}

pub struct Fixture {
    _private: tempfile::TempDir,
    pub source: PathBuf,
    pub trees: PathBuf,
    pub home: PathBuf,
    pub base: String,
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let source = root.join("source repo");
        fs::create_dir_all(source.join("src/cart")).unwrap();
        git(&source, &["init", "-b", "main"]);
        for (path, value) in [
            ("src/cart/view", "base"),
            ("src/cart/delete", "unused"),
            ("unrelated", "stable"),
            (".gitignore", "*.tmp\n"),
        ] {
            fs::write(source.join(path), value).unwrap();
        }
        git(&source, &["add", "."]);
        git(&source, &["commit", "-m", "baseline"]);
        let base = git(&source, &["rev-parse", "HEAD"]);
        Self {
            _private: dir,
            source,
            trees: root.join("managed trees"),
            home: root.join("state"),
            base,
        }
    }

    pub fn open(&self) -> (Store, Repository) {
        // A sibling test spawning Git can briefly inherit a file descriptor
        // until exec. Only retry an expected reopen of this private fixture.
        let start = std::time::Instant::now();
        let store = loop {
            match Store::open(&self.home) {
                Err(branchraft_store::Error::Locked)
                    if start.elapsed() < std::time::Duration::from_secs(1) =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                result => break result.unwrap(),
            }
        };
        let repo = Repository::open(
            store.clone(),
            &self.source,
            &self.trees,
            DirtyPolicy::Refuse,
        )
        .unwrap();
        (store, repo)
    }
}

pub fn queue(store: &Store, repo: &Repository, id: &str, scopes: &[&str]) -> Assignment {
    let task = TaskId::try_from(format!("task_{id}")).unwrap();
    store
        .apply(
            repo.project(),
            &Actor {
                principal: "owner".into(),
                authority: Authority::Human,
            },
            &format!("queue_{id}").try_into().unwrap(),
            Change::QueueFixture { task: task.clone() },
        )
        .unwrap();
    Assignment {
        key: format!("start_{id}").try_into().unwrap(),
        task,
        expected: Revision::new(3).unwrap(),
        agent: format!("agent_{id}").try_into().unwrap(),
        run: format!("run_{id}").try_into().unwrap(),
        scopes: scopes.iter().map(|s| (*s).to_owned()).collect(),
    }
}

pub fn writer(repo: &Repository, a: &Assignment) -> Writer {
    match repo.admit(a.clone()).unwrap() {
        Admission::Fresh(w) => w,
        Admission::Replayed(_) => panic!("unexpected replay"),
    }
}
