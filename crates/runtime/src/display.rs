use crate::{Error, Result, Shared, filter::Filter};
use portable_pty::{MasterPty, PtySize};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    sync::{Arc, Weak},
};

const FRAME: usize = 16 * 1024;
const HISTORY: usize = 128 * 1024;
const MAX_FRAMES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}
impl Size {
    pub(super) fn checked(self) -> Result<PtySize> {
        if !(2..=180).contains(&self.cols) || !(2..=60).contains(&self.rows) {
            return Err(Error::Invalid);
        }
        Ok(PtySize {
            rows: self.rows,
            cols: self.cols,
            pixel_width: 0,
            pixel_height: 0,
        })
    }
}

/// A plain-text approximation, never a replay of input or device queries.
#[derive(Debug, Clone)]
pub struct Screen {
    pub sequence: u64,
    pub text: String,
    pub size: Size,
    pub alternate: bool,
    pub cursor: (u16, u16),
    pub partial: bool,
    pub retained_bytes: usize,
}

#[derive(Debug)]
pub enum Frame {
    Redraw(Screen),
    Output { sequence: u64, bytes: Vec<u8> },
}

struct Chunk {
    sequence: u64,
    bytes: Vec<u8>,
    query_owner: Option<(u64, u64)>,
}

pub(super) struct Display {
    master: Option<Box<dyn MasterPty + Send>>,
    writer: Option<Box<dyn Write + Send>>,
    model: vt100::Parser,
    history: VecDeque<Chunk>,
    retained: usize,
    sequence: u64,
    viewers: usize,
    next_id: u64,
    epoch: u64,
    owner: Option<(u64, u64)>,
    next_input: u64,
}

impl Display {
    pub fn new(
        size: Size,
        master: Box<dyn MasterPty + Send>,
        writer: Box<dyn Write + Send>,
    ) -> Self {
        Self {
            master: Some(master),
            writer: Some(writer),
            model: vt100::Parser::new(size.rows, size.cols, 0),
            history: VecDeque::new(),
            retained: 0,
            sequence: 0,
            viewers: 0,
            next_id: 0,
            epoch: 0,
            owner: None,
            next_input: 1,
        }
    }

    // A viewer may outlive the session to read its final screen. It must
    // never extend the lifetime of a device or retain an input capability.
    pub fn close(&mut self) {
        self.owner = None;
        self.writer.take();
        self.master.take();
    }

    fn append(&mut self, mut text: &str, query: bool) {
        if query && self.owner.is_none() {
            return;
        }
        if !query {
            self.model.process(text.as_bytes());
        }
        if self.viewers == 0 {
            self.sequence += 1;
            return;
        }
        while !text.is_empty() {
            let end = text.floor_char_boundary(FRAME);
            let (part, rest) = text.split_at(end);
            text = rest;
            self.sequence += 1;
            while self.history.len() >= MAX_FRAMES || self.retained + part.len() > HISTORY {
                self.retained -= self
                    .history
                    .pop_front()
                    .expect("nonempty history")
                    .bytes
                    .len();
            }
            self.retained += part.len();
            self.history.push_back(Chunk {
                sequence: self.sequence,
                bytes: part.as_bytes().to_vec(),
                query_owner: if query { self.owner } else { None },
            });
        }
    }

    fn screen(&self) -> Screen {
        let s = self.model.screen();
        let (rows, cols) = s.size();
        Screen {
            sequence: self.sequence,
            text: s.contents(),
            size: Size { cols, rows },
            alternate: s.alternate_screen(),
            cursor: s.cursor_position(),
            partial: true,
            retained_bytes: self.retained,
        }
    }
}

/// Opaque, non-clonable foreground grant scoped to a particular live session.
pub struct Lease {
    session: Weak<Shared>,
    epoch: u64,
}

pub struct Viewer {
    session: Arc<Shared>,
    id: u64,
    after: Option<u64>,
}

impl Viewer {
    pub fn closed(&self) -> bool {
        self.session.lock().exit.is_some()
    }
    pub(super) fn attach(session: Arc<Shared>) -> Result<Self> {
        let mut s = session.lock();
        if s.stopping || s.exit.is_some() {
            return Err(Error::Closed);
        }
        let d = s.display.as_mut().ok_or(Error::Closed)?;
        if d.viewers >= 16 {
            return Err(Error::Busy);
        }
        d.next_id = d.next_id.checked_add(1).ok_or(Error::Busy)?;
        d.viewers += 1;
        let id = d.next_id;
        drop(s);
        Ok(Self {
            session,
            id,
            after: None,
        })
    }

