use super::{AgentSessionRow, agy, normalize_title};
use crate::terminal_provider::is_spinner_frame;
use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug)]
pub struct LiveSession {
    pub id: u64,
    pub provider_id: &'static str,
    pub history_id: Option<i64>,
    pub started_at_ms: i64,
    pub window_title: String,
    pub prompt_title: Option<String>,
}

/// Reconcile a single workspace. Only a unique pairing in both directions
/// may establish a link. Once linked, only the history ID matters.
pub(super) fn match_live_sessions(
    rows: &[AgentSessionRow],
    live: &[LiveSession],
) -> HashMap<u64, AgentSessionRow> {
    let claimed = live
        .iter()
        .filter_map(|s| Some((s.history_id?, s.id)))
        .collect::<HashMap<_, _>>();
    let mut links = HashMap::new();
    let mut proposals = Vec::new();
    let mut counts = HashMap::<u64, usize>::new();
    for row in rows {
        if let Some(&id) = claimed.get(&row.id) {
            links.insert(id, row.clone());
            continue;
        }
        if !matches!(row.provider_id.as_str(), "agy" | "codex")
            || !row.restore_state.is_restorable()
        {
            continue;
        }
        let Some(cli_id) = row.cli_session_id.as_deref().filter(|id| !id.is_empty()) else {
            continue;
        };
        let prompt = std::cell::OnceCell::new();
        let mut candidates = Vec::new();
        for session in live {
            // Codex timestamps have one-second resolution.
            if session.history_id.is_some()
                || session.provider_id != row.provider_id
                || row.created_at_ms / 1000 < session.started_at_ms / 1000
            {
                continue;
            }
            let matches = match session.provider_id {
                "codex" => {
                    codex_title_matches(&session.window_title, &row.title)
                        || session.prompt_title.as_deref() == Some(row.title.as_str())
                }
                "agy" => session.prompt_title.as_deref().is_some_and(|title| {
                    let first = prompt.get_or_init(|| agy::first_prompt(cli_id));
                    first.as_deref().is_some_and(|text| {
                        // The terminal parser sees the first displayed line, which
                        // AGY wraps at word boundaries on narrow terminals.
                        text == title
                            || (title.chars().count() >= 32
                                && text
                                    .strip_prefix(title)
                                    .is_some_and(|rest| rest.starts_with(' ')))
                    })
                }),
                _ => false,
            };
            if matches {
                *counts.entry(session.id).or_default() += 1;
                candidates.push(session.id);
            }
        }
        if let [id] = candidates.as_slice() {
            proposals.push((*id, row));
        }
    }
    for (id, row) in proposals {
        if counts[&id] == 1 {
            links.insert(id, row.clone());
        }
    }
    links
}

fn codex_title_matches(window: &str, name: &str) -> bool {
    // Codex TUI status_surfaces: activity, optional thread-name, project-name.
    // A lone field is the project of an unnamed thread.
    let window = normalize_title(window);
    let window = window.strip_prefix("● ").unwrap_or(&window);
    let window = window
        .strip_prefix(is_spinner_frame)
        .unwrap_or(window)
        .trim_start();
    let window = window
        .strip_prefix("[ ! ] Action Required | ")
        .or_else(|| window.strip_prefix("[ . ] Action Required | "))
        .unwrap_or(window);
    let Some((thread, _project)) = window.rsplit_once(" | ") else {
        return false;
    };
    if thread == name {
        return true;
    }
    // Codex limits thread-name to 48 grapheme clusters, including the dots.
    thread.strip_suffix("...").is_some_and(|prefix| {
        name.graphemes(true).count() > 48
            && name.graphemes(true).take(45).eq(prefix.graphemes(true))
    })
}
