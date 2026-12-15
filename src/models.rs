use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

pub const RESERVED_HANDLES: &[&str] = &[
    "admin",
    "api",
    "login",
    "join",
    "inbox",
    "settings",
    "wall",
    "u",
    "demo",
    "privacy",
    "about",
    "help",
    "support",
    "talktalk",
    "root",
    "null",
    "undefined",
];

pub const AVATARS: &[&str] = &[
    "🔥", "👀", "🦋", "🍒", "🌙", "⚡", "🫧", "🐈", "🍋", "💌", "🌻", "🎧",
];

pub const ACCENTS: &[&str] = &["ember", "butter", "moss", "sky", "lilac", "rose"];

pub const DEFAULT_PROMPT: &str = "Ask me anything. I can take it.";

/// Normalizes and validates a handle. Handles are stored lowercase.
pub fn validate_handle(raw: &str) -> Result<String, String> {
    let handle = raw.trim().to_ascii_lowercase();
    let count = handle.chars().count();
    if !(3..=20).contains(&count) {
        return Err("Handle must be 3–20 characters.".into());
    }
    let mut chars = handle.chars();
    let first = chars.next().unwrap_or_default();
    if !first.is_ascii_lowercase() {
        return Err("Handle must start with a letter.".into());
    }
    if !handle
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err("Use only a–z, 0–9, and underscores in your handle.".into());
    }
    if RESERVED_HANDLES.contains(&handle.as_str()) {
        return Err("That handle is reserved. Try another one.".into());
    }
    Ok(handle)
}

pub fn validate_password(password: &str) -> Result<(), String> {
    let count = password.chars().count();
    if count < 8 {
        return Err("Use at least 8 characters for your password.".into());
    }
    if count > 128 {
        return Err("Keep your password under 128 characters.".into());
    }
    Ok(())
}

/// Cleans user-supplied plain text: NFC, no control/zero-width characters,
/// collapsed whitespace, bounded line count and character count.
/// Allows an empty result; callers decide whether a field is required.
pub fn clean_text(
    raw: &str,
    max_chars: usize,
    max_lines: usize,
    allow_newlines: bool,
) -> Result<String, String> {
    let normalized: String = raw.nfc().collect();
    let unified = normalized.replace("\r\n", "\n").replace('\r', "\n");

    let mut lines: Vec<String> = Vec::new();
    for raw_line in unified.split('\n') {
        let mut line = String::new();
        let mut pending_space = false;
        for ch in raw_line.chars() {
            if ch == '\t' || ch == ' ' {
                pending_space = true;
                continue;
            }
            if ch.is_control() {
                continue;
            }
            if matches!(
                ch,
                '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' | '\u{2060}' | '\u{00AD}'
            ) {
                continue;
            }
            if pending_space && !line.is_empty() {
                line.push(' ');
            }
            pending_space = false;
            line.push(ch);
        }
        lines.push(line);
    }

    if allow_newlines {
        while lines.first().is_some_and(|line| line.is_empty()) {
            lines.remove(0);
        }
        while lines.last().is_some_and(|line| line.is_empty()) {
            lines.pop();
        }
        let mut collapsed: Vec<String> = Vec::new();
        for line in lines {
            if line.is_empty() && collapsed.last().is_some_and(|last| last.is_empty()) {
                continue;
            }
            collapsed.push(line);
        }
        if collapsed.len() > max_lines {
            return Err(format!("Keep it to {max_lines} lines or fewer."));
        }
        let result = collapsed.join("\n");
        if result.chars().count() > max_chars {
            return Err(format!("Keep it under {max_chars} characters."));
        }
        Ok(result)
    } else {
        let result = lines
            .into_iter()
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if result.chars().count() > max_chars {
            return Err(format!("Keep it under {max_chars} characters."));
        }
        Ok(result)
    }
}

pub fn count_links(text: &str) -> usize {
    let lower = text.to_ascii_lowercase();
    lower.matches("http://").count()
        + lower.matches("https://").count()
        + lower.matches("www.").count()
}

pub fn validate_question(raw: &str) -> Result<String, String> {
    let cleaned = clean_text(raw, 280, 6, true)?;
    if cleaned.chars().count() < 2 {
        return Err("Give me a little more than that.".into());
    }
    if count_links(&cleaned) > 2 {
        return Err("Too many links — keep it to two or fewer.".into());
    }
    Ok(cleaned)
}

pub fn validate_answer(raw: &str) -> Result<String, String> {
    let cleaned = clean_text(raw, 600, 12, true)?;
    if cleaned.is_empty() {
        return Err("Write an answer first.".into());
    }
    if count_links(&cleaned) > 4 {
        return Err("Too many links — keep it to four or fewer.".into());
    }
    Ok(cleaned)
}

