use crate::engine::{Reply, error, number, token};
use base64::{Engine, engine::general_purpose::STANDARD};
use branchraft_domain::{Failure, RequestId};
use branchraft_runtime::{self as rt, Frame, Lease, Viewer};
use branchraft_wire::{ErrorInfo, Request, ResultBody, Terminal};

/// Viewers and leases are connection-local. Closing the socket drops both.
pub struct Console {
    id: RequestId,
    view: Viewer,
    lease: Option<(RequestId, Lease)>,
}

fn refused() -> ErrorInfo {
    error(Failure::Unauthorized)
}
fn runtime(e: rt::Error) -> ErrorInfo {
    error(match e {
        rt::Error::Lease => Failure::Unauthorized,
        rt::Error::Backpressure | rt::Error::Busy => Failure::ScopeBusy,
        rt::Error::Closed => Failure::Interrupted,
        _ => Failure::InvalidParams,
    })
}

impl Console {
    pub fn attach(view: Viewer) -> Result<Self, ErrorInfo> {
        Ok(Self {
            id: token().map_err(|_| error(Failure::Internal))?,
            view,
            lease: None,
        })
    }

    pub fn poll(&mut self) -> Reply {
        // Only report EOF after an empty read that started after closure.
        let closed = self.view.closed();
        let frame = match self.view.poll() {
            Some(Frame::Redraw(s)) => Terminal::Redraw {
                viewer: self.id.clone(),
                seq: number(s.sequence),
                text: s.text,
                partial: s.partial,
                cols: s.size.cols,
                rows: s.size.rows,
                alternate: s.alternate,
                row: s.cursor.0,
                col: s.cursor.1,
            },
            Some(Frame::Output { sequence, bytes }) => Terminal::Output {
                seq: number(sequence),
                bytes: STANDARD.encode(bytes),
            },
            None => Terminal::Idle { closed },
        };
        Ok(ResultBody::Terminal(frame))
    }

    fn check(&self, id: &RequestId) -> Result<(), ErrorInfo> {
        if *id == self.id {
            Ok(())
        } else {
            Err(refused())
        }
    }

    fn lease(&self, viewer: &RequestId, id: &RequestId) -> Result<&Lease, ErrorInfo> {
        self.check(viewer)?;
        self.lease
            .as_ref()
            .filter(|(key, _)| key == id)
            .map(|(_, lease)| lease)
            .ok_or_else(refused)
    }

    pub fn handle(slot: &mut Option<Self>, request: Request) -> Reply {
        let c = slot.as_mut().ok_or_else(refused)?;
        let result = match request {
            Request::Poll { params, .. } => {
                c.check(&params.viewer)?;
                return c.poll();
            }
            Request::Focus { params, .. } => {
                c.check(&params.viewer)?;
                let lease = token().map_err(|_| error(Failure::Internal))?;
                c.lease = Some((lease.clone(), c.view.foreground().map_err(runtime)?));
                Terminal::Focus { lease }
            }
            Request::Blur { params, .. } => {
                c.check(&params.viewer)?;
                c.view.blur();
                c.lease = None;
                Terminal::Ack
            }
            Request::Detach { params, .. } => {
                c.check(&params.viewer)?;
                *slot = None;
                Terminal::Ack
            }
            Request::Input { params, .. } => {
                let lease = c.lease(&params.viewer, &params.lease)?;
                if params.bytes.len() > 21848 {
                    return Err(error(Failure::LimitReached));
                }
                let data = STANDARD
                    .decode(&params.bytes)
                    .map_err(|_| error(Failure::InvalidParams))?;
                let n = c
                    .view
                    .input(lease, params.seq.get(), &data)
                    .map_err(runtime)?;
                Terminal::Written { accepted: n as u16 }
            }
            Request::Resize { params, .. } => {
                let lease = c.lease(&params.viewer, &params.lease)?;
                c.view
                    .resize(
                        lease,
                        rt::Size {
                            cols: params.cols,
                            rows: params.rows,
                        },
                    )
                    .map_err(runtime)?;
                Terminal::Ack
            }
            _ => return Err(refused()),
        };
        Ok(ResultBody::Terminal(result))
    }
}
