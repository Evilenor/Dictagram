//! JSON with comments, trailing commas and bare names, read with the place of every member, so
//! another program's settings file can be changed without touching the rest of it.

pub struct Node {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

pub enum Kind {
    Object(Vec<Member>),
    Array(Vec<Node>),
    Text(String),
    /// A number, true, false or null.
    Word,
}

pub struct Member {
    pub name: String,
    pub start: usize,
    pub value: Node,
}

impl Node {
    pub fn members(&self) -> &[Member] {
        match &self.kind {
            Kind::Object(m) => m,
            _ => &[],
        }
    }

    /// The last one of a name wins, as it does for the programs that read these files.
    pub fn get(&self, name: &str) -> Option<&Node> {
        self.members().iter().rev().find(|m| m.name == name).map(|m| &m.value)
    }

    pub fn text(&self) -> Option<&str> {
        match &self.kind {
            Kind::Text(t) => Some(t),
            _ => None,
        }
    }

    pub fn items(&self) -> &[Node] {
        match &self.kind {
            Kind::Array(a) => a,
            _ => &[],
        }
    }
}

pub fn parse(source: &str) -> Result<Node, String> {
    let mut r = Reader { s: source, at: 0 };
    let node = r.value(0)?;
    r.skip();
    if r.at != source.len() {
        return Err(r.wrong("something follows the end"));
    }
    Ok(node)
}

/// The first place at or after `at` that is neither space nor comment.
pub fn skip(source: &str, mut at: usize) -> usize {
    let bytes = source.as_bytes();
    loop {
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if source[at..].starts_with("//") {
            at += source[at..].find('\n').unwrap_or(source.len() - at);
        } else if source[at..].starts_with("/*") {
            at += source[at + 2..].find("*/").map_or(source.len() - at, |n| n + 4);
        } else {
            return at;
        }
    }
}

/// A JSON string in plain ASCII, so no console code page can garble Persian or Chinese.
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            ' '..='~' => out.push(c),
            _ => c.encode_utf16(&mut [0; 2]).iter().for_each(|u| out.push_str(&format!("\\u{u:04x}"))),
        }
    }
    out.push('"');
    out
}

/// `source` with `name` inside the objects `path` set to `value` (JSON, "\n" between its lines) and
/// everything else untouched, comments included. Objects missing on the way are made.
pub fn put(source: &str, path: &[&str], name: &str, value: &str) -> Result<String, String> {
    let nl = if source.contains("\r\n") { "\r\n" } else { "\n" };
    let source = if source.trim().is_empty() { "{}" } else { source };
    let root = parse(source)?;
    let mut node = &root;
    let (mut name, mut value) = (name.to_string(), value.to_string());
    for (i, key) in path.iter().enumerate() {
        match node.get(key) {
            Some(next) => node = next,
            None => {
                // what is left goes in wrapped by the objects that are not there yet
                value = format!("{{\n  {}: {}\n}}", quote(&name), value.replace('\n', "\n  "));
                for missing in path[i + 1..].iter().rev() {
                    value = format!("{{\n  {}: {}\n}}", quote(missing), value.replace('\n', "\n  "));
                }
                name = key.to_string();
                break;
            }
        }
    }
    if !matches!(node.kind, Kind::Object(_)) {
        return Err(format!("'{}' is not a group of settings in this file", path.join(".")));
    }
    let indent = |at: usize| {
        let line = source[..at].rfind('\n').map_or(0, |n| n + 1);
        source[line..].chars().take_while(|c| *c == ' ' || *c == '\t').collect::<String>()
    };
    let members = node.members();
    let mut out = source.to_string();
    if let Some(old) = members.iter().rev().find(|m| m.name == name) {
        out.replace_range(old.value.start..old.value.end, &value.replace('\n', &format!("{nl}{}", indent(old.start))));
        return Ok(out);
    }
    let outer = indent(node.start);
    let unit = if source.contains("\n\t") { "\t" } else { "  " };
    let inner = members.first().map(|m| indent(m.start)).filter(|i| i.len() > outer.len()).unwrap_or_else(|| format!("{outer}{unit}"));
    let brace = node.end - 1;
    // after whatever stands before the closing brace, a comment included
    let at = source[..brace].trim_end().len();
    let mut text = format!("{nl}{inner}{}: {}", quote(&name), value.replace('\n', &format!("{nl}{inner}")));
    if !source[at..brace].contains('\n') {
        text = format!("{text}{nl}{outer}");
    }
    out.insert_str(at, &text);
    if let Some(last) = members.last()
        && source.as_bytes().get(skip(source, last.value.end)) != Some(&b',')
    {
        out.insert(last.value.end, ',');
    }
    Ok(out)
}

