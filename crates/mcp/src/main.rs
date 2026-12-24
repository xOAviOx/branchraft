//! MCP over newline-delimited stdio. No command execution, host pairing,
//! terminal access, filesystem selection, or generic daemon proxy.
use branchraft_wire::{
    self as w, Frame, Request, ResultBody, Tool,
    local::{self, invalid},
};
use nix::poll::{PollFd, PollFlags, poll};
use serde::Deserialize;
use serde_json::{Value as V, json, value::RawValue};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::{fd::AsFd, unix::net::UnixStream},
    time::{Duration, Instant},
};

const VERSION: &str = "2025-06-18";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rpc<'a> {
    jsonrpc: String,
    id: Option<V>,
    method: String,
    #[serde(borrow)]
    params: Option<&'a RawValue>,
}

struct Session {
    io: BufReader<UnixStream>,
    reader: bool,
    warnings: bool,
}

impl Session {
    fn connect() -> io::Result<Self> {
        let home = local::home(false)?;
        let path = home.join("br.sock");
        local::socket(&path)?;
        let mut socket = UnixStream::connect(path)?;
        local::verify_peer(&socket)?;
        socket.set_read_timeout(Some(Duration::from_secs(12)))?;
        socket.set_write_timeout(Some(Duration::from_secs(3)))?;
        let credential = std::env::var("BRANCHRAFT_GRANT").map_err(|_| invalid())?;
        let id = String::from("mcp").try_into().map_err(|_| invalid())?;
        local::send(
            &mut socket,
            &Frame::Request(Request::Hello {
                v: w::V1,
                id,
                params: w::Hello {
                    versions: vec![1],
                    credential,
                },
            }),
        )?;
        let mut io = BufReader::new(socket);
        let Frame::Success(w::Success {
            result: ResultBody::Negotiated(info),
            ..
        }) = local::receive(&mut io)?
        else {
            return Err(invalid());
        };
        if !info.capabilities.iter().any(|s| s == "tool.call") {
            return Err(invalid());
        }
        Ok(Self {
            io,
            warnings: true,
            reader: info.capabilities.iter().any(|s| s == "reader"),
        })
    }

    fn call(&mut self, params: Tool) -> io::Result<Result<V, String>> {
        if self.reader && !params.reader() {
            return Ok(Err("unauthorized".into()));
        }
        let id = local::random_id()?.try_into().map_err(|_| invalid())?;
        let req = Request::Tool {
            v: w::V1,
            id,
            project: "p1".to_owned().try_into().map_err(|_| invalid())?,
            params: Box::new(params),
        };
        let id = req.id().clone();
        local::send(self.io.get_mut(), &Frame::Request(req))?;
        match local::receive(&mut self.io)? {
            Frame::Success(w::Success {
                id: actual,
                result: ResultBody::Coordination(body),
                ..
            }) if actual == id => Ok(Ok(json!(body))),
            Frame::Error(e) if e.id == id => Ok(Err(json!(e.error.code)
                .as_str()
                .unwrap_or("denied")
                .to_owned())),
            _ => Err(invalid()),
        }
    }
}

