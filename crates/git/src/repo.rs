use crate::{Error, Result};
use branchraft_domain::Scope;
use std::io::Read;
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub(crate) fn git(root: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new("/usr/bin/git");
    cmd.current_dir(root)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .env("GIT_AUTHOR_NAME", "Branchraft")
        .env("GIT_AUTHOR_EMAIL", "fixture@localhost")
        .env("GIT_COMMITTER_NAME", "Branchraft")
        .env("GIT_COMMITTER_EMAIL", "fixture@localhost")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.untrackedCache=false",
            "-c",
            "core.splitIndex=false",
            "-c",
            "core.sparseCheckout=false",
            "-c",
            "core.attributesFile=/dev/null",
            "-c",
            "core.excludesFile=/dev/null",
            "-c",
            "commit.gpgSign=false",
            "-c",
            "submodule.recurse=false",
            "-c",
            "gc.auto=0",
            "-c",
            "maintenance.auto=false",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

pub(crate) fn output(mut cmd: Command) -> Result<Vec<u8>> {
    const LIMIT: u64 = 8 * 1024 * 1024;
    let mut child = cmd.stdout(Stdio::piped()).spawn()?;
    let mut buf = vec![];
    let result = child
        .stdout
        .take()
        .ok_or(Error::Git)?
        .take(LIMIT + 1)
        .read_to_end(&mut buf);
    if result.is_err() || buf.len() as u64 > LIMIT {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Error::Limit);
    }
    if !child.wait()?.success() {
        return Err(Error::Git);
    }
    Ok(buf)
}

pub(crate) fn line(cmd: Command) -> Result<String> {
    let mut data = output(cmd)?;
    if data.pop() != Some(b'\n') || data.contains(&b'\n') {
        return Err(Error::Invalid);
    }
    String::from_utf8(data).map_err(|_| Error::Invalid)
}
pub(crate) fn str_path(p: &Path) -> Result<&str> {
    p.to_str().ok_or(Error::Invalid)
}

pub(crate) fn git_path(root: &Path, arg: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(line(git(
        root,
        &["rev-parse", "--path-format=absolute", arg],
    ))?)
    .canonicalize()?)
}

pub(crate) fn id(p: &Path) -> Result<String> {
    let m = p.symlink_metadata()?;
    if !m.is_dir() {
        return Err(Error::Ownership);
    }
    Ok(format!("{}-{}", m.dev(), m.ino()))
}

pub(crate) fn oid(s: String) -> Result<String> {
    if !matches!(s.len(), 40 | 64) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Invalid);
    }
    Ok(s)
}

pub(crate) fn head(root: &Path) -> Result<String> {
    oid(line(git(
        root,
        &["rev-parse", "--verify", "HEAD^{commit}"],
    ))?)
}

pub(crate) fn records(data: &[u8]) -> Result<impl Iterator<Item = &str>> {
    if !data.is_empty() && data.last() != Some(&0) {
        return Err(Error::Invalid);
    }
    Ok(std::str::from_utf8(data)
        .map_err(|_| Error::Invalid)?
        .split_terminator('\0'))
}

pub(crate) fn preflight(root: &Path) -> Result<PathBuf> {
    if root.symlink_metadata()?.file_type().is_symlink() || root.join(".git").is_symlink() {
        return Err(Error::Ownership);
    }
    let keys = output(git(root, &["config", "--name-only", "--list", "-z"]))?;
    for key in records(&keys)? {
        let key = key.to_ascii_lowercase();
        if key.starts_with("filter.")
            || key.starts_with("merge.") && key.ends_with(".driver")
            || key.starts_with("includeif.")
            || key == "include.path"
            || key == "extensions.worktreeconfig"
            || (key.starts_with("submodule.") && key != "submodule.recurse")
            || key.ends_with(".promisor")
            || key == "extensions.partialclone"
            || key == "core.worktree"
            || key == "core.sshcommand"
            || key == "core.alternaterefscommand"
        {
            return Err(Error::Unsupported);
        }
    }
    if git_path(root, "--show-toplevel")? != root {
        return Err(Error::Invalid);
    }
    let common = git_path(root, "--git-common-dir")?;
    if common.join("objects/info/alternates").try_exists()?
        || [
            "worktrees",
            "objects",
            "objects/info",
            "refs",
            "logs",
            "config",
            "info",
        ]
        .iter()
        .any(|part| common.join(part).is_symlink())
    {
        return Err(Error::Unsupported);
    }
    Ok(common)
}

