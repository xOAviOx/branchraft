//! No args prints one synthetic event. --serve reads fixture requests on stdin.
use branchraft_wire::{Frame, MAX_FRAME, decode, encode, fixture::Stub};
use std::io::{BufRead, Error, Read, Write, stdin, stdout};

fn main() -> std::io::Result<()> {
    let mut output = stdout().lock();
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next()) {
        (None, None) => {
            let row = include_bytes!("../../../../fixtures/protocol/usage.jsonl")
                .split_inclusive(|c| *c == b'\n')
                .next()
                .unwrap();
            output.write_all(&encode(&decode(row).unwrap()).unwrap())
        }
        (Some(flag), None) if flag == "--serve" => {
            let mut input = stdin().lock();
            let mut server = Stub::default();
            let mut row = Vec::new();
            loop {
                row.clear();
                if input
                    .by_ref()
                    .take(MAX_FRAME as u64 + 1)
                    .read_until(b'\n', &mut row)?
                    == 0
                {
                    return Ok(());
                }
                let Ok(Frame::Request(request)) = decode(&row) else {
                    return Err(Error::other("invalid request frame"));
                };
                for reply in server.handle(request) {
                    output.write_all(
                        &encode(&reply).map_err(|_| Error::other("invalid fixture response"))?,
                    )?;
                }
                output.flush()?;
            }
        }
        _ => Err(Error::other("usage: fixture [--serve]")),
    }
}
