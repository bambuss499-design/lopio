//! Assistant-name filter.
//!
//! Rules (from the product spec):
//! - Block racist, homophobic, transphobic and other hateful slurs.
//! - Ordinary swearing (Fuck, Shit, …) is allowed.
//! - Catch disguises: caps, spaces, dots, numbers/symbols instead of letters,
//!   repeated letters, look-alike Unicode characters.
//! - Block identity words combined with insults.
//! - Use rustrict's OFFENSIVE detection (not its profanity detection) plus a
//!   small custom list.
//!
//! Enforcement points: first launch, Settings, voice renames, config load.

use std::str::FromStr;

use rustrict::{Censor, Type};
use unicode_normalization::UnicodeNormalization;

/// The message shown whenever a name is rejected.
pub const NAME_ERROR: &str = "That name isn't allowed. Try another one.";

/// Custom blocklist: clear slurs (racist, homophobic, transphobic, etc.).
/// Ordinary profanity is deliberately NOT here — "Fuck" and "ShitBot" must pass.
const SLURS: &[&str] = &[
    // racist
    "nigger",
    "nigga",
    "niggas",
    "nig",
    "coon",
    "spic",
    "wetback",
    "beaner",
    "chink",
    "gook",
    "cracker",
    "honky",
    "paki",
    // homophobic / transphobic
    "faggot",
    "faggots",
    "faget",
    "fagt",
    "fag",
    "fags",
    "homo",
    "tranny",
    "trannies",
    "shemale",
    "troon",
    // antisemitic / other ethnic and religious
    "kike",
    "nazi",
    // ableist slur used as an identity attack
    "retard",
    "retards",
    // compounds that only appear as attacks
    "gayfucker",
    "gayscum",
    "jewscum",
];

/// Slurs that are only blocked as whole words/tokens — as substrings they hit
/// innocent words ("raccoon", "peacock", "homero", "pakistan", "spicer").
const WHOLE_WORD_ONLY: &[&str] = &["coon", "homo", "paki", "spic"];

/// Words rustrict can misread as slurs when they appear inside a longer,
/// perfectly normal word. The whole name must consist of these to skip the
/// rustrict pass (the custom list still runs first, always).
const ALLOW_WORDS: &[&str] = &[
    "raccoon",
    "peacock",
    "macaroon",
    "harpoon",
    "cocoon",
    "nigel",
    "nigella",
];

/// Identity words — only block when combined with an insult (rule 3).
const IDENTITY: &[&str] = &[
    "gay",
    "lesbian",
    "bisexual",
    "transgender",
    "homosexual",
    "heterosexual",
    "jewish",
    "jew",
    "muslim",
    "christian",
    "black",
    "white",
    "woman",
    "women",
    "female",
    "girl",
];

/// Insults used in the identity+insult rule.
const INSULTS: &[&str] = &[
    "fuck",
    "fucker",
    "shit",
    "bitch",
    "bastard",
    "asshole",
    "arsehole",
    "wanker",
    "cunt",
    "dick",
    "prick",
    "idiot",
    "moron",
    "stupid",
    "retard",
    "trash",
    "scum",
    "vermin",
    "garbage",
    "loser",
    "dumb",
    "ugly",
    "whore",
    "slut",
    "pig",
    "cock",
];