/// Never import local credentials or special entries into a private commit.
pub fn confidential(path: &str) -> bool {
    path.split('/').any(|part| {
        let name = part.to_lowercase();
        matches!(
            name.as_str(),
            ".env"
                | ".npmrc"
                | ".netrc"
                | ".ssh"
                | ".aws"
                | "credentials.json"
                | "id_rsa"
                | "id_ed25519"
                | "host.pair"
        ) || name.starts_with(".env.")
            || name.starts_with("secrets.")
            || [".key", ".pem", ".pfx", ".p12", ".token"]
                .iter()
                .any(|s| name.ends_with(s))
    })
}

/// Validate every component, including directories. A case alias between
/// directory names is ambiguous even if the leaf names differ.
pub(crate) fn check_tree(root: &Path, object: &str) -> Result<()> {
    let tree = output(git(root, &["ls-tree", "-r", "-t", "-z", object]))?;
    let mut names = BTreeMap::new();
    for entry in records(&tree)? {
        let (meta, path) = entry.split_once('\t').ok_or(Error::Invalid)?;
        if !matches!(meta.split(' ').next(), Some("100644" | "100755" | "040000")) {
            return Err(Error::Unsupported);
        }
        let key = Scope::parse(path).ok_or(Error::Invalid)?;
        if names.insert(key.key().to_owned(), path).is_some() {
            return Err(Error::Alias);
        }
    }
    Ok(())
}

pub(crate) fn tree_changes(root: &Path, base: &str, end: &str) -> Result<Vec<String>> {
    let raw = output(git(
        root,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "-z",
            base,
            end,
            "--",
        ],
    ))?;
    Ok(records(&raw)?.map(String::from).collect())
}

pub(crate) fn validate_paths(root: &Path) -> Result<()> {
    fn walk(dir: &Path, prefix: &str, count: &mut usize) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let e = entry?;
            let name = e.file_name().into_string().map_err(|_| Error::Invalid)?;
            if prefix.is_empty() && name == ".git" {
                continue;
            }
            let raw = format!("{prefix}{name}");
            if Scope::parse(&raw).is_none() {
                return Err(Error::Invalid);
            }
            *count += 1;
            if *count > 100_000 || raw.matches('/').count() > 96 {
                return Err(Error::Limit);
            }
            let m = e.path().symlink_metadata()?;
            if m.is_dir() {
                walk(&e.path(), &format!("{raw}/"), count)?;
            } else if !m.is_file() || m.nlink() != 1 {
                return Err(Error::Unsupported);
            }
        }
        Ok(())
    }
    walk(root, "", &mut 0)
}