fn tools(reader: bool) -> V {
    let mut items = vec![];
    let string = json!({"type":"string"});
    let mut add = |name: &str, desc: &str, properties: V| {
        let required: Vec<_> = properties.as_object().unwrap().keys().cloned().collect();
        items.push(json!({"name":name,"description":desc,
            "inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}}));
    };
    add(
        "list_teammates",
        "List active members of this fixture plan.",
        json!({}),
    );
    add(
        "read_inbox",
        "Read unacknowledged messages for this run.",
        json!({}),
    );
    add(
        "search_memory",
        "Search approved facts scoped to this task.",
        json!({"query":string}),
    );
    let page = json!({"type":"integer","minimum":1,"maximum":65535});
    add(
        "read_briefing",
        "Read a numbered page of approved data for this attempt.",
        json!({"page":page}),
    );
    if !reader {
        add(
            "ack_briefing",
            "Acknowledge the exact page digest after reading it.",
            json!({"page":page,"digest":string,"key":string}),
        );
        add(
            "send_message",
            "Deliver up to 8192 bytes to one teammate. Reuse the key on retry.",
            json!({"recipient":string,"text":string,"key":string}),
        );
        add(
            "ack_message",
            "Acknowledge a delivered message by ID.",
            json!({"message":string,"key":string}),
        );
        let list = json!({"type":"array","items":string});
        add(
            "request_task",
            "Propose a child for human approval. Set needs to this task ID.",
            json!({"key":string,"task":{
            "type":"object","additionalProperties":false,"required":["id","agent","kind","goal","writes","checks","needs"],
            "properties":{"id":string,"agent":string,"kind":string,"goal":string,"writes":list,"checks":list,"needs":list}}}),
        );
        add(
            "report_result",
            "Attach a summary and evidence IDs. No approval is granted.",
            json!({"summary":string,"evidence":list,"key":string}),
        );
        add(
            "propose_memory",
            "Suggest an untrusted task note.",
            json!({"content":string,"key":string}),
        );
        add(
            "quota",
            "Pause scheduling and request a preserved stop.",
            json!({"key":string}),
        );
    }
    json!({"tools":items})
}

fn error(id: V, code: i32) -> V {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":"Invalid or unavailable MCP request"}})
}

fn rpc(session: &mut Session, phase: &mut u8, bytes: &[u8]) -> io::Result<Option<V>> {
    let Ok(req) = serde_json::from_slice::<Rpc>(bytes) else {
        return Ok(Some(error(V::Null, -32600)));
    };
    if req.jsonrpc != "2.0" {
        return Ok(Some(error(V::Null, -32600)));
    }
    let Some(id) = req.id else {
        if req.method == "notifications/initialized" && *phase == 1 {
            *phase = 2;
        }
        return Ok(None);
    };
    if !id.is_string() && !id.is_i64() {
        return Ok(Some(error(V::Null, -32600)));
    }
    let params = req.params.map_or("{}", RawValue::get);
    let result = match req.method.as_str() {
        "initialize" if *phase == 0 => {
            let init: V = serde_json::from_str(params).map_err(|_| invalid())?;
            if !init["protocolVersion"].is_string()
                || !init["clientInfo"].is_object()
                || !init["capabilities"].is_object()
            {
                return Ok(Some(error(id, -32602)));
            }
            *phase = 1;
            json!({"protocolVersion":VERSION,"capabilities":{"tools":{"listChanged":false},"logging":{}},"serverInfo":{"name":"branchraft-mcp","version":env!("CARGO_PKG_VERSION")}})
        }
        "logging/setLevel" if *phase == 2 => {
            let settings: V = serde_json::from_str(params).map_err(|_| invalid())?;
            session.warnings = match settings["level"].as_str() {
                Some("debug" | "info" | "notice" | "warning") => true,
                Some("error" | "critical" | "alert" | "emergency") => false,
                _ => return Ok(Some(error(id, -32602))),
            };
            json!({})
        }
        "ping" => json!({}),
        "tools/list" if *phase == 2 => tools(session.reader),
        "tools/call" if *phase == 2 => {
            let Ok(tool) = serde_json::from_str::<Tool>(params) else {
                return Ok(Some(error(id, -32602)));
            };
            if matches!(tool, Tool::Heartbeat {}) {
                return Ok(Some(error(id, -32602)));
            }
            match session.call(tool)? {
                Ok(v) => json!({"content":[{"type":"text","text":v.to_string()}],"isError":false}),
                Err(code) => json!({"content":[{"type":"text","text":code}],"isError":true}),
            }
        }
        _ => return Ok(Some(error(id, -32601))),
    };
    Ok(Some(json!({"jsonrpc":"2.0","id":id,"result":result})))
}

fn run() -> io::Result<()> {
    let mut session = Session::connect()?;
    let mut phase = 0;
    let stdin = io::stdin();
    let mut input = BufReader::new(stdin.lock());
    let mut out = io::stdout().lock();
    let mut notified = false;
    let mut next = Instant::now() + Duration::from_secs(5);
    loop {
        if !session.reader && phase == 2 && Instant::now() >= next {
            let Ok(status) = session.call(Tool::Heartbeat {})? else {
                return Ok(());
            };
            let required = status["receipt"] == "briefing_required";
            if required && session.warnings && !notified {
                let notice = json!({"jsonrpc":"2.0","method":"notifications/message","params":{
                    "level":"warning","logger":"branchraft","data":"Review the current briefing with read_briefing and acknowledge each page before continuing."}});
                writeln!(out, "{notice}")?;
                out.flush()?;
            }
            notified = required && session.warnings;
            next = Instant::now() + Duration::from_secs(5);
        }
        let mut fds = [PollFd::new(stdin.as_fd(), PollFlags::POLLIN)];
        if input.buffer().is_empty() && poll(&mut fds, 500u16)? == 0 {
            continue;
        }
        let mut line = vec![];
        if (&mut input)
            .take(w::MAX_FRAME as u64 + 1)
            .read_until(b'\n', &mut line)?
            == 0
        {
            return Ok(());
        }
        if line.len() > w::MAX_FRAME || line.last() != Some(&b'\n') {
            return Err(invalid());
        }
        if let Some(response) = rpc(&mut session, &mut phase, &line)? {
            writeln!(out, "{response}")?;
            out.flush()?;
        }
    }
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(_) => std::process::ExitCode::FAILURE,
    }
}
