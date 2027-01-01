//! What can be said aloud in each of the recognizer's languages, and how each writes its marks.
//! The phrases are data (assets/commands.txt); only what differs by script lives here.

const TABLE: &str = include_str!("../assets/commands.txt");

/// Every mark a spoken one may replace, and that sits against the word before it.
pub const STOPS: &[char] = &[
    '.', ',', ';', ':', '!', '?', '\u{60C}', '\u{61B}', '\u{61F}', '\u{6D4}', '\u{3002}', '\u{FF0C}', '\u{3001}',
    '\u{FF01}', '\u{FF1F}', '\u{FF1A}', '\u{FF1B}', '\u{964}', '\u{589}', '\u{55D}', '\u{55E}', '\u{55C}', '\u{B7}',
    '\u{1362}', '\u{1363}', '\u{1364}', '\u{104B}', '\u{104A}', '\u{17D4}',
];

/// What a spoken command does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Said {
    /// A mark that sits against the word before it.
    Mark(&'static str),
    /// A mark that ends a sentence.
    End(&'static str),
    Open(&'static str),
    Break(&'static str),
    DropWord,
    DropSentence,
    DropLine,
}

/// The marks of a language in the table's order: . , ? ! : ; ( ) and the two quotes.
pub fn marks(code: &str) -> [&'static str; 10] {
    let mut m = [".", ",", "?", "!", ":", ";", "(", ")", "“", "”"];
    let mut quotes = |open, close| (m[8], m[9]) = (open, close);
    match code {
        "ar" | "fa" | "el" | "hy" | "fr" | "ru" | "uk" | "be" | "no" => quotes("«", "»"),
        "de" | "cs" | "sk" | "sl" | "hr" | "bs" | "is" | "lt" => quotes("„", "“"),
        "pl" | "hu" | "ro" | "bg" | "mk" | "sr" => quotes("„", "”"),
        "sv" | "fi" => quotes("”", "”"),
        "yue" | "ja" => quotes("「", "」"),
        _ => {}
    }
    match code {
        "ar" | "fa" => (m[1], m[2], m[5]) = ("،", "؟", "؛"),
        "ur" => (m[0], m[1], m[2], m[5]) = ("۔", "،", "؟", "؛"),
        "hi" | "bn" | "as" | "or" | "pa" => m[0] = "।",
        "zh" | "yue" | "ja" => {
            m[..8].copy_from_slice(&["。", "，", "？", "！", "：", "；", "（", "）"]);
            if code == "ja" {
                m[1] = "、";
            }
        }
        "el" => (m[2], m[5]) = (";", "·"),
        // the Armenian full stop is what the table calls its colon
        "hy" => (m[2], m[3], m[4]) = ("՞", "՜", "։"),
        "am" => (m[0], m[1], m[5]) = ("።", "፣", "፤"),
        "my" => (m[0], m[1]) = ("။", "၊"),
        "km" => m[0] = "។",
        _ => {}
    }
    m
}

/// Written without spaces, so a command has to be found inside a run of text.
pub fn unspaced(code: &str) -> bool {
    matches!(code, "zh" | "yue" | "ja" | "th" | "lo" | "km" | "my")
}

/// Nobody ends a sentence with these, so a command word after one is meant as a word.
pub fn articles(code: &str) -> &'static str {
    match code {
        "en" => "a an the each",
        "fa" => "یک یه هر چند این اون آن همین",
        "tr" | "az" => "bir",
        "de" => "ein eine einen einem einer der die das den dem",
        "fr" => "un une le la les ce cette des du au",
        "es" => "un una el la los las este esta ese al del",
        "it" => "un uno una il lo la gli le questo al del",
        "pt" => "um uma o a os as este esta no na",
        "nl" => "een de het dit deze",
        "sv" | "da" | "no" => "en ett et ei den det",
        _ => "",
    }
}

fn row(code: &str) -> Option<(&'static str, std::str::Split<'static, char>)> {
    TABLE.lines().filter(|l| !l.starts_with('#')).find_map(|l| {
        let mut fields = l.split('|');
        let c = fields.next()?;
        (c == code).then_some((c, fields))
    })
}

#[cfg(test)]
pub fn codes() -> impl Iterator<Item = &'static str> {
    TABLE.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split('|').next())
}

