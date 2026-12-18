//! What a phone may post: the typed name, the text budget and (with the rate limit) how often.
//!
//! A post goes out as `HubName: TypedName: text` (CF-3, option D1). The companion writes the
//! `HubName: ` part itself and counts it against [`MAX_TEXT_LEN`], and it cuts a text that is too
//! long at a byte index with no error. So the hub checks the length first and refuses.

use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;

use crate::text::{Kind, is_unsafe};

/// The hub's node name on the mesh: the owner's choice.
pub const HUB_NODE_NAME: &str = "Hub";
/// MeshCore's limit for the name and text of a channel message, in bytes.
pub const MAX_TEXT_LEN: usize = crate::heard::MAX_TEXT_BYTES;
/// The longest name a phone may type, in bytes.
pub const MAX_TYPED_NAME_BYTES: usize = 16;

/// The text budget with the longest typed name, so a form that allows this much never sends
/// a text the rules refuse for length.
pub const MIN_TEXT_BUDGET: usize =
    MAX_TEXT_LEN - (HUB_NODE_NAME.len() + 2) - (MAX_TYPED_NAME_BYTES + 2);

/// The room left for the text, in bytes, after `node_name: ` and `typed_name: `.
pub fn text_budget(node_name: &str, typed_name: &str) -> usize {
    MAX_TEXT_LEN
        .saturating_sub(node_name.len() + 2)
        .saturating_sub(typed_name.len() + 2)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Post {
    pub typed_name: String,
    pub text: String,
}

impl Post {
    /// The text the hub hands to the companion, which adds its own node name in front.
    pub fn on_air_text(&self) -> String {
        format!("{}: {}", self.typed_name, self.text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostError {
    NameEmpty,
    NameTooLong,
    /// A character that splits or hides the sender name in clients (meshcore-decoder rejects a
    /// sender with `:`, `[` or `]`).
    NameReserved(char),
    TextEmpty,
    TextTooLong {
        max_bytes: usize,
    },
    /// A control, bidirectional or other character that changes how text displays.
    ControlCharacter,
}

/// A post's text as it goes on air: trimmed, with each line break as one space, because a
/// channel message is one line.
pub fn normalize_text(text: &str) -> String {
    text.trim().replace("\r\n", " ").replace('\n', " ")
}

/// Check and tidy a post: both fields trimmed, line breaks in the text turned into spaces.
pub fn check_post(node_name: &str, typed_name: &str, text: &str) -> Result<Post, PostError> {
    let typed_name = typed_name.trim();
    if typed_name.is_empty() {
        return Err(PostError::NameEmpty);
    }
    if typed_name.len() > MAX_TYPED_NAME_BYTES {
        return Err(PostError::NameTooLong);
    }
    if let Some(c) = typed_name.chars().find(|c| matches!(c, ':' | '[' | ']')) {
        return Err(PostError::NameReserved(c));
    }
    if typed_name.chars().any(|c| is_unsafe(c, Kind::Line)) {
        return Err(PostError::ControlCharacter);
    }

    let text = normalize_text(text);
    if text.is_empty() {
        return Err(PostError::TextEmpty);
    }
    if text.chars().any(|c| is_unsafe(c, Kind::Line)) {
        return Err(PostError::ControlCharacter);
    }
    let max_bytes = text_budget(node_name, typed_name);
    if text.len() > max_bytes {
        return Err(PostError::TextTooLong { max_bytes });
    }
    Ok(Post {
        typed_name: typed_name.into(),
        text,
    })
}

/// Seconds a phone waits between posts (LQ-3).
pub const PER_PHONE_S: u32 = 30;
/// The window of the hub-wide limit (LQ-3).
pub const HUB_WINDOW_S: u32 = 600;
/// Posts the hub sends inside [`HUB_WINDOW_S`].
pub const HUB_MAX_POSTS: usize = 10;

/// Who posted: the phone's Wi-Fi MAC from its DHCP lease, or its address without a lease.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PhoneKey {
    Mac([u8; 6]),
    Ip([u8; 4]),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    PhoneTooSoon { wait_s: u32 },
    HubBusy { wait_s: u32 },
}

/// The LQ-3 rate limit: one post per phone every 30 s, ten posts per hub every 10 minutes.
#[derive(Default)]
pub struct RateLimit {
    /// The posts inside the last [`HUB_WINDOW_S`], oldest first: at most [`HUB_MAX_POSTS`].
    /// The window is longer than [`PER_PHONE_S`], so it also holds each phone's last post.
    posts: VecDeque<(PhoneKey, u32)>,
}

impl RateLimit {
    /// Allow a post at `now_s` (seconds since start) and record it, or say how long to wait.
    /// A refused post is not recorded.
    pub fn check(&mut self, phone: PhoneKey, now_s: u32) -> Result<(), Refusal> {
        while self
            .posts
            .front()
            .is_some_and(|&(_, at)| now_s.saturating_sub(at) >= HUB_WINDOW_S)
        {
            self.posts.pop_front();
        }

        let last = self.posts.iter().rev().find(|(key, _)| *key == phone);
        if let Some(&(_, at)) = last
            && now_s.saturating_sub(at) < PER_PHONE_S
        {
            return Err(Refusal::PhoneTooSoon {
                wait_s: at + PER_PHONE_S - now_s,
            });
        }
        if let Some(&(_, oldest)) = self.posts.front()
            && self.posts.len() >= HUB_MAX_POSTS
        {
            return Err(Refusal::HubBusy {
                wait_s: oldest + HUB_WINDOW_S - now_s,
            });
        }

        self.posts.push_back((phone, now_s));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: PhoneKey = PhoneKey::Mac([2, 0, 0, 0, 0, 1]);
    const B: PhoneKey = PhoneKey::Mac([2, 0, 0, 0, 0, 2]);

    #[test]
    fn one_phone_waits_30_seconds() {
        let mut limit = RateLimit::default();
        assert_eq!(limit.check(A, 100), Ok(()));
        assert_eq!(
            limit.check(A, 129),
            Err(Refusal::PhoneTooSoon { wait_s: 1 })
        );
        assert_eq!(limit.check(A, 130), Ok(()));
    }

    #[test]
    fn a_refused_post_does_not_restart_the_wait() {
        let mut limit = RateLimit::default();
        limit.check(A, 0).unwrap();
        let _ = limit.check(A, 20);
        assert_eq!(limit.check(A, 30), Ok(()));
    }

    #[test]
    fn the_hub_takes_10_posts_in_10_minutes() {
        let mut limit = RateLimit::default();
        for i in 0..10u8 {
            assert_eq!(
                limit.check(PhoneKey::Ip([192, 168, 4, 10 + i]), u32::from(i) * 40),
                Ok(())
            );
        }
        // first post at 0 s: the 11th passes at 600 s
        assert_eq!(limit.check(B, 599), Err(Refusal::HubBusy { wait_s: 1 }));
        assert_eq!(limit.check(B, 600), Ok(()));
    }

    #[test]
    fn a_phone_refused_by_the_hub_limit_is_not_recorded() {
        let mut limit = RateLimit::default();
        for i in 0..10u8 {
            limit.check(PhoneKey::Ip([10, 0, 0, i]), 0).unwrap();
        }
        assert!(matches!(limit.check(A, 0), Err(Refusal::HubBusy { .. })));
        assert_eq!(limit.check(A, 600), Ok(()));
    }

    #[test]
    fn the_budget_counts_both_prefixes() {
        assert_eq!(text_budget("Hub", "Robin"), 160 - 5 - 7);
        assert_eq!(text_budget("Hub", "0123456789abcdef"), 137);
    }

    #[test]
    fn a_post_at_the_budget_passes_and_one_byte_more_is_refused() {
        let max = text_budget(HUB_NODE_NAME, "Robin");
        assert!(check_post(HUB_NODE_NAME, "Robin", &"a".repeat(max)).is_ok());
        assert_eq!(
            check_post(HUB_NODE_NAME, "Robin", &"a".repeat(max + 1)),
            Err(PostError::TextTooLong { max_bytes: max })
        );
    }

    #[test]
    fn multibyte_text_over_the_budget_is_refused() {
        let max = text_budget(HUB_NODE_NAME, "Robin");
        // 4 bytes per character: one more character crosses the budget.
        let text = "🌲".repeat(max / 4 + 1);
        assert_eq!(
            check_post(HUB_NODE_NAME, "Robin", &text),
            Err(PostError::TextTooLong { max_bytes: max })
        );
    }

    #[test]
    fn names_are_checked() {
        assert_eq!(
            check_post(HUB_NODE_NAME, "  ", "hi"),
            Err(PostError::NameEmpty)
        );
        assert_eq!(
            check_post(HUB_NODE_NAME, "Rob:in", "hi"),
            Err(PostError::NameReserved(':'))
        );
        assert_eq!(
            check_post(HUB_NODE_NAME, "[TH]", "hi"),
            Err(PostError::NameReserved('['))
        );
        assert_eq!(
            check_post(HUB_NODE_NAME, &"r".repeat(17), "hi"),
            Err(PostError::NameTooLong)
        );
    }

    #[test]
    fn text_is_trimmed_and_line_breaks_become_spaces() {
        let post = check_post(HUB_NODE_NAME, " Robin ", " water\r\nat the gate ").unwrap();
        assert_eq!(post.on_air_text(), "Robin: water at the gate");
        assert_eq!(
            check_post(HUB_NODE_NAME, "Robin", "   "),
            Err(PostError::TextEmpty)
        );
        assert_eq!(
            check_post(HUB_NODE_NAME, "Robin", "a\u{7}b"),
            Err(PostError::ControlCharacter)
        );
        assert_eq!(
            check_post(HUB_NODE_NAME, "Rob\u{202e}in", "hi"),
            Err(PostError::ControlCharacter)
        );
    }
}
