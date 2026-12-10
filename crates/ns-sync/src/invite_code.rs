//! Short, dictatable invite codes: `4821-tiger-lamp` (4-digit nameplate plus two BIP-0039 words).

use std::fmt;
use std::str::FromStr;
use std::sync::OnceLock;

use crate::error::{Result, SyncError};
use crate::state::random_bytes;
use crate::ticket::Ticket;

/// The 2048 BIP-0039 English words, one per line.
const WORDLIST: &str = include_str!("../assets/bip39-english.txt");

/// Domain separator of the rendezvous key; the key depends on the nameplate only.
const RENDEZVOUS_CONTEXT: &str = "ns-invite-rendezvous-v1";

fn wordlist() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| WORDLIST.lines().collect())
}

/// A word may be typed in full or as its first four letters (the list is unique by them).
fn word_index(typed: &str) -> Option<u16> {
    let at = wordlist()
        .iter()
        .position(|w| *w == typed || (typed.len() == 4 && w.starts_with(typed)))?;
    u16::try_from(at).ok()
}

/// A short invite code. The nameplate finds the inviter; the two words are the shared password.
#[derive(Clone, PartialEq, Eq)]
pub struct InviteCode {
    nameplate: String,
    words: [u16; 2],
}

impl InviteCode {
    /// Draws a fresh random code from the operating-system generator.
    ///
    /// Fails, instead of ever returning a guessable code, when the system has no randomness.
    pub fn generate() -> Result<InviteCode> {
        let bytes = random_bytes::<8>()?;
        let pick = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]) & 0x07FF;
        // Bias accepted: 2^32 mod 10 000 is tiny and the nameplate is public, not secret.
        let plate = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 10_000;
        Ok(InviteCode {
            nameplate: format!("{plate:04}"),
            words: [pick(4), pick(6)],
        })
    }

    /// The four-digit public part, such as `"0042"`.
    pub fn nameplate(&self) -> &str {
        &self.nameplate
    }

    /// The secret part: both words, lowercase and in full, such as `"tiger-lamp"`.
    pub fn password(&self) -> String {
        let [first, second] = self.words.map(|i| wordlist()[usize::from(i)]);
        format!("{first}-{second}")
    }

    /// Seed of the temporary endpoint key both sides derive from the nameplate alone.
    pub fn rendezvous_key(&self) -> [u8; 32] {
        blake3::derive_key(RENDEZVOUS_CONTEXT, self.nameplate.as_bytes())
    }
}

impl fmt::Debug for InviteCode {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("InviteCode")
            .field("nameplate", &self.nameplate)
            .field("password", &"<redacted>")
            .finish()
    }
}

impl fmt::Display for InviteCode {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}-{}", self.nameplate, self.password())
    }
}

impl FromStr for InviteCode {
    type Err = SyncError;

    fn from_str(text: &str) -> Result<Self> {
        let bad = |why: &str| SyncError::InvalidCode(why.to_string());
        let lowered = text.to_ascii_lowercase();
        let parts: Vec<&str> = lowered
            .split(|c: char| c.is_whitespace() || c == '-' || c == '.')
            .filter(|part| !part.is_empty())
            .collect();
        let [plate, first, second] = parts.as_slice() else {
            return Err(bad("expected four digits and two words"));
        };
        if plate.len() != 4 || !plate.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad("the number must be four digits"));
        }
        let word = |typed: &str| word_index(typed).ok_or_else(|| bad("a word is not recognised"));
        Ok(InviteCode {
            nameplate: (*plate).to_string(),
            words: [word(first)?, word(second)?],
        })
    }
}

/// What a user may paste to join: a short code or a full ticket.
#[derive(Debug)]
pub enum InviteInput {
    /// A short invite code.
    Code(InviteCode),
    /// A full pairing ticket.
    Ticket(Ticket),
}