/// The table's own spelling of a language code, for places that keep it.
pub fn code(code: &str) -> Option<&'static str> {
    row(code).map(|r| r.0)
}

fn said(code: &str, i: usize, m: &[&'static str; 10]) -> Said {
    let ends = if code == "hy" { (2..=4).contains(&i) } else { matches!(i, 0 | 2 | 3) };
    match i {
        6 | 8 => Said::Open(m[i]),
        0..=9 if ends => Said::End(m[i]),
        0..=9 => Said::Mark(m[i]),
        10 => Said::Break("\n"),
        11 => Said::Break("\n\n"),
        12 => Said::DropWord,
        13 => Said::DropSentence,
        _ => Said::DropLine,
    }
}

/// Each way of saying a command in these languages, in their order: the phrase, what it does, whose it is.
pub fn phrases(langs: &[String]) -> Vec<(&'static str, Said, &'static str)> {
    let mut all = Vec::new();
    for (code, fields) in langs.iter().filter_map(|l| row(l)) {
        let m = marks(code);
        for (i, field) in fields.enumerate() {
            let what = said(code, i, &m);
            all.extend(field.split('/').filter(|p| !p.is_empty()).map(|p| (p, what, code)));
        }
    }
    all
}

/// For Settings: what you get, then every way to say it ("/" between them) in English and in `code`
/// (empty: no way yet).
pub fn listed(code: &str) -> Vec<(&'static str, &'static str, &'static str)> {
    let fields = |l: &str| -> Vec<&'static str> { row(l).map(|(_, f)| f.collect()).unwrap_or_default() };
    let (english, own, m) = (fields("en"), fields(code), marks(code));
    let gives = |i: usize| match i {
        0..=9 => m[i],
        10 => "↵",
        11 => "¶",
        _ => "⌫",
    };
    (0..english.len()).map(|i| (gives(i), english[i], own.get(i).copied().unwrap_or(""))).collect()
}

/// The first letter of a sentence, where the script has capitals (Georgian has none in running
/// text). `dotted`: Turkish and Azerbaijani keep the dot on a capital i.
pub fn capital(c: char, dotted: bool) -> Option<String> {
    if c == 'i' && dotted {
        return Some("İ".into());
    }
    (c.is_lowercase() && !('\u{10D0}'..='\u{10FF}').contains(&c)).then(|| c.to_uppercase().collect())
}

/// Any script's own digits, and the Arabic separators, as 0-9.
pub fn latin_digit(c: char) -> char {
    const ZEROS: [u32; 18] = [0x660, 0x6F0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66, 0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x17E0, 0xFF10];
    match c {
        '\u{66B}' => '.',
        '\u{66C}' => ',',
        c => ZEROS.iter().find(|&&z| (z..z + 10).contains(&(c as u32))).map_or(c, |&z| char::from(b'0' + (c as u32 - z) as u8)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_its_commands() {
        let codes: Vec<&str> = TABLE.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split('|').next()).collect();
        assert_eq!(codes.len(), 73);
        for code in codes {
            assert_ne!(crate::asr::language_name(code), code, "{code} is not a language of the recognizer");
            let (_, fields) = row(code).unwrap();
            assert_eq!(fields.count(), 15, "{code}");
            let all = phrases(&[code.to_string()]);
            assert!(all.iter().any(|p| matches!(p.1, Said::Break(_))), "{code} has no new line");
            assert!(all.iter().any(|p| matches!(p.1, Said::Mark(_) | Said::End(_))), "{code} has no punctuation");
        }
    }

    #[test]
    fn digits_of_every_script_become_latin() {
        let all: String = "۱۲ ١٢ १२ ১২ ੧੨ ૧૨ ୧୨ ௧௨ ౧౨ ೧೨ ൧൨ ๑๒ ໑໒ ༡༢ ၁၂ ១២ １２".chars().map(latin_digit).collect();
        assert_eq!(all, ["12"; 17].join(" "));
    }

    #[test]
    fn capitals_follow_the_script() {
        assert_eq!(capital('д', false).as_deref(), Some("Д"));
        assert_eq!(capital('é', false).as_deref(), Some("É"));
        assert_eq!(capital('i', true).as_deref(), Some("İ"));
        assert_eq!(capital('i', false).as_deref(), Some("I"));
        assert_eq!(capital('ა', false), None);
        assert_eq!(capital('س', false), None);
    }
}
