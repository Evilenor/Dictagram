//! `dictagram-cli mcp`: the commands as tools for AI agents, over stdin and stdout (Model Context
//! Protocol: the stateless 2026-07-28 form and the handshake of the versions before it).
use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use dictagram::json::{self, Node, quote};
use dictagram::subs::{STYLES, Style};

use super::{FORMATS, Fail, Options, engine, listed, one};

const MODERN: &str = "2026-07-28";
const OLDER: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const ABOUT: &str = "Speech to text that runs on this Windows PC; audio never leaves it. Pass absolute file paths. Pass `language` when you know what is spoken. Text and subtitles are in the spoken language: nothing is translated.";

const TOOLS: &str = r#"[
{"name":"transcribe","title":"Transcribe audio or video","description":"Turn the speech in audio or video files on this PC into text.","inputSchema":{"type":"object","properties":{"files":{"type":"array","items":{"type":"string"},"minItems":1,"description":"Absolute paths of the files"},"language":{"type":"string","description":"The one language spoken, e.g. fa, en, tr. Leave out to detect it."},"languages":{"type":"array","items":{"type":"string"},"description":"When the speech mixes languages: the codes to choose between"}},"required":["files"],"additionalProperties":false},"annotations":{"readOnlyHint":true,"openWorldHint":false}},
{"name":"make_subtitles","title":"Make subtitle files","description":"Write subtitle or transcript files beside each audio or video file and return their paths. Existing files are never overwritten.","inputSchema":{"type":"object","properties":{"files":{"type":"array","items":{"type":"string"},"minItems":1,"description":"Absolute paths of the files"},"formats":{"type":"array","items":{"type":"string","enum":["srt","vtt","txt","lrc","json"]},"description":"Default: srt"},"style":{"type":"string","enum":["standard","short","words"],"description":"standard: one line per subtitle; short: shorter lines; words: one word each"},"out_dir":{"type":"string","description":"Absolute folder for the new files; default: beside each file"},"language":{"type":"string","description":"The one language spoken, e.g. fa, en, tr. Leave out to detect it."},"languages":{"type":"array","items":{"type":"string"},"description":"When the speech mixes languages: the codes to choose between"}},"required":["files"],"additionalProperties":false},"annotations":{"readOnlyHint":false,"destructiveHint":false,"openWorldHint":false}},
{"name":"list_languages","title":"List installed languages","description":"The speech models installed on this PC. Only these languages can be transcribed.","inputSchema":{"type":"object","properties":{},"additionalProperties":false},"annotations":{"readOnlyHint":true,"openWorldHint":false}}
]"#;

/// Switched off on Dictagram's AI agents page. Read on every request, so it applies at once to
/// agents that are already running.
fn off() -> bool {
    !cfg!(test) && super::setting(&super::app_file("settings.txt"), "agent_server") == "false"
}

const OFF: &str = "Dictagram's agent server is switched off. The person can turn it on in Dictagram, under AI agents.";

pub fn serve() -> i32 {
    let (send, lines) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            if line.map_or(true, |l| send.send(l).is_err()) {
                break;
            }
        }
    });
    let mut waiting = VecDeque::new();
    loop {
        let Some(line) = waiting.pop_front().or_else(|| lines.recv().ok()) else { return 0 };
        if let Some(reply) = handle(&line, &lines, &mut waiting) {
            write(&reply);
        }
    }
}

/// One message per line; a client that has gone ends the program.
fn write(message: &str) {
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{message}").and_then(|()| out.flush()).is_err() {
        std::process::exit(0);
    }
}

fn reply(id: &str, result: &str) -> String {
    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}")
}

fn refuse(id: &str, code: i32, message: &str, data: &str) -> String {
    let data = if data.is_empty() { String::new() } else { format!(",\"data\":{data}") };
    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":{code},\"message\":{}{data}}}}}", quote(message))
}

fn raw<'a>(line: &'a str, node: Option<&Node>) -> Option<&'a str> {
    node.map(|n| &line[n.start..n.end])
}

fn server_info() -> String {
    format!("{{\"name\":\"dictagram\",\"title\":\"Dictagram\",\"version\":\"{}\"}}", env!("CARGO_PKG_VERSION"))
}

