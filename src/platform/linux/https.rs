//! HTTPS GET, for the model files and updates.
//!
//! The program's own TLS (ureq with graviola) needs adx, aes, avx, avx2, bmi1 and pclmulqdq and
//! stops the program without them, while the recognizer runs on much older processors. There the
//! system's curl or wget fetches instead. Each of the three takes the proxy from HTTPS_PROXY.

use std::io::{self, BufRead, BufReader, Read};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

use crate::platform::Response;

/// HTTPS GET of `path` on `host`, asking for what comes after the first `from` bytes.
pub fn get(host: &str, path: &str, from: u64) -> Result<Response, String> {
    let url = format!("https://{host}{path}");
    if own_tls_runs() { own(&url, from) } else { system(&url, from) }
}

/// Whether this processor has what graviola asks for.
#[cfg(target_arch = "x86_64")]
fn own_tls_runs() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("adx") && has!("aes") && has!("avx") && has!("avx2") && has!("bmi1") && has!("pclmulqdq")
}

/// Only x86_64 is built so far.
#[cfg(not(target_arch = "x86_64"))]
fn own_tls_runs() -> bool {
    false
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let _ = rustls_graviola::default_provider().install_default();
        ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            // a stalled line is given up on; what arrived is kept and the rest asked for again
            .timeout_recv_body(Some(Duration::from_secs(90)))
            .build()
            .into()
    })
}

fn own(url: &str, from: u64) -> Result<Response, String> {
    let mut ask = agent().get(url).header("User-Agent", "Dictagram");
    if from > 0 {
        ask = ask.header("Range", format!("bytes={from}-"));
    }
    let answer = ask.call().map_err(|e| format!("network error: {e}"))?;
    Ok(Response { status: u32::from(answer.status().as_u16()), body: Box::new(answer.into_body().into_reader()) })
}

/// The system's downloaders, the first one that is installed.
fn system(url: &str, from: u64) -> Result<Response, String> {
    for fetch in [curl, wget] {
        if let Some(answer) = fetch(url, from) {
            return answer;
        }
    }
    Err("this processor is too old for the built-in downloader: install curl or wget, then try again".into())
}

/// curl's answer, or None when curl is not installed.
fn curl(url: &str, from: u64) -> Option<Result<Response, String>> {
    let mut command = Command::new("curl");
    // -q comes first: a .curlrc must not change what comes out
    command.args(["-q", "--silent", "--show-error", "--location", "--include", "--suppress-connect-headers"]);
    command.args(["--connect-timeout", "20", "--speed-limit", "1", "--speed-time", "90", "--user-agent", "Dictagram"]);
    if url.starts_with("https://") {
        command.args(["--proto-redir", "=https"]);
    }
    if from > 0 {
        command.arg("--header").arg(format!("Range: bytes={from}-"));
    }
    run(command.arg(url))
}

/// wget's answer, or None when wget is not installed. It always fetches the whole file, and its
/// status 200 makes the download start over: asked to continue (--start-pos), wget 1.21 writes no
/// headers, and it fails behind a redirect.
fn wget(url: &str, _from: u64) -> Option<Result<Response, String>> {
    let mut command = Command::new("wget");
    command.args(["--no-config", "--quiet", "--output-document=-", "--save-headers", "--content-on-error"]);
    command.args(["--connect-timeout=20", "--read-timeout=90", "--tries=1", "--user-agent=Dictagram"]);
    // wget reads only the lower-case name
    if std::env::var_os("https_proxy").is_none()
        && let Some(proxy) = std::env::var_os("HTTPS_PROXY")
    {
        command.env("https_proxy", proxy);
    }
    run(command.arg(url))
}

/// Starts a downloader that writes the headers and then the body, and reads the headers.
/// None when the program is not installed.
fn run(command: &mut Command) -> Option<Result<Response, String>> {
    let mut child = match command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(child) => child,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
        Err(e) => return Some(Err(format!("network error: {e}"))),
    };
    let mut out = BufReader::new(child.stdout.take().expect("piped"));
    let Ok(Some(status)) = status_of(&mut out) else {
        let mut said = String::new();
        if let Some(mut errors) = child.stderr.take() {
            let _ = errors.read_to_string(&mut said);
        }
        let end = child.wait().map(|end| end.to_string()).unwrap_or_default();
        let why = if said.trim().is_empty() { end.as_str() } else { said.trim() };
        return Some(Err(format!("network error: {why}")));
    };
    let body = Piped { child, out, good: status < 300 };
    Some(Ok(Response { status, body: Box::new(body) }))
}