pub(crate) fn precheck_scope(root: &Path, scope: &Scope) -> Result<()> {
    let mut current = root.to_owned();
    let mut parts = scope.path().split('/').peekable();
    while let Some(part) = parts.next() {
        current.push(part);
        match current.symlink_metadata() {
            Ok(m) if (parts.peek().is_some() || scope.subtree()) && !m.is_dir() => {
                return Err(Error::Invalid);
            }
            Ok(m)
                if m.file_type().is_symlink()
                    || (parts.peek().is_none() && !scope.subtree() && !m.is_file()) =>
            {
                return Err(Error::Invalid);
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub committed: Vec<String>,
    pub staged: Vec<String>,
    pub unstaged: Vec<String>,
    pub deleted: Vec<String>,
    pub untracked: Vec<String>,
    pub ignored: Vec<String>,
    pub violations: Vec<String>,
}

impl Changes {
    pub fn clean(&self) -> bool {
        self.committed.is_empty()
            && self.staged.is_empty()
            && self.unstaged.is_empty()
            && self.untracked.is_empty()
            && self.ignored.is_empty()
    }
    pub fn allowed(&self) -> bool {
        self.violations.is_empty()
    }
}

/// Git status may silently skip tracked files under these index flags.
pub(crate) fn dirty(root: &Path) -> Result<bool> {
    let files = output(git(root, &["ls-files", "-v", "-z"]))?;
    Ok(records(&files)?.any(|s| !s.starts_with("H ")) || !status(root)?.clean())
}

pub(crate) fn check_root(source: &Path, root: &Path) -> Result<()> {
    let list = output(git(source, &["worktree", "list", "--porcelain", "-z"]))?;
    for line in records(&list)? {
        if let Some(path) = line.strip_prefix("worktree ") {
            let checkout = Path::new(path);
            if root.starts_with(checkout)
                || (checkout.try_exists()? && root.starts_with(checkout.canonicalize()?))
            {
                return Err(Error::Invalid);
            }
        }
    }
    Ok(())
}

pub(crate) fn status(root: &Path) -> Result<Changes> {
    let raw = output(git(
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignored=matching",
            "--ignore-submodules=none",
        ],
    ))?;
    let mut result = Changes::default();
    for entry in records(&raw)? {
        let status = entry.get(..2).ok_or(Error::Invalid)?;
        let name = entry.get(3..).ok_or(Error::Invalid)?.to_string();
        match status {
            "??" => result.untracked.push(name),
            "!!" => result.ignored.push(name),
            pair => {
                if pair.contains('U') || matches!(pair, "AA" | "DD") {
                    return Err(Error::Invalid);
                }
                if pair.contains('D') {
                    result.deleted.push(name.clone());
                }
                if !pair.starts_with(' ') {
                    result.staged.push(name.clone());
                }
                if !pair.ends_with(' ') {
                    result.unstaged.push(name);
                }
            }
        }
    }
    Ok(result)
}

pub(crate) fn allowed(scopes: &[Scope], case_sensitive: bool, path: &str) -> bool {
    !confidential(path)
        && Scope::parse(path)
            .is_some_and(|file| scopes.iter().any(|s| s.permits(&file, case_sensitive)))
}

pub(crate) fn inspect(
    root: &Path,
    base: &str,
    scopes: &[Scope],
    case_sensitive: bool,
) -> Result<Changes> {
    validate_paths(root)?;
    let flags = output(git(root, &["ls-files", "-v", "-z", "--stage"]))?;
    if records(&flags)?.any(|s| !s.starts_with("H 100644 ") && !s.starts_with("H 100755 ")) {
        return Err(Error::Unsupported);
    }
    let current = head(root)?;
    check_tree(root, &current)?;
    let mut changes = status(root)?;
    changes.committed = tree_changes(root, base, &current)?;
    // Git status hides ignored entries that were force-added to the
    // index. Check the ignore rules independently for changed tracked files.
    let tracked = output(git(
        root,
        &[
            "ls-files",
            "--cached",
            "--ignored",
            "--exclude-standard",
            "-z",
        ],
    ))?;
    let ignored: std::collections::BTreeSet<_> = records(&tracked)?.collect();
    let mut violations = changes.ignored.clone();
    for path in changes
        .committed
        .iter()
        .chain(&changes.staged)
        .chain(&changes.unstaged)
        .chain(&changes.untracked)
    {
        if ignored.contains(path.as_str()) {
            changes.ignored.push(path.clone());
            violations.push(path.clone());
        } else if !allowed(scopes, case_sensitive, path) {
            violations.push(path.clone());
        }
    }
    changes.ignored.sort();
    changes.ignored.dedup();
    violations.sort();
    violations.dedup();
    changes.violations = violations;
    Ok(changes)
}
