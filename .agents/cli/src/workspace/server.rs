use super::{project, service::Workspace};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const LIMIT: usize = 65536;
const HEADER_LIMIT: usize = 16384;
static STOP: AtomicBool = AtomicBool::new(false);
#[cfg(unix)]
extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

enum Operation {
    Snapshot,
    Action(Value),
}
struct Reply(u16, &'static str, Vec<u8>);
impl Reply {
    fn json(code: u16, value: Value) -> Self {
        Self(code, "application/json", value.to_string().into_bytes())
    }
    fn error(code: u16, msg: &str) -> Self {
        Self::json(
            code,
            json!({"error":msg.chars().take(500).collect::<String>()}),
        )
    }
    fn send(self, mut stream: TcpStream) -> Result<()> {
        let Self(status, mime, body) = self;
        write!(
            stream,
            "HTTP/1.1 {status} {}\r\nConnection: close\r\nContent-Length: {}\r\nContent-Type: {mime}; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: default-src 'self'; frame-ancestors 'none'; object-src 'none'; form-action 'none'; base-uri 'none'\r\n\r\n",
            if status < 400 { "OK" } else { "Error" },
            body.len()
        )?;
        stream.write_all(&body)?;
        Ok(())
    }
}
fn request(
    mut input: impl Read,
    host: &str,
    token: &str,
    assets: &Path,
    call: impl FnOnce(Operation) -> Result<Value>,
) -> Result<Reply> {
    let mut raw = Vec::new();
    let mut chunk = [0; 4096];
    let start = Instant::now();
    let pos = loop {
        ensure!(start.elapsed() < Duration::from_secs(5), "Request timeout");
        let count = input.read(&mut chunk)?;
        ensure!(count > 0, "Incomplete request");
        raw.extend(&chunk[..count]);
        if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        ensure!(raw.len() < HEADER_LIMIT, "Headers too large");
    };
    ensure!(pos <= HEADER_LIMIT, "Headers too large");
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut req = httparse::Request::new(&mut headers);
    ensure!(req.parse(&raw[..pos])?.is_complete(), "Invalid HTTP");
    let header = |name: &str| -> Result<Option<&str>> {
        let mut values = req
            .headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case(name));
        let result = values
            .next()
            .map(|h| std::str::from_utf8(h.value))
            .transpose()?;
        ensure!(values.next().is_none(), "Duplicate header");
        Ok(result)
    };
    let url = req.path.context("Missing path")?;
    let origin = header("origin")?;
    let expected = format!("http://{host}");
    if header("host")? != Some(host)
        || origin.is_some_and(|o| o != expected)
        || (url != "/" && header("sec-fetch-site")? == Some("cross-site"))
    {
        return Ok(Reply::error(403, "Invalid origin"));
    }
    if req.method == Some("GET") {
        let asset = match url {
            "/" => Some(("index.html", "text/html")),
            "/workspace.js" => Some(("workspace.js", "text/javascript")),
            "/workspace.css" => Some(("workspace.css", "text/css")),
            _ => None,
        };
        if let Some((name, mime)) = asset {
            return Ok(Reply(200, mime, fs::read(assets.join(name))?));
        }
    }
    if url == "/favicon.ico" {
        return Ok(Reply(204, "text/plain", vec![]));
    }
    if header("authorization")? != Some(&format!("Bearer {token}")) {
        return Ok(Reply::error(401, "Private session required"));
    }
    if req.method == Some("GET") && url == "/api/state" {
        return Ok(Reply::json(200, call(Operation::Snapshot)?));
    }
    if req.method != Some("POST") || url != "/api/action" {
        return Ok(Reply::error(404, "Unknown operation"));
    }
    if origin != Some(&expected)
        || header("content-type")?.and_then(|s| s.split(';').next()) != Some("application/json")
    {
        return Ok(Reply::error(403, "Same-origin JSON required"));
    }
    ensure!(
        header("transfer-encoding")?.is_none(),
        "Expected fixed-length JSON"
    );
    let len: usize = header("content-length")?
        .context("Missing content length")?
        .parse()?;
    if len > LIMIT {
        return Ok(Reply::error(413, "Action too large"));
    }
    let mut body = raw[pos..].to_vec();
    ensure!(body.len() <= len, "Invalid body size");
    while body.len() < len {
        ensure!(start.elapsed() < Duration::from_secs(5), "Request timeout");
        let n = input.read(&mut chunk)?;
        ensure!(n > 0 && n <= len - body.len(), "Invalid body size");
        body.extend_from_slice(&chunk[..n]);
    }
    let body: Value = serde_json::from_slice(&body)?;
    ensure!(body.is_object(), "Expected an action");
    let outcome = call(Operation::Action(body))?;
    Ok(Reply::json(
        if outcome["ok"] == true { 200 } else { 409 },
        outcome,
    ))
}