pub fn validate_display_name(raw: &str) -> Result<String, String> {
    let cleaned = clean_text(raw, 40, 1, false)?;
    if cleaned.is_empty() {
        return Err("Add a display name.".into());
    }
    Ok(cleaned)
}

pub fn validate_bio(raw: &str) -> Result<String, String> {
    clean_text(raw, 160, 1, false)
}

pub fn validate_prompt(raw: &str) -> Result<String, String> {
    let cleaned = clean_text(raw, 120, 1, false)?;
    if cleaned.is_empty() {
        return Err("Give people a prompt to answer.".into());
    }
    Ok(cleaned)
}

pub fn validate_avatar(raw: &str) -> Result<String, String> {
    if AVATARS.contains(&raw) {
        Ok(raw.to_string())
    } else {
        Err("Pick one of the available avatars.".into())
    }
}

pub fn validate_accent(raw: &str) -> Result<String, String> {
    if ACCENTS.contains(&raw) {
        Ok(raw.to_string())
    } else {
        Err("Pick one of the available accent colors.".into())
    }
}

// ---------------------------------------------------------------------------
// Wire types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrivateUser {
    pub id: String,
    pub handle: String,
    pub display_name: String,
    pub bio: String,
    pub prompt: String,
    pub avatar: String,
    pub accent: String,
    pub accepting: bool,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicProfile {
    pub handle: String,
    pub display_name: String,
    pub bio: String,
    pub prompt: String,
    pub avatar: String,
    pub accent: String,
    pub accepting: bool,
    pub published: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProfileSummary {
    pub handle: String,
    pub display_name: String,
    pub avatar: String,
    pub accent: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnswerItem {
    pub id: String,
    pub body: String,
    pub answer: String,
    pub answered_at: i64,
    pub profile: ProfileSummary,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InboxItem {
    pub id: String,
    pub body: String,
    pub answer: Option<String>,
    pub status: String,
    pub created_at: i64,
    pub answered_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MeResponse {
    pub user: PrivateUser,
    pub pending: i64,
    pub published: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProfileResponse {
    pub profile: PublicProfile,
    pub answers: Vec<AnswerItem>,
    pub next_cursor: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WallResponse {
    pub items: Vec<AnswerItem>,
    pub next_cursor: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InboxResponse {
    pub items: Vec<InboxItem>,
    pub pending: i64,
    pub published: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_rules() {
        assert_eq!(validate_handle("  Mira_01 ").unwrap(), "mira_01");
        assert!(validate_handle("ab").is_err());
        assert!(validate_handle("1mira").is_err());
        assert!(validate_handle("mira-chen").is_err());
        assert!(validate_handle("admin").is_err());
        assert!(validate_handle("DEMO").is_err());
        assert!(validate_handle("a".repeat(21).as_str()).is_err());
        assert!(validate_handle("a".repeat(20).as_str()).is_ok());
    }

    #[test]
    fn text_cleaning() {
        assert_eq!(
            clean_text("  hello \t  world  ", 50, 1, false).unwrap(),
            "hello world"
        );
        assert_eq!(
            clean_text("line one\r\n\r\n\r\n\r\nline two", 100, 6, true).unwrap(),
            "line one\n\nline two"
        );
        assert_eq!(
            clean_text("a\nb\nc", 100, 2, true).unwrap_err(),
            "Keep it to 2 lines or fewer."
        );
        assert_eq!(
            clean_text("abc", 2, 1, false).unwrap_err(),
            "Keep it under 2 characters."
        );
        assert_eq!(
            clean_text("zero\u{200B}width\u{FEFF}", 50, 1, false).unwrap(),
            "zerowidth"
        );
        assert_eq!(clean_text("a\u{0007}b", 50, 1, false).unwrap(), "ab");
        assert_eq!(clean_text("one\ntwo", 50, 1, false).unwrap(), "one two");
    }

    #[test]
    fn question_and_answer_rules() {
        assert!(validate_question("x").is_err());
        assert!(validate_question("  hi  ").unwrap() == "hi");
        assert!(validate_question(&"a".repeat(281)).is_err());
        assert!(validate_question("http://a.com https://b.com www.c.com").is_err());
        assert!(validate_question("https://a.com and https://b.com").is_ok());
        assert!(validate_answer("   ").is_err());
        assert!(validate_answer(&"a".repeat(601)).is_err());
        assert!(validate_display_name("   ").is_err());
        assert_eq!(validate_bio("  ").unwrap(), "");
    }

    #[test]
    fn presets() {
        assert!(validate_avatar("🔥").is_ok());
        assert!(validate_avatar("not-an-emoji").is_err());
        assert!(validate_accent("ember").is_ok());
        assert!(validate_accent("neon").is_err());
    }
}
