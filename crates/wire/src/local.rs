//! Unix transport primitives shared by the trusted host and daemon.
use crate::{Frame, MAX_FRAME, decode, encode};
use nix::unistd::geteuid;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, Read, Write},
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt},
        net::UnixStream,
    },
    path::{Component, Path, PathBuf},
};

pub fn invalid() -> io::Error {
    io::Error::from(io::ErrorKind::InvalidData)
}

pub fn random_id() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| invalid())?;
    Ok(hex(&bytes))
}

pub fn hex(raw: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(raw.len() * 2);
    for b in raw {
        write!(s, "{b:02x}").expect("string")
    }
    s
}

pub fn private(path: &Path) -> io::Result<fs::Metadata> {
    let m = path.symlink_metadata()?;
    if m.file_type().is_symlink()
        || m.uid() != geteuid().as_raw()
        || m.mode() & 0o077 != 0
        || (!m.is_dir() && m.nlink() != 1)
    {
        return Err(invalid());
    }
    Ok(m)
}

pub fn directory(path: &Path, create: bool) -> io::Result<()> {
    if create {
        match fs::DirBuilder::new().mode(0o700).create(path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            other => other?,
        }
    }
    if !private(path)?.is_dir() {
        return Err(invalid());
    }
    Ok(())
}

/// The prototype requires explicit selection of a short, private fixture home.
pub fn home(create: bool) -> io::Result<PathBuf> {
    let path = PathBuf::from(std::env::var_os("BRANCHRAFT_HOME").ok_or_else(invalid)?);
    if !path.is_absolute() || path.parent().is_none() {
        return Err(invalid());
    }
    let mut prefix = PathBuf::new();
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(invalid());
        }
        prefix.push(component);
        if prefix.is_symlink()
            && !(cfg!(target_os = "macos") && matches!(prefix.to_str(), Some("/tmp" | "/var")))
        {
            return Err(invalid());
        }
    }
    directory(&path, create)?;
    let home = path.canonicalize()?;
    if home.join("br.sock").as_os_str().len() >= 104 {
        return Err(invalid());
    }
    Ok(home)
}

pub fn socket(path: &Path) -> io::Result<fs::Metadata> {
    let m = private(path)?;
    if !m.file_type().is_socket() || m.mode() & 0o777 != 0o600 {
        return Err(invalid());
    }
    Ok(m)
}

pub fn verify_peer(stream: &UnixStream) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    let uid = nix::unistd::getpeereid(stream).map_err(io::Error::from)?.0;
    #[cfg(target_os = "linux")]
    let uid: nix::unistd::Uid =
        nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::PeerCredentials)
            .map_err(io::Error::from)?
            .uid()
            .into();
    if uid != geteuid() {
        return Err(invalid());
    }
    Ok(())
}

pub fn sibling(name: &str) -> io::Result<PathBuf> {
    let path = std::env::current_exe()?.with_file_name(name);
    if !path.symlink_metadata()?.is_file() {
        return Err(invalid());
    }
    Ok(path)
}

pub fn fingerprint(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buf = [0u8; 16384];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        digest.update(&buf[..n]);
    }
    Ok(hex(&digest.finalize()))
}

/// An explicit fixture pairing binds both binaries and an unguessable
/// human capability to this disposable home. Never send it to a child.
pub struct Pairing {
    pub credential: String,
    pub editor: bool,
    pub daemon: String,
    pub fixture: String,
}

impl Pairing {
    pub fn create(home: &Path) -> io::Result<()> {
        Self::write(home, &random_id()?)
    }

    // The VS Code host retains the random capability in SecretStorage.
    // Only a verifier is written to an editor home.
    pub fn create_editor(home: &Path, secret: &str) -> io::Result<()> {
        if secret.len() != 64 || !secret.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        Self::write(
            home,
            &format!("!{}", hex(&Sha256::digest(secret.as_bytes()))),
        )
    }

    pub fn accepts(&self, value: &str) -> bool {
        if self.editor {
            value.len() == 64 && self.credential == hex(&Sha256::digest(value.as_bytes()))
        } else {
            value == self.credential
        }
    }

    fn write(home: &Path, credential: &str) -> io::Result<()> {
        let daemon = fingerprint(&sibling("branchraftd")?)?;
        let fixture = fingerprint(&sibling("branchraft-fixture-cli")?)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(home.join("host.pair"))?;
        writeln!(file, "{credential}\n{daemon}\n{fixture}")?;
        file.sync_all()
    }

    pub fn load(home: &Path) -> io::Result<Self> {
        let path = home.join("host.pair");
        let m = private(&path)?;
        if !m.is_file() || !matches!(m.len(), 195 | 196) {
            return Err(invalid());
        }
        let mut text = String::new();
        File::options()
            .read(true)
            .custom_flags(nix::fcntl::OFlag::O_NOFOLLOW.bits())
            .open(path)?
            .take(197)
            .read_to_string(&mut text)?;
        let editor = text.starts_with('!');
        if text.len() != 195 + usize::from(editor) {
            return Err(invalid());
        }
        let mut lines = text[usize::from(editor)..].lines();
        let mut next = || {
            lines
                .next()
                .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                .map(str::to_owned)
                .ok_or_else(invalid)
        };
        Ok(Self {
            editor,
            credential: next()?,
            daemon: next()?,
            fixture: next()?,
        })
    }
}

pub fn receive(reader: &mut impl BufRead) -> io::Result<Frame> {
    let mut line = Vec::new();
    if reader
        .take(MAX_FRAME as u64 + 1)
        .read_until(b'\n', &mut line)?
        == 0
    {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    decode(&line).map_err(|_| invalid())
}
pub fn send(stream: &mut impl Write, frame: &Frame) -> io::Result<()> {
    stream.write_all(&encode(frame).map_err(|_| invalid())?)
}