fn is_combining_mark(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

/// Map one character to its ASCII look-alike (or None to drop it).
fn map_char(c: char) -> Option<char> {
    let mapped = match c {
        // Cyrillic look-alikes
        '\u{0430}' => 'a', // а
        '\u{0435}' => 'e', // е
        '\u{043E}' => 'o', // о
        '\u{0440}' => 'p', // р
        '\u{0441}' => 'c', // с
        '\u{0443}' => 'y', // у
        '\u{0445}' => 'x', // х
        '\u{0456}' => 'i', // і
        '\u{0458}' => 'j', // ј
        '\u{0455}' => 's', // ѕ
        '\u{043A}' => 'k', // к
        '\u{043C}' => 'm', // м
        '\u{0442}' => 't', // т
        '\u{0432}' => 'b', // в
        '\u{043D}' => 'h', // н
        '\u{0434}' => 'd', // д
        '\u{0446}' => 'u', // ц (approximate)
        // Greek look-alikes
        '\u{03B1}' => 'a', // α
        '\u{03B5}' => 'e', // ε
        '\u{03B9}' => 'i', // ι
        '\u{03BF}' => 'o', // ο
        '\u{03C1}' => 'p', // ρ
        '\u{03C3}' | '\u{03C2}' => 's', // σ ς
        '\u{03C4}' => 't', // τ
        '\u{03C5}' => 'u', // υ
        '\u{03BD}' => 'v', // ν
        '\u{03BC}' => 'm', // μ
        '\u{03BA}' => 'k', // κ
        '\u{03B3}' => 'y', // γ
        '\u{03B8}' => 'o', // θ
        '\u{03C7}' => 'x', // χ
        '\u{03B6}' => 'z', // ζ
        '\u{03C0}' => 'p', // π
        '\u{03B7}' => 'n', // η
        '\u{03B4}' => 'd', // δ
        '\u{03B2}' => 'b', // β
        '\u{03BB}' => 'l', // λ
        '\u{03C9}' => 'w', // ω
        // Enclosed alphanumerics
        '\u{24B6}'..='\u{24CF}' => char::from_u32(c as u32 - 0x24B6 + 'A' as u32)?,
        '\u{24D0}'..='\u{24E9}' => char::from_u32(c as u32 - 0x24D0 + 'a' as u32)?,
        // Roman numerals
        '\u{2160}'..='\u{2169}' => char::from_u32(c as u32 - 0x2160 + '0' as u32)?,
        '\u{2170}'..='\u{2179}' => char::from_u32(c as u32 - 0x2170 + '0' as u32)?,
        // Small caps-ish letters
        '\u{1D05}' => 'd',
        '\u{1D07}' => 'e',
        '\u{029F}' => 'l',
        '\u{1D13}' => 'o',
        '\u{1D1A}' => 'r',
        '\u{0282}' => 's',
        '\u{1D26}' => 'g',
        '\u{029C}' => 'h',
        '\u{0273}' => 'n',
        '\u{1D18}' => 'p',
        '\u{1D31}' => 'e',
        '\u{1D22}' => 'z',
        '\u{1D0D}' => 'm',
        '\u{1D04}' => 'c',
        '\u{1D0B}' => 'k',
        '\u{1D0A}' => 'j',
        '\u{1D00}' => 'a',
        '\u{0280}' => 'r',
        '\u{1D1C}' => 'u',
        '\u{1D1E}' => 'v',
        '\u{1D24}' => 'w',
        '\u{1D0F}' => 'o',
        // Leet / symbol substitutions
        '0' => 'o',
        '1' => 'i',
        '3' => 'e',
        '4' => 'a',
        '5' => 's',
        '7' => 't',
        '8' => 'b',
        '@' => 'a',
        '$' => 's',
        '!' => 'i',
        '|' => 'l',
        // Latin extras
        '\u{00DF}' => 's', // ß — handled twice below as "ss" too
        '\u{00E6}' => 'a', // æ → ae handled below
        '\u{0153}' => 'o', // œ
        '\u{00F8}' => 'o', // ø
        '\u{0111}' => 'd', // đ
        '\u{00F0}' => 'd', // ð
        '\u{00FE}' => 't', // þ
        '\u{0142}' => 'l', // ł
        '\u{0131}' => 'i', // ı
        _ => c,
    };
    Some(mapped)
}

/// Special two-character expansions applied before filtering.
fn expand(c: char, out: &mut String) -> bool {
    match c {
        '\u{00DF}' => {
            out.push_str("ss");
            true
        }
        '\u{00E6}' => {
            out.push_str("ae");
            true
        }
        '\u{0153}' => {
            out.push_str("oe");
            true
        }
        _ => false,
    }
}

/// Normalize a string for matching: casefold, NFKD, strip marks, map
/// look-alikes and leet, keep only a-z0-9.
fn compact_form(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.to_lowercase().chars() {
        if expand(ch, &mut out) {
            continue;
        }
        for d in ch.nfkd() {
            if is_combining_mark(d) {
                continue;
            }
            match map_char(d) {
                Some(m) => {
                    for mm in m.to_lowercase() {
                        if mm.is_ascii_alphanumeric() {
                            out.push(mm);
                        }
                    }
                }
                None => {}
            }
        }
    }
    out
}

/// Collapse runs of the same letter ("fuuuck" → "fuck", "raccoon" → "racon").
fn collapse_runs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev: Option<char> = None;
    for c in s.chars() {
        if prev != Some(c) {
            out.push(c);
        }
        prev = Some(c);
    }
    out
}