type Message = (Operation, mpsc::Sender<Result<Value>>);
pub fn run(args: &[String]) -> Result<()> {
    ensure!(
        (1..=2).contains(&args.len()) && !args[0].is_empty(),
        "Usage: pnpm workspace <trusted-project-root> [port]"
    );
    let port = args
        .get(1)
        .map(|s| s.parse::<u16>())
        .transpose()?
        .unwrap_or(0);
    let assets = env::current_dir()?.join("workspace/dist");
    let root = fs::canonicalize(&args[0])?;
    let home = env::home_dir()
        .context("Missing home directory")?
        .join(".broccoli/workspaces");
    ensure!(
        !root.starts_with(home.canonicalize().unwrap_or_else(|_| home.clone())),
        "Use the original checkout to manage a workspace worker."
    );
    project::project(&root)?;
    let dir = home.join(project::identity(&root)?);
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let host = listener.local_addr()?.to_string();
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    listener.set_nonblocking(true)?;
    let mut workspace = Workspace::open(&root, &dir)?;
    #[cfg(unix)]
    // The handler only sets a process-wide atomic flag. The coordinator drains active workers.
    unsafe {
        for sig in [libc::SIGTERM, libc::SIGINT] {
            libc::signal(sig, stop as *const () as libc::sighandler_t);
        }
    }
    println!(
        "Private workspace · {}\nhttp://{host}/#{token}",
        root.display()
    );
    let (tx, rx) = mpsc::channel::<Message>();
    let mut readers: Vec<thread::JoinHandle<()>> = vec![];
    let result = (|| -> Result<()> {
        while !STOP.load(Ordering::Relaxed) {
            readers.retain(|h| !h.is_finished());
            while readers.len() < 16 {
                let (mut stream, _) = match listener.accept() {
                    Ok(pair) => pair,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(e) => return Err(e.into()),
                };
                let (tx, host, token, assets) =
                    (tx.clone(), host.clone(), token.clone(), assets.clone());
                readers.push(thread::spawn(move || {
                    let timeout = Some(Duration::from_secs(5));
                    if stream.set_read_timeout(timeout).is_err()
                        || stream.set_write_timeout(timeout).is_err()
                    {
                        return;
                    }
                    let reply = request(&mut stream, &host, &token, &assets, |op| {
                        let (send, receive) = mpsc::channel();
                        tx.send((op, send))
                            .map_err(|_| anyhow::anyhow!("Workspace closed"))?;
                        receive.recv()?
                    })
                    .unwrap_or_else(|e| Reply::error(400, &e.to_string()));
                    let _ = reply.send(stream);
                }));
            }
            workspace.tick()?;
            if let Ok((op, reply)) = rx.recv_timeout(Duration::from_millis(15)) {
                let value = match op {
                    Operation::Snapshot => workspace.snapshot(),
                    Operation::Action(body) => workspace.dispatch(body),
                };
                let _ = reply.send(value);
            }
        }
        Ok(())
    })();
    drop(listener);
    drop(rx);
    workspace.close()?;
    result
}

#[cfg(test)]
mod rust_workspace {
    use super::*;
    #[test]
    fn authenticate_a_workspace_action_without_widening_access() {
        let host = "127.0.0.1:1234";
        let valid = format!(
            "POST /api/action HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nAuthorization: Bearer private\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{{}}"
        );
        let mut calls = 0;
        let mut check = |raw: &str, code| {
            let result = request(raw.as_bytes(), host, "private", Path::new("."), |op| {
                assert!(matches!(op, Operation::Action(_)));
                calls += 1;
                Ok(json!({"ok":true}))
            });
            assert_eq!(result.map(|r| r.0).unwrap_or(400), code, "{raw}");
        };
        check(&valid.replace("Host: 127", "Host: 128"), 403);
        check(&valid.replace("Origin: http", "Origin: https"), 403);
        check(&valid.replace("private", "other"), 401);
        check(&valid.replace("application/json", "text/plain"), 403);
        check(&valid.replace("Length: 2", "Length: 65537"), 413);
        check(&valid.replace("{}", "[]"), 400);
        check(&valid.replace("{}", "!}"), 400);
        check(&valid, 200);
        assert_eq!(calls, 1);
    }
}