fn handle(line: &str, lines: &Receiver<String>, waiting: &mut VecDeque<String>) -> Option<String> {
    // some shells put a byte-order mark before the first line
    let line = line.trim_start_matches('\u{feff}');
    if line.trim().is_empty() {
        return None;
    }
    let Ok(root) = json::parse(line) else { return Some(refuse("null", -32700, "not valid JSON", "")) };
    // notifications and replies need no answer
    let (id, method) = (raw(line, root.get("id"))?, root.get("method").and_then(Node::text)?);
    let params = root.get("params");
    let meta = params.and_then(|p| p.get("_meta"));
    let version = meta.and_then(|m| m.get("io.modelcontextprotocol/protocolVersion")).and_then(Node::text);
    if let Some(v) = version.filter(|v| *v != MODERN && !OLDER.contains(v)) {
        return Some(refuse(id, -32022, "Unsupported protocol version", &format!("{{\"supported\":[\"{MODERN}\"],\"requested\":{}}}", quote(v))));
    }
    let modern = version == Some(MODERN);
    // every result of the stateless form says what kind it is
    let done = |body: &str| {
        let kind = if modern { "\"resultType\":\"complete\"" } else { "" };
        let comma = if modern && !body.is_empty() { "," } else { "" };
        Some(reply(id, &format!("{{{kind}{comma}{body}}}")))
    };
    let cache = if modern { ",\"ttlMs\":60000,\"cacheScope\":\"public\"" } else { "" };
    match method {
        "initialize" => {
            let asked = params.and_then(|p| p.get("protocolVersion")).and_then(Node::text);
            let agreed = asked.filter(|v| OLDER.contains(v)).unwrap_or(OLDER[0]);
            done(&format!("\"protocolVersion\":\"{agreed}\",\"capabilities\":{{\"tools\":{{}}}},\"serverInfo\":{},\"instructions\":{}", server_info(), quote(ABOUT)))
        }
        "server/discover" => Some(reply(id, &format!(
            "{{\"resultType\":\"complete\",\"supportedVersions\":[\"{MODERN}\"],\"capabilities\":{{\"tools\":{{}}}},\"_meta\":{{\"io.modelcontextprotocol/serverInfo\":{}}},\"instructions\":{},\"ttlMs\":3600000,\"cacheScope\":\"public\"}}",
            server_info(),
            quote(ABOUT)
        ))),
        "ping" => done(""),
        "tools/list" if off() => done(&format!("\"tools\":[]{cache}")),
        "tools/list" => done(&format!("\"tools\":{}{cache}", TOOLS.replace('\n', ""))),
        "tools/call" if off() => done(&format!("\"content\":[{{\"type\":\"text\",\"text\":{}}}],\"isError\":true", quote(OFF))),
        "tools/call" => {
            let name = params.and_then(|p| p.get("name")).and_then(Node::text).unwrap_or_default();
            let arguments = params.and_then(|p| p.get("arguments"));
            let mut call = Call { id, token: raw(line, meta.and_then(|m| m.get("progressToken"))), lines, waiting, cancelled: false };
            let answer = match name {
                "transcribe" => call.files(arguments, false),
                "make_subtitles" => call.files(arguments, true),
                "list_languages" => listed(true).map(|text| (text, true)),
                _ => return Some(refuse(id, -32602, &format!("unknown tool: {name}"), "")),
            };
            if call.cancelled {
                return None;
            }
            let (text, ok) = answer.unwrap_or_else(|e| match e {
                Fail::Usage(t) | Fail::Run(t) => (t, false),
            });
            done(&format!("\"content\":[{{\"type\":\"text\",\"text\":{}}}],\"isError\":{}", quote(text.trim_end()), !ok))
        }
        _ => Some(refuse(id, -32601, "Method not found", "")),
    }
}

/// A tool call while it runs.
struct Call<'a> {
    id: &'a str,
    token: Option<&'a str>,
    lines: &'a Receiver<String>,
    waiting: &'a mut VecDeque<String>,
    cancelled: bool,
}

impl Call<'_> {
    /// Reads what came in meanwhile: pings are answered, a cancel stops the work.
    fn listen(&mut self) {
        while let Ok(line) = self.lines.try_recv() {
            let Ok(root) = json::parse(&line) else { continue };
            let method = root.get("method").and_then(Node::text);
            if method == Some("notifications/cancelled") {
                let id = raw(&line, root.get("params").and_then(|p| p.get("requestId")));
                if id == Some(self.id) {
                    self.cancelled = true;
                } else {
                    // a call that has not started yet is simply dropped
                    self.waiting.retain(|w| json::parse(w).map_or(true, |r| raw(w, r.get("id")) != id));
                }
            } else if method == Some("ping") && root.get("id").is_some() {
                write(&reply(raw(&line, root.get("id")).unwrap_or("null"), "{}"));
            } else {
                self.waiting.push_back(line);
            }
        }
    }

    fn files(&mut self, arguments: Option<&Node>, subtitles: bool) -> Result<(String, bool), Fail> {
        let o = options(arguments, subtitles)?;
        let mut e = engine(&o)?;
        let (mut rows, mut worked) = (Vec::new(), false);
        let mut told = 0;
        for (n, file) in o.files.iter().enumerate() {
            let result = catch_unwind(AssertUnwindSafe(|| {
                one(&mut e, &o, file, subtitles, &mut |part| {
                    self.listen();
                    let percent = ((n as f32 + part) * 100.0 / o.files.len() as f32) as u32;
                    if let Some(token) = self.token.filter(|_| percent > told) {
                        told = percent;
                        write(&format!("{{\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\",\"params\":{{\"progressToken\":{token},\"progress\":{percent},\"total\":100}}}}"));
                    }
                    !self.cancelled
                })
            }))
            .unwrap_or_else(|_| Err("the recognizer stopped unexpectedly".into()));
            self.listen();
            if self.cancelled {
                break;
            }
            let name = quote(&file.display().to_string());
            match result {
                Ok(done) => {
                    worked = true;
                    let body = if subtitles {
                        let written: Vec<String> = done.written.iter().map(|p| quote(&p.display().to_string())).collect();
                        format!("\"written\":[{}]", written.join(","))
                    } else {
                        format!("\"text\":{}", quote(&done.text))
                    };
                    rows.push(format!("{{\"file\":{name},\"ok\":true,\"language\":{},{body}}}", quote(&done.language)));
                }
                Err(why) => {
                    rows.push(format!("{{\"file\":{name},\"ok\":false,\"error\":{}}}", quote(&why)));
                    e = engine(&o)?;
                }
            }
        }
        Ok((format!("{{\"files\":[{}]}}", rows.join(",")), worked))
    }
}