/// `source` without the member `name` of the objects `path`; `None` when it has none.
pub fn cut(source: &str, path: &[&str], name: &str) -> Result<Option<String>, String> {
    let root = parse(source)?;
    let mut node = &root;
    for key in path {
        match node.get(key) {
            Some(next) => node = next,
            None => return Ok(None),
        }
    }
    let members = node.members();
    let Some(i) = members.iter().rposition(|m| m.name == name) else { return Ok(None) };
    let bytes = source.as_bytes();
    let mut from = members[i].start;
    while from > 0 && matches!(bytes[from - 1], b' ' | b'\t') {
        from -= 1;
    }
    let mut to = members[i].value.end;
    let next = skip(source, to);
    let followed = bytes.get(next) == Some(&b',');
    if followed {
        to = next + 1;
    }
    // the whole line goes when nothing else is on it
    let rest = &source[to..];
    let blank = rest.len() - rest.trim_start_matches([' ', '\t', '\r']).len();
    if rest[blank..].starts_with('\n') && (from == 0 || bytes[from - 1] == b'\n') {
        to += blank + 1;
    }
    let mut out = source.to_string();
    out.replace_range(from..to, "");
    if !followed && i > 0 {
        let comma = skip(source, members[i - 1].value.end);
        if bytes.get(comma) == Some(&b',') {
            out.remove(comma);
        }
    }
    Ok(Some(out))
}

struct Reader<'a> {
    s: &'a str,
    at: usize,
}

impl<'a> Reader<'a> {
    fn wrong(&self, what: &str) -> String {
        format!("{what}, line {}", self.s.as_bytes()[..self.at.min(self.s.len())].iter().filter(|b| **b == b'\n').count() + 1)
    }

    fn skip(&mut self) {
        self.at = skip(self.s, self.at);
    }

    fn peek(&self) -> Option<u8> {
        self.s.as_bytes().get(self.at).copied()
    }

    /// Past a comma, or stopped before `close`.
    fn comma(&mut self, close: u8) -> Result<(), String> {
        self.skip();
        match self.peek() {
            Some(b',') => self.at += 1,
            Some(c) if c == close => {}
            _ => return Err(self.wrong("a ',' is missing")),
        }
        self.skip();
        Ok(())
    }

    fn value(&mut self, depth: u32) -> Result<Node, String> {
        if depth > 96 {
            return Err(self.wrong("nested too deeply"));
        }
        self.skip();
        let start = self.at;
        let kind = match self.peek() {
            Some(b'{') => {
                self.at += 1;
                self.skip();
                let mut members = Vec::new();
                while self.peek() != Some(b'}') {
                    let start = self.at;
                    let name = match self.peek() {
                        Some(b'"' | b'\'') => self.string()?,
                        _ => self.word()?.to_string(),
                    };
                    self.skip();
                    if self.peek() != Some(b':') {
                        return Err(self.wrong("a ':' is missing"));
                    }
                    self.at += 1;
                    let value = self.value(depth + 1)?;
                    members.push(Member { name, start, value });
                    self.comma(b'}')?;
                }
                self.at += 1;
                Kind::Object(members)
            }
            Some(b'[') => {
                self.at += 1;
                self.skip();
                let mut items = Vec::new();
                while self.peek() != Some(b']') {
                    items.push(self.value(depth + 1)?);
                    self.comma(b']')?;
                }
                self.at += 1;
                Kind::Array(items)
            }
            Some(b'"' | b'\'') => Kind::Text(self.string()?),
            _ => {
                let word = self.word()?;
                if !(matches!(word, "true" | "false" | "null") || word.parse::<f64>().is_ok() || word.starts_with("0x")) {
                    return Err(self.wrong("an unknown word"));
                }
                Kind::Word
            }
        };
        Ok(Node { start, end: self.at, kind })
    }

