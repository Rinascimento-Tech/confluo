use std::collections::HashSet;

fn is_control_bot_user_id(user_id: &str) -> bool {
    let localpart = user_id
        .trim_start_matches('@')
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    localpart == "confluo_ai"
        || localpart == "confluo-ai"
        || localpart == "heisenbridge"
        || localpart.ends_with("bot")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentionCandidate {
    pub user_id: String,
    pub display_name: String,
}

impl MentionCandidate {
    pub fn handle(&self) -> &str {
        self.user_id
            .trim_start_matches('@')
            .split(':')
            .next()
            .unwrap_or("")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveMentionQuery {
    pub start_byte: usize,
    pub end_byte: usize,
    pub query: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingMentionPayload {
    pub plain_body: String,
    pub formatted_html: Option<String>,
    pub mentioned_user_ids: Vec<String>,
}

const MAX_QUERY_LEN: usize = 40;

pub fn extract_active_query(text: &str, cursor_byte: usize) -> Option<ActiveMentionQuery> {
    let safe_cursor = cursor_byte.min(text.len());
    if !text.is_char_boundary(safe_cursor) {
        return None;
    }
    let prefix = &text[..safe_cursor];
    for (idx, ch) in prefix.char_indices().rev() {
        if ch == '@' {
            let preceded_by_boundary = idx == 0
                || prefix[..idx]
                    .chars()
                    .next_back()
                    .is_some_and(|prev| prev.is_whitespace() || "([,;:{".contains(prev));
            if !preceded_by_boundary {
                return None;
            }
            let query = &prefix[idx + 1..];
            if query.chars().count() > MAX_QUERY_LEN || query.contains('\n') {
                return None;
            }
            return Some(ActiveMentionQuery {
                start_byte: idx,
                end_byte: safe_cursor,
                query: query.to_string(),
            });
        }
        if ch.is_whitespace() {
            return None;
        }
    }
    None
}

pub fn filter_candidates(
    candidates: &[MentionCandidate],
    query: &str,
    self_user_id: Option<&str>,
    max_results: usize,
) -> Vec<MentionCandidate> {
    let q = query.trim().to_lowercase();
    let mut seen = HashSet::new();
    let mut filtered: Vec<MentionCandidate> = candidates
        .iter()
        .filter(|c| {
            !c.user_id.is_empty()
                && self_user_id != Some(c.user_id.as_str())
                && !is_control_bot_user_id(&c.user_id)
                && seen.insert(c.user_id.clone())
        })
        .filter(|c| {
            q.is_empty()
                || c.display_name.to_lowercase().contains(&q)
                || c.handle().to_lowercase().contains(&q)
                || c.user_id.to_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    filtered.sort_by(|a, b| {
        let a_prefix = !q.is_empty() && a.display_name.to_lowercase().starts_with(&q);
        let b_prefix = !q.is_empty() && b.display_name.to_lowercase().starts_with(&q);
        b_prefix
            .cmp(&a_prefix)
            .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
    });
    filtered.truncate(max_results);
    filtered
}

pub fn apply_selection(
    text: &str,
    active: &ActiveMentionQuery,
    candidate: &MentionCandidate,
) -> (String, usize) {
    let insertion = format!("@{} ", candidate.display_name);
    let mut out = String::with_capacity(text.len() + insertion.len());
    out.push_str(&text[..active.start_byte]);
    out.push_str(&insertion);
    let new_cursor = out.len();
    out.push_str(&text[active.end_byte..]);
    (out, new_cursor)
}

pub fn build_outgoing_payload(
    body: &str,
    selected_mentions: &[MentionCandidate],
) -> OutgoingMentionPayload {
    if selected_mentions.is_empty() || body.trim().is_empty() {
        return OutgoingMentionPayload {
            plain_body: body.to_string(),
            formatted_html: None,
            mentioned_user_ids: Vec::new(),
        };
    }

    let mut seen = HashSet::new();
    let mut active: Vec<(&MentionCandidate, String)> = selected_mentions
        .iter()
        .filter(|c| {
            !c.user_id.trim().is_empty()
                && !is_control_bot_user_id(&c.user_id)
                && !c.display_name.is_empty()
                && seen.insert(c.user_id.as_str())
        })
        .map(|c| (c, format!("@{}", c.display_name)))
        .filter(|(_, token)| body.contains(token.as_str()))
        .collect();

    if active.is_empty() {
        return OutgoingMentionPayload {
            plain_body: body.to_string(),
            formatted_html: None,
            mentioned_user_ids: Vec::new(),
        };
    }

    active.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

    let mut html = String::with_capacity(body.len() + 64);
    let mut matched_ids = Vec::new();
    let mut matched_set = HashSet::new();
    let mut idx = 0usize;
    while idx < body.len() {
        let rest = &body[idx..];
        let matched = active.iter().find(|(_, token)| {
            if !rest.starts_with(token.as_str()) {
                return false;
            }
            let prev_ok = idx == 0
                || body[..idx]
                    .chars()
                    .next_back()
                    .is_some_and(|prev| prev.is_whitespace() || "([,;:{".contains(prev));
            let after_idx = idx + token.len();
            let next_ok = after_idx == body.len()
                || body[after_idx..]
                    .chars()
                    .next()
                    .is_some_and(|next| !next.is_alphanumeric());
            prev_ok && next_ok
        });

        if let Some((candidate, token)) = matched {
            if matched_set.insert(candidate.user_id.clone()) {
                matched_ids.push(candidate.user_id.clone());
            }
            html.push_str("<a href=\"https://matrix.to/#/");
            html.push_str(&percent_encode_matrix_id(&candidate.user_id));
            html.push_str("\">");
            push_escaped_html(&mut html, &candidate.display_name);
            html.push_str("</a>");
            idx += token.len();
        } else {
            let ch = rest.chars().next().unwrap();
            push_escaped_char(&mut html, ch);
            idx += ch.len_utf8();
        }
    }

    if matched_ids.is_empty() {
        return OutgoingMentionPayload {
            plain_body: body.to_string(),
            formatted_html: None,
            mentioned_user_ids: Vec::new(),
        };
    }

    OutgoingMentionPayload {
        plain_body: body.to_string(),
        formatted_html: Some(html),
        mentioned_user_ids: matched_ids,
    }
}

fn percent_encode_matrix_id(user_id: &str) -> String {
    let mut out = String::with_capacity(user_id.len() + 8);
    for b in user_id.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn push_escaped_html(out: &mut String, text: &str) {
    for ch in text.chars() {
        push_escaped_char(out, ch);
    }
}

fn push_escaped_char(out: &mut String, ch: char) {
    match ch {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        '\'' => out.push_str("&#39;"),
        '\n' => out.push_str("<br/>"),
        _ => out.push(ch),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_active_mention_query_and_ignores_emails() {
        let q = extract_active_query("Ciao @ali", 9).unwrap();
        assert_eq!(q.start_byte, 5);
        assert_eq!(q.query, "ali");
        assert!(extract_active_query("mail@example.com", 16).is_none());
        assert!(extract_active_query("ciao @alice oggi", 16).is_none());
    }

    #[test]
    fn filters_self_and_control_bots() {
        let candidates = vec![
            MentionCandidate { user_id: "@alice:ex".into(), display_name: "Alice".into() },
            MentionCandidate { user_id: "@whatsappbot:ex".into(), display_name: "WhatsApp Bot".into() },
            MentionCandidate { user_id: "@me:ex".into(), display_name: "Me".into() },
        ];
        let res = filter_candidates(&candidates, "a", Some("@me:ex"), 5);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].user_id, "@alice:ex");
    }

    #[test]
    fn builds_html_and_m_mentions_payload() {
        let alice = MentionCandidate { user_id: "@alice:ex".into(), display_name: "Alice Rossi".into() };
        let payload = build_outgoing_payload("Ciao @Alice Rossi <ok>!", &[alice]);
        assert_eq!(payload.mentioned_user_ids, vec!["@alice:ex".to_string()]);
        let html = payload.formatted_html.unwrap();
        assert!(html.contains("https://matrix.to/#/%40alice%3Aex"));
        assert!(html.contains(">Alice Rossi</a>"));
        assert!(html.contains("&lt;ok&gt;"));
    }
}