    /// Host calls this only on an authorized foreground change.
    pub fn foreground(&self) -> Result<Lease> {
        let mut s = self.session.lock();
        if s.stopping || s.exit.is_some() {
            return Err(Error::Closed);
        }
        let d = s.display.as_mut().ok_or(Error::Closed)?;
        d.epoch = d.epoch.checked_add(1).ok_or(Error::Busy)?;
        d.owner = Some((self.id, d.epoch));
        d.next_input = 1;
        Ok(Lease {
            session: Arc::downgrade(&self.session),
            epoch: d.epoch,
        })
    }

    pub fn blur(&self) {
        if let Some(d) = self.session.lock().display.as_mut()
            && d.owner.is_some_and(|(id, _)| id == self.id)
        {
            d.owner = None
        }
    }

    fn write_access<T>(
        &self,
        lease: &Lease,
        apply: impl FnOnce(&mut Display) -> Result<T>,
    ) -> Result<T> {
        let mut s = self.session.lock();
        if s.stopping || s.exit.is_some() {
            return Err(Error::Closed);
        }
        let d = s.display.as_mut().ok_or(Error::Closed)?;
        if !lease.session.ptr_eq(&Arc::downgrade(&self.session))
            || d.owner != Some((self.id, lease.epoch))
        {
            return Err(Error::Lease);
        }
        apply(d)
    }

    /// One nonblocking syscall. After a short write only the unaccepted suffix
    /// can use the next sequence. Never retry an ambiguous input.
    pub fn input(&self, lease: &Lease, seq: u64, bytes: &[u8]) -> Result<usize> {
        self.write_access(lease, |d| {
            if bytes.is_empty() || bytes.len() > FRAME {
                return Err(Error::Invalid);
            }
            if seq != d.next_input {
                return Err(Error::Sequence);
            }
            let next = seq.checked_add(1).ok_or(Error::Sequence)?;
            match d.writer.as_mut().ok_or(Error::Closed)?.write(bytes) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => Err(Error::Backpressure),
                Ok(n) if n > 0 => {
                    d.next_input = next;
                    Ok(n)
                }
                _ => {
                    d.owner = None;
                    Err(Error::Process)
                }
            }
        })
    }

    pub fn resize(&self, lease: &Lease, size: Size) -> Result<()> {
        self.write_access(lease, |d| {
            d.master
                .as_ref()
                .ok_or(Error::Closed)?
                .resize(size.checked()?)
                .map_err(|_| Error::Process)?;
            d.model.screen_mut().set_size(size.rows, size.cols);
            Ok(())
        })
    }

    pub fn screen(&self) -> Screen {
        self.session
            .lock()
            .display
            .as_ref()
            .expect("terminal viewer")
            .screen()
    }

    /// Pull-only subscribers hold cursors, never per-viewer output queues.
    pub fn poll(&mut self) -> Option<Frame> {
        let s = self.session.lock();
        let d = s.display.as_ref()?;
        let oldest = d.history.front().map_or(d.sequence + 1, |c| c.sequence);
        if self.after.is_none_or(|n| n + 1 < oldest) {
            self.after = Some(d.sequence);
            return Some(Frame::Redraw(d.screen()));
        }
        let next = self.after? + 1;
        for chunk in d.history.iter().skip((next - oldest) as usize) {
            self.after = Some(chunk.sequence);
            if let Some(target) = chunk.query_owner
                && (d.owner != Some(target) || target.0 != self.id)
            {
                continue;
            }
            return Some(Frame::Output {
                sequence: chunk.sequence,
                bytes: chunk.bytes.clone(),
            });
        }
        None
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        let mut s = self.session.lock();
        if let Some(d) = s.display.as_mut() {
            if d.owner.is_some_and(|(id, _)| id == self.id) {
                d.owner = None
            }
            d.viewers -= 1;
            if d.viewers == 0 {
                d.history.clear();
                d.retained = 0;
            }
        }
    }
}

pub(super) fn read(mut source: impl Read, shared: &Shared) -> io::Result<()> {
    let mut filter = Filter::default();
    let mut buffer = [0; 8192];
    loop {
        match source.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(n) => filter.feed(&buffer[..n], |s, q| {
                if let Some(d) = shared.lock().display.as_mut() {
                    d.append(s, q)
                }
            }),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}