/// Only files on this PC: a network path would make Windows sign in to whoever it names.
fn local_path(text: &str) -> Result<PathBuf, Fail> {
    let path = Path::new(text);
    if text.starts_with("\\\\") || text.starts_with("//") || !path.is_absolute() {
        return Err(Fail::Usage(format!("'{text}' is not an absolute path on this PC")));
    }
    Ok(path.to_path_buf())
}

fn options(arguments: Option<&Node>, subtitles: bool) -> Result<Options, Fail> {
    let get = |key: &str| arguments.and_then(|a| a.get(key));
    // a single value is taken for a list of one
    let list = |key: &str| -> Vec<String> {
        let Some(node) = get(key) else { return Vec::new() };
        match node.text() {
            Some(one) => vec![one.to_string()],
            None => node.items().iter().filter_map(Node::text).map(String::from).collect(),
        }
    };
    let files = list("files").iter().map(|f| local_path(f)).collect::<Result<Vec<_>, _>>()?;
    if files.is_empty() {
        return Err(Fail::Usage("name at least one file in `files`".into()));
    }
    let mut formats = list("formats");
    if let Some(bad) = formats.iter().find(|f| !FORMATS.contains(&f.as_str())) {
        return Err(Fail::Usage(format!("unknown format '{bad}', use: {}", FORMATS.join(", "))));
    }
    if formats.is_empty() {
        formats.push("srt".into());
    }
    let style = match get("style").and_then(Node::text) {
        Some(name) => STYLES.into_iter().find(|s| s.name() == name).ok_or_else(|| Fail::Usage(format!("unknown style '{name}'")))?,
        None => Style::Standard,
    };
    let out = match get("out_dir").and_then(Node::text).filter(|_| subtitles) {
        Some(dir) => Some(local_path(dir)?),
        None => None,
    };
    let mut forced = get("language").and_then(Node::text).filter(|l| !l.is_empty()).map(String::from);
    let mut only = list("languages");
    if forced.is_none() && only.len() == 1 {
        forced = only.pop();
    }
    Ok(Options { files, forced, only, formats: formats.join(","), style, out, json: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(line: &str) -> Option<String> {
        let (_send, lines) = channel::<String>();
        handle(line, &lines, &mut VecDeque::new())
    }

    fn result(line: &str) -> Node {
        let text = ask(line).unwrap();
        let root = json::parse(&text).unwrap();
        assert!(!text.contains('\n') && text.is_ascii(), "{text}");
        json::parse(&text[root.get("result").unwrap().start..root.get("result").unwrap().end]).unwrap()
    }

    #[test]
    fn both_protocol_forms_are_answered() {
        let old = result(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
        assert_eq!(old.get("protocolVersion").and_then(Node::text), Some("2025-06-18"));
        assert!(old.get("resultType").is_none());
        let meta = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}"#;
        let found = result(&format!(r#"{{"jsonrpc":"2.0","id":"d","method":"server/discover","params":{{{meta}}}}}"#));
        assert_eq!(found.get("supportedVersions").unwrap().items()[0].text(), Some("2026-07-28"));
        let list = result(&format!(r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{{{meta}}}}}"#));
        assert_eq!((list.get("tools").unwrap().items().len(), list.get("resultType").and_then(Node::text)), (3, Some("complete")));
        assert!(ask(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        assert!(ask(r#"{"jsonrpc":"2.0","id":3,"method":"resources/list"}"#).unwrap().contains("-32601"));
        assert!(ask("{").unwrap().contains("-32700"));
        let odd = r#"{"jsonrpc":"2.0","id":4,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"1999-01-01"}}}"#;
        assert!(ask(odd).unwrap().contains("-32022"));
    }

    #[test]
    fn a_tool_refuses_what_it_should() {
        for arguments in [r#"{}"#, r#"{"files":["a.mp3"]}"#, r#"{"files":["\\\\server\\share\\a.mp3"]}"#, r#"{"files":["C:\\a.mp3"],"formats":["doc"]}"#] {
            let text = ask(&format!(r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"make_subtitles","arguments":{arguments}}}}}"#)).unwrap();
            assert!(text.contains("\"isError\":true"), "{arguments}: {text}");
        }
    }
}