    fn word(&mut self) -> Result<&'a str, String> {
        let rest = &self.s[self.at..];
        let n = rest.find(|c: char| !(c.is_alphanumeric() || "_$+-.".contains(c))).unwrap_or(rest.len());
        if n == 0 {
            return Err(self.wrong("a value is missing"));
        }
        self.at += n;
        Ok(&rest[..n])
    }

    fn string(&mut self) -> Result<String, String> {
        let quote = char::from(self.peek().unwrap_or(b'"'));
        self.at += 1;
        let mut out = String::new();
        let mut chars = self.s[self.at..].char_indices();
        let mut high = None;
        while let Some((i, c)) = chars.next() {
            if c == quote {
                self.at += i + 1;
                return Ok(out);
            }
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next().map(|x| x.1) {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('b') => out.push('\u{8}'),
                Some('f') => out.push('\u{c}'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).map(|x| x.1).collect();
                    let unit = u32::from_str_radix(&hex, 16).map_err(|_| self.wrong("a broken \\u escape"))?;
                    match (high.take(), unit) {
                        (_, 0xD800..=0xDBFF) => high = Some(unit),
                        (Some(h), 0xDC00..=0xDFFF) => out.extend(char::from_u32(0x10000 + ((h - 0xD800) << 10) + (unit - 0xDC00))),
                        _ => out.push(char::from_u32(unit).unwrap_or('\u{fffd}')),
                    }
                }
                Some(other) => out.push(other),
                None => break,
            }
        }
        Err(self.wrong("a quote is not closed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_settings_files_agents_write() {
        let text = "// mine\n{ \"a\": [1, -2.5e3, true, null,], /* c */ b: 'x\\u0633\\ud83d\\ude00', }";
        let root = parse(text).unwrap();
        assert_eq!(root.get("a").unwrap().items().len(), 4);
        assert_eq!(root.get("b").and_then(Node::text), Some("x\u{633}\u{1f600}"));
        assert!(parse("{\"a\": }").is_err() && parse("{\"a\": 1} x").is_err() && parse("{\"a\"").is_err());
        assert_eq!(parse(&quote("a\"\\\u{633}")).unwrap().text(), Some("a\"\\\u{633}"));
    }

    #[test]
    fn a_change_leaves_the_rest_alone() {
        let text = "{\r\n  // keep me\r\n  \"theme\": \"dark\",\r\n  \"mcpServers\": {\r\n    \"other\": { \"command\": \"x\" } // mine\r\n  }\r\n}\r\n";
        let added = put(text, &["mcpServers"], "dictagram", "{\n  \"command\": \"d\"\n}").unwrap();
        assert!(added.contains("// keep me") && added.contains("// mine\r\n") && !added.replace("\r\n", "").contains('\n'));
        let root = parse(&added).unwrap();
        assert_eq!(root.get("mcpServers").unwrap().members().len(), 2);
        let back = cut(&added, &["mcpServers"], "dictagram").unwrap().unwrap();
        assert!(back.contains("// mine") && parse(&back).unwrap().get("mcpServers").unwrap().members().len() == 1);
        assert_eq!(cut(&back, &["mcpServers"], "dictagram").unwrap(), None);
    }

    #[test]
    fn missing_groups_are_made_and_odd_shapes_refused() {
        for start in ["", "{}", "{\n}\n", "{\"a\": 1,}", "{ /* c */ }", "{\"mcp\": {}}"] {
            let out = put(start, &["mcp", "servers"], "d", "{\n  \"x\": 1\n}").unwrap();
            let root = parse(&out).unwrap();
            assert!(root.get("mcp").and_then(|n| n.get("servers")).and_then(|n| n.get("d")).is_some(), "{start} -> {out}");
            let twice = put(&out, &["mcp", "servers"], "d", "2").unwrap();
            assert_eq!(parse(&twice).unwrap().get("mcp").unwrap().get("servers").unwrap().members().len(), 1);
            assert!(parse(&cut(&out, &["mcp", "servers"], "d").unwrap().unwrap()).is_ok());
        }
        assert!(put("{\"mcpServers\": []}", &["mcpServers"], "d", "1").is_err());
        assert!(put("not json", &["mcpServers"], "d", "1").is_err());
    }
}