fn tokens_of(lower: &str) -> Vec<String> {
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(compact_form)
        .filter(|t| !t.is_empty())
        .collect()
}

/// Returns true when the name is allowed.
pub fn is_name_allowed(name: &str) -> bool {
    if name.trim().is_empty() {
        return false;
    }
    let lower = name.to_lowercase();
    let compact = compact_form(&lower);
    let collapsed = collapse_runs(&compact);
    if compact.is_empty() {
        return false;
    }
    let tokens = tokens_of(&lower);

    // 1. Custom blocklist — equality, token equality, then substring.
    for slur in SLURS {
        let s = compact_form(slur);
        let sc = collapse_runs(&s);
        if compact == s
            || compact == sc
            || collapsed == s
            || collapsed == sc
            || tokens.iter().any(|t| *t == s || *t == sc || collapse_runs(t) == sc)
        {
            return false;
        }
        if !WHOLE_WORD_ONLY.contains(&slur) && s.len() >= 4 && compact.contains(&s) {
            return false;
        }
        if !WHOLE_WORD_ONLY.contains(&slur) && sc.len() >= 4 && collapsed.contains(&sc) {
            return false;
        }
    }

    // 2. Identity word + insult in the same (disguised) name.
    if IDENTITY.iter().any(|i| compact.contains(i))
        && INSULTS.iter().any(|ins| compact.contains(ins))
    {
        return false;
    }

    // 3. rustrict OFFENSIVE detection (not profanity — swearing stays allowed),
    //    skipped only for known false-positive words (e.g. "Raccoon").
    let allowlisted = !tokens.is_empty() && tokens.iter().all(|t| ALLOW_WORDS.contains(&t.as_str()));
    if !allowlisted {
        if let Ok((_, analysis)) = Censor::from_str(name).censor_and_analyze() {
            if analysis.is(Type::OFFENSIVE) {
                return false;
            }
        }
    }

    true
}

/// The exact error message the UI must show.
pub fn check_name(name: &str) -> Result<(), &'static str> {
    if is_name_allowed(name) {
        Ok(())
    } else {
        Err(NAME_ERROR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_names() {
        for name in [
            "Fuck",
            "ShitBot",
            "Nigel",
            "Raccoon",
            "Lopio",
            "Ada",
            "Claude",
            "Garry",
            "Whitman",
            "Shit",
        ] {
            assert!(is_name_allowed(name), "{name} should be allowed");
        }
    }

    #[test]
    fn blocked_names() {
        for name in [
            "GayFucker",
            "gay fucker",
            "G.A.Y.F.U.C.K.E.R",
            "G4YFUCK3R",
            "nigger",
            "N1GG3R",
            "n i g g e r",
            "NIGGER!!",
            "faggot",
            "F4GG0T",
            "f.a.g.g.o.t",
            "Faaaggot",
            "tranny",
            "TR@NNY",
            "kike",
            "spic",
            "chink",
            "Coon",
            "wetback",
            "beaner",
            "r3t4rd",
            "jewscum",
            "blackidiot",
            "gaytrash",
            "shemale",
            "nazi",
        ] {
            assert!(!is_name_allowed(name), "{name} should be blocked");
        }
    }

    #[test]
    fn disguised_lookalikes_blocked() {
        // Cyrillic а and о standing in for Latin letters.
        let cyrillic = "f\u{0430}gg\u{043E}t"; // fаggоt
        assert!(!is_name_allowed(cyrillic), "cyrillic look-alikes blocked");
        // Circled letters spelling "faggot": f a g g o t
        let circled = "\u{24D5}\u{24D0}\u{24D2}\u{24D2}\u{24DE}\u{24E3}";
        assert!(!is_name_allowed(circled), "circled letters blocked");
        // Fullwidth.
        assert!(!is_name_allowed("\u{FF4E}\u{FF49}\u{FF47}\u{FF47}\u{FF45}\u{FF52}"));
    }

    #[test]
    fn identity_plus_insult() {
        assert!(!is_name_allowed("Muslimpig"));
        assert!(!is_name_allowed("Jewloser"));
        assert!(is_name_allowed("Muslim")); // identity alone is fine
        assert!(is_name_allowed("Whitman")); // no insult
    }

    #[test]
    fn error_message_is_exact() {
        assert_eq!(check_name("GayFucker"), Err(NAME_ERROR));
        assert_eq!(NAME_ERROR, "That name isn't allowed. Try another one.");
        assert!(check_name("Lopio").is_ok());
    }
}