/// Reads pasted text: anything starting with `ns1/` is a ticket, anything else a code.
pub fn parse_invite_input(text: &str) -> Result<InviteInput> {
    let text = text.trim();
    if text.starts_with("ns1/") {
        text.parse().map(InviteInput::Ticket)
    } else {
        text.parse().map(InviteInput::Code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::SyncError;
    use std::collections::HashSet;

    fn code(text: &str) -> InviteCode {
        text.parse().unwrap()
    }

    #[test]
    fn should_print_and_parse_round_trip() {
        for _ in 0..50 {
            let made = InviteCode::generate().unwrap();
            let text = made.to_string();
            let bytes = text.as_bytes();
            let shape_ok = text.len() >= 11
                && bytes[..4].iter().all(u8::is_ascii_digit)
                && bytes[4] == b'-'
                && text[5..].split('-').count() == 2
                && text[5..]
                    .split('-')
                    .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase()));
            assert!(shape_ok, "{text}");
            assert_eq!(text.parse::<InviteCode>().unwrap(), made);
        }
    }

    #[test]
    fn should_normalise_case_separators_and_prefixes() {
        let want = code("4821-tiger-lamp");
        for text in [
            "4821 Tiger  LAMP",
            "4821.tige.lamp",
            "4821--TIGER-lamp ",
            "4821\ttiger\nlamp",
        ] {
            assert_eq!(code(text), want, "{text:?}");
        }
        assert_eq!(want.nameplate(), "4821");
        assert_eq!(want.password(), "tiger-lamp");
    }

    #[test]
    fn should_reject_bad_codes() {
        let bad = [
            "",
            "482-tiger-lamp",
            "48210-tiger-lamp",
            "abcd-tiger-lamp",
            "4821-tiger",
            "4821-tiger-lamp-extra",
            "4821-zzzz-lamp",
        ];
        for text in bad {
            let err = text.parse::<InviteCode>().unwrap_err();
            assert!(matches!(err, SyncError::InvalidCode(_)), "{text:?}");
            let shown = err.to_string();
            assert!(
                !shown.contains("tiger") && !shown.contains("lamp"),
                "{shown}"
            );
            assert!(!shown.contains("zzzz"), "{shown}");
        }
    }

    #[test]
    fn should_derive_rendezvous_from_nameplate_only() {
        let a = code("4821-tiger-lamp");
        let b = code("4821-zoo-abandon");
        let c = code("4822-tiger-lamp");
        assert_eq!(a.rendezvous_key(), b.rendezvous_key());
        assert_ne!(a.rendezvous_key(), c.rendezvous_key());
        let want = blake3::derive_key("ns-invite-rendezvous-v1", b"4821");
        assert_eq!(a.rendezvous_key(), want);
    }

    #[test]
    fn should_load_the_full_wordlist() {
        let words = wordlist();
        assert_eq!(words.len(), 2048);
        assert_eq!(words[0], "abandon");
        assert_eq!(words[2047], "zoo");
        assert_eq!(words.iter().collect::<HashSet<_>>().len(), 2048);
        let prefixes: HashSet<&str> = words.iter().map(|w| &w[..w.len().min(4)]).collect();
        assert_eq!(prefixes.len(), 2048);
    }

    #[test]
    fn should_tell_codes_from_tickets() {
        let issued = Ticket {
            device_id: [0x11; 32],
            secret: [0x22; 32],
            addrs: vec![],
        };
        let text = format!("  {issued}\n");
        assert!(matches!(
            parse_invite_input(&text),
            Ok(InviteInput::Ticket(t)) if t == issued
        ));
        assert!(matches!(
            parse_invite_input("4821-tiger-lamp"),
            Ok(InviteInput::Code(_))
        ));
        assert!(matches!(
            parse_invite_input("ns1/garbage"),
            Err(SyncError::InvalidTicket(_))
        ));
    }

    #[test]
    fn should_redact_words_in_debug() {
        let shown = format!("{:?}", code("4821-tiger-lamp"));
        assert!(
            shown.contains("4821") && shown.contains("<redacted>"),
            "{shown}"
        );
        assert!(
            !shown.contains("tiger") && !shown.contains("lamp"),
            "{shown}"
        );
    }
}