/// The status of the answer that the body belongs to: headers of redirects come before it.
fn status_of(from: &mut impl BufRead) -> io::Result<Option<u32>> {
    let mut line = Vec::new();
    loop {
        line.clear();
        from.read_until(b'\n', &mut line)?;
        let first = String::from_utf8_lossy(&line);
        let code: Option<u32> = first.strip_prefix("HTTP/").and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse().ok());
        let Some(status) = code else { return Ok(None) };
        let mut moved = false;
        loop {
            line.clear();
            if from.read_until(b'\n', &mut line)? == 0 {
                return Ok(None);
            }
            if line == b"\r\n" || line == b"\n" {
                break;
            }
            moved |= line.get(..9).is_some_and(|name| name.eq_ignore_ascii_case(b"location:"));
        }
        if status >= 200 && !(moved && status < 400) {
            return Ok(Some(status));
        }
    }
}

/// The rest of a downloader's output; the downloader is ended when this is dropped.
struct Piped {
    child: Child,
    out: BufReader<ChildStdout>,
    /// For a good answer, a failing exit means that the body was cut short.
    good: bool,
}

impl Read for Piped {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.out.read(buf)?;
        if read == 0 && !buf.is_empty() && self.good {
            let end = self.child.wait()?;
            if !end.success() {
                return Err(io::Error::other(format!("the download stopped ({end})")));
            }
        }
        Ok(read)
    }
}

impl Drop for Piped {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};

    const FILE: &[u8] = b"0123456789 the whole file, with a zero \0 and a line\r\n\r\nin it";

    #[test]
    fn the_status_is_that_of_the_answer_behind_the_redirects() {
        let mut head: &[u8] = b"HTTP/1.1 302 Found\r\nLocation: /b\r\n\r\nHTTP/2 206 \r\ncontent-length: 2\r\n\r\nok";
        assert_eq!(status_of(&mut head).unwrap(), Some(206));
        assert_eq!(head, b"ok");
        assert_eq!(status_of(&mut &b""[..]).unwrap(), None);
        assert_eq!(status_of(&mut &b"curl: no such host"[..]).unwrap(), None);
    }

    /// A server on this machine that knows redirects, ranges and a missing file.
    fn serve(mut to: TcpStream) {
        let mut ask = BufReader::new(to.try_clone().unwrap());
        let (mut path, mut from, mut line) = (String::new(), 0usize, String::new());
        while ask.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
            if path.is_empty() {
                path = line.split_whitespace().nth(1).unwrap_or_default().to_string();
            }
            if let Some(range) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                from = range.trim().trim_end_matches('-').parse().unwrap();
            }
            line.clear();
        }
        let (head, body) = match path.as_str() {
            "/moved" => ("302 Found\r\nLocation: /file".to_string(), &b""[..]),
            "/file" if from == 0 => ("200 OK".to_string(), FILE),
            "/file" if from < FILE.len() => {
                (format!("206 Partial Content\r\nContent-Range: bytes {from}-{}/{}", FILE.len() - 1, FILE.len()), &FILE[from..])
            }
            "/file" => (format!("416 Range Not Satisfiable\r\nContent-Range: bytes */{}", FILE.len()), &b""[..]),
            _ => ("404 Not Found".to_string(), &b"no such file"[..]),
        };
        let _ = write!(to, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        let _ = to.write_all(body);
    }

    #[test]
    fn curl_and_wget_give_the_status_and_the_body() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let home = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for to in listener.incoming().flatten() {
                std::thread::spawn(move || serve(to));
            }
        });
        let len = FILE.len() as u64;
        let mut tried = 0;
        for (tool, fetch, continues) in [("curl", curl as fn(&str, u64) -> _, true), ("wget", wget, false)] {
            for (path, from, status, body) in [
                ("/file", 0, 200, Some(FILE)),
                ("/moved", 0, 200, Some(FILE)),
                ("/file", 11, 206, Some(&FILE[11..])),
                ("/moved", 11, 206, Some(&FILE[11..])),
                ("/file", len, 416, None),
                ("/gone", 0, 404, None),
            ] {
                // wget gives the whole file whatever part was asked for
                let (status, body) = if !continues && from > 0 { (200, Some(FILE)) } else { (status, body) };
                let Some(answer) = fetch(&format!("{home}{path}"), from) else {
                    eprintln!("{tool} is not installed: not tried");
                    break;
                };
                let mut answer = answer.unwrap_or_else(|e| panic!("{tool} {path} from {from}: {e}"));
                assert_eq!(answer.status, status, "{tool} {path} from {from}");
                if let Some(body) = body {
                    let mut got = Vec::new();
                    answer.body.read_to_end(&mut got).unwrap();
                    assert_eq!(got, body, "{tool} {path} from {from}");
                }
                tried += 1;
            }
        }
        assert!(tried > 0, "neither curl nor wget is installed");
    }
}
