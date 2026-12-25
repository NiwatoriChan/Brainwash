//! Quick notes: capture a thought in one keystroke, file it later.
//!
//! Each capture becomes its own note in the quick-notes folder (so it can be
//! linked, moved or renamed like any other note) and is optionally logged as
//! a link in today's daily note.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use crate::daily::DailyNotes;
use crate::error::{Error, Result};
use crate::frontmatter::Frontmatter;
use crate::note::{Note, NoteId};
use crate::vault::Vault;

const KIND: &str = "quick";
const MAX_TITLE_CHARS: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickNotes {
    /// Folder where quick notes are stored.
    pub folder: String,
    /// Also add a `- HH:MM [[link]]` line to today's daily note.
    pub log_to_daily: bool,
}

impl Default for QuickNotes {
    fn default() -> Self {
        Self {
            folder: "Quick Notes".into(),
            log_to_daily: true,
        }
    }
}

impl QuickNotes {
    /// Stores `text` as a new quick note and returns its id.
    pub fn capture(
        &self,
        vault: &mut Vault,
        daily: &DailyNotes,
        text: &str,
        now: NaiveDateTime,
    ) -> Result<NoteId> {
        self.capture_full(vault, daily, None, text, false, None, now)
    }

    /// Stores a quick note with optional title, pinned flag, and Google Keep color.
    #[allow(clippy::too_many_arguments)]
    pub fn capture_full(
        &self,
        vault: &mut Vault,
        daily: &DailyNotes,
        title: Option<&str>,
        text: &str,
        pinned: bool,
        color: Option<&str>,
        now: NaiveDateTime,
    ) -> Result<NoteId> {
        self.capture_keep(
            vault,
            daily,
            QuickNoteDraft {
                title: title.map(str::to_owned),
                body: text.to_owned(),
                pinned,
                archived: false,
                color: color.map(str::to_owned),
                labels: Vec::new(),
                google_keep_id: None,
                updated: None,
                log_to_daily: self.log_to_daily,
            },
            now,
        )
    }

    /// Stores a quick note with full Google Keep metadata (labels, archive, sync ID).
    pub fn capture_keep(
        &self,
        vault: &mut Vault,
        daily: &DailyNotes,
        draft: QuickNoteDraft,
        now: NaiveDateTime,
    ) -> Result<NoteId> {
        let text = draft.body.trim();
        let clean_title = draft
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty());
        if text.is_empty() && clean_title.is_none() {
            return Err(Error::InvalidName("empty quick note".into()));
        }

        let effective_title = match clean_title {
            Some(t) => t.to_string(),
            None => title_from(text),
        };

        let base = format!(
            "{}/{} {}",
            self.folder,
            now.format("%Y-%m-%d %H%M"),
            title_from(&effective_title)
        );
        let id = vault.unique_id(&NoteId::new(&base)?);

        let mut fm = Frontmatter::new();
        fm.set("type", KIND)
            .set("created", now.format("%Y-%m-%dT%H:%M").to_string());
        if let Some(t) = clean_title {
            fm.set("title", t);
        }
        if draft.pinned {
            fm.set("pinned", "true");
        }
        if draft.archived {
            fm.set("archived", "true");
        }
        if let Some(ref c) = draft.color {
            if !c.is_empty() {
                fm.set("color", c);
            }
        }
        let clean_labels: Vec<String> = draft
            .labels
            .iter()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        if !clean_labels.is_empty() {
            fm.set("labels", clean_labels.join(", "));
        }
        if let Some(ref kid) = draft.google_keep_id {
            if !kid.trim().is_empty() {
                fm.set("google_keep_id", kid.trim());
            }
        }
        if let Some(ref upd) = draft.updated {
            if !upd.trim().is_empty() {
                fm.set("updated", upd.trim());
            }
        }

        let content = if clean_title.is_some() {
            format!("{}# {}\n\n{text}\n", fm.render(), effective_title)
        } else {
            format!("{}{text}\n", fm.render())
        };

        vault.create(id.clone(), &content)?;

        if draft.log_to_daily {
            let daily_id = daily.open_or_create(vault, now.date())?;
            let line = format!("- {} [[{}|{}]]", now.format("%H:%M"), id, effective_title);
            vault.append(&daily_id, &line)?;
        }
        Ok(id)
    }

    /// Toggles the `pinned` flag on a quick note and returns the new state.
    pub fn toggle_pin(&self, vault: &mut Vault, id: &NoteId) -> Result<bool> {
        let note = vault
            .get(id)
            .ok_or_else(|| Error::NotFound(id.as_str().to_string()))?;
        let (mut fm, body) = Frontmatter::parse(&note.content);
        let body = body.to_owned();
        let next = fm.get("pinned") != Some("true");
        fm.set("pinned", if next { "true" } else { "false" });
        fm.set("updated", chrono::Utc::now().to_rfc3339());
        vault.save(id, &format!("{}{body}", fm.render()))?;
        Ok(next)
    }

    /// Toggles the `archived` flag on a quick note and returns the new state.
    pub fn toggle_archive(&self, vault: &mut Vault, id: &NoteId) -> Result<bool> {
        let note = vault
            .get(id)
            .ok_or_else(|| Error::NotFound(id.as_str().to_string()))?;
        let (mut fm, body) = Frontmatter::parse(&note.content);
        let body = body.to_owned();
        let next = fm.get("archived") != Some("true");
        fm.set("archived", if next { "true" } else { "false" });
        if next {
            fm.set("pinned", "false");
        }
        fm.set("updated", chrono::Utc::now().to_rfc3339());
        vault.save(id, &format!("{}{body}", fm.render()))?;
        Ok(next)
    }

    /// Updates a quick note's color in frontmatter.
    pub fn set_color(&self, vault: &mut Vault, id: &NoteId, color: &str) -> Result<()> {
        let note = vault
            .get(id)
            .ok_or_else(|| Error::NotFound(id.as_str().to_string()))?;
        let (mut fm, body) = Frontmatter::parse(&note.content);
        let body = body.to_owned();
        fm.set("color", color);
        fm.set("updated", chrono::Utc::now().to_rfc3339());
        vault.save(id, &format!("{}{body}", fm.render()))?;
        Ok(())
    }

    /// Updates a quick note's labels in frontmatter.
    pub fn set_labels(&self, vault: &mut Vault, id: &NoteId, labels: &[String]) -> Result<()> {
        let note = vault
            .get(id)
            .ok_or_else(|| Error::NotFound(id.as_str().to_string()))?;
        let (mut fm, body) = Frontmatter::parse(&note.content);
        let body = body.to_owned();
        let clean: Vec<String> = labels
            .iter()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        if clean.is_empty() {
            fm.remove("labels");
        } else {
            fm.set("labels", clean.join(", "));
        }
        fm.set("updated", chrono::Utc::now().to_rfc3339());
        vault.save(id, &format!("{}{body}", fm.render()))?;
        Ok(())
    }

    /// Updates all editable fields of a quick note while preserving sync metadata.
    #[allow(clippy::too_many_arguments)]
    pub fn update_note(
        &self,
        vault: &mut Vault,
        id: &NoteId,
        title: &str,
        body: &str,
        pinned: bool,
        archived: bool,
        color: &str,
        labels: &[String],
    ) -> Result<()> {
        let note = vault
            .get(id)
            .ok_or_else(|| Error::NotFound(id.as_str().to_string()))?;
        let (mut fm, _) = Frontmatter::parse(&note.content);
        fm.set("type", KIND);
        let title = title.trim();
        if !title.is_empty() {
            fm.set("title", title);
        } else {
            fm.remove("title");
        }
        fm.set("pinned", if pinned && !archived { "true" } else { "false" });
        if archived {
            fm.set("archived", "true");
        } else {
            fm.remove("archived");
        }
        fm.set("color", color);
        let clean: Vec<String> = labels
            .iter()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        if clean.is_empty() {
            fm.remove("labels");
        } else {
            fm.set("labels", clean.join(", "));
        }
        fm.set("updated", chrono::Utc::now().to_rfc3339());
        let out = format!("{}{body}", fm.render());
        vault.save(id, &out)?;
        Ok(())
    }

    /// Toggles a Markdown checkbox (`- [ ]` ↔ `- [x]`) at `body_line_idx` inside a quick note.
    pub fn toggle_checklist_item(
        &self,
        vault: &mut Vault,
        id: &NoteId,
        body_line_idx: usize,
    ) -> Result<bool> {
        let note = vault
            .get(id)
            .ok_or_else(|| Error::NotFound(id.as_str().to_string()))?;
        let (mut fm, body) = Frontmatter::parse(&note.content);
        let mut lines: Vec<String> = body.lines().map(str::to_owned).collect();
        let Some(line) = lines.get_mut(body_line_idx) else {
            return Ok(false);
        };
        let toggled = if let Some(rest) = line.strip_prefix("- [ ] ") {
            *line = format!("- [x] {rest}");
            true
        } else if let Some(rest) = line
            .strip_prefix("- [x] ")
            .or_else(|| line.strip_prefix("- [X] "))
        {
            *line = format!("- [ ] {rest}");
            true
        } else {
            false
        };
        if toggled {
            fm.set("updated", chrono::Utc::now().to_rfc3339());
            let mut new_body = lines.join("\n");
            if body.ends_with('\n') {
                new_body.push('\n');
            }
            vault.save(id, &format!("{}{new_body}", fm.render()))?;
        }
        Ok(toggled)
    }

    /// All quick notes from the vault, with pinned notes first, then chronological.
    pub fn all<'a>(&self, vault: &'a Vault) -> Vec<&'a Note> {
        let folder = self.folder.trim().trim_matches('/');
        let mut notes: Vec<&Note> = vault
            .notes()
            .filter(|n| {
                is_quick_note(n)
                    || n.id.folder() == Some(folder)
                    || n.id.as_str().starts_with(&format!("{folder}/"))
            })
            .collect();
        notes.sort_by(|a, b| {
            let pinned_a = is_pinned(a);
            let pinned_b = is_pinned(b);
            if pinned_a != pinned_b {
                return pinned_b.cmp(&pinned_a);
            }
            let created = |n: &Note| n.frontmatter().get("created").map(str::to_owned);
            created(b).cmp(&created(a))
        });
        notes
    }

    /// All unique labels across all quick notes, sorted alphabetically.
    pub fn all_labels(&self, vault: &Vault) -> Vec<String> {
        let mut set = std::collections::BTreeSet::new();
        for note in self.all(vault) {
            for label in note_labels(note) {
                set.insert(label);
            }
        }
        set.into_iter().collect()
    }

    /// Finds a quick note by its Google Keep ID.
    pub fn find_by_keep_id<'a>(&self, vault: &'a Vault, keep_id: &str) -> Option<&'a Note> {
        self.all(vault)
            .into_iter()
            .find(|n| google_keep_id(n) == Some(keep_id))
    }

    /// Most recent quick notes first.
    pub fn recent<'a>(&self, vault: &'a Vault, limit: usize) -> Vec<&'a Note> {
        let mut notes = self.all(vault);
        notes.truncate(limit);
        notes
    }
}

/// Full creation payload for a Google Keep-compatible quick note.
#[derive(Debug, Clone, Default)]
pub struct QuickNoteDraft {
    pub title: Option<String>,
    pub body: String,
    pub pinned: bool,
    pub archived: bool,
    pub color: Option<String>,
    pub labels: Vec<String>,
    pub google_keep_id: Option<String>,
    pub updated: Option<String>,
    pub log_to_daily: bool,
}

/// `true` if the note was created via quick capture.
pub fn is_quick_note(note: &Note) -> bool {
    note.frontmatter().get("type") == Some(KIND)
}

/// `true` if the quick note is pinned.
pub fn is_pinned(note: &Note) -> bool {
    note.frontmatter().get("pinned") == Some("true")
}

/// `true` if the quick note is archived.
pub fn is_archived(note: &Note) -> bool {
    note.frontmatter().get("archived") == Some("true")
}

/// Returns the parsed comma-separated labels on a quick note.
pub fn note_labels(note: &Note) -> Vec<String> {
    note.frontmatter()
        .get("labels")
        .map(parse_labels)
        .unwrap_or_default()
}

/// Parses comma-separated labels into a cleaned list.
pub fn parse_labels(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Returns the remote Google Keep ID associated with this quick note, if synced.
pub fn google_keep_id(note: &Note) -> Option<&str> {
    let fm = note.frontmatter();
    match fm.get("google_keep_id") {
        Some(v) if !v.trim().is_empty() => {
            // Re-borrow directly from content isn't possible because `Frontmatter` owns strings;
            // use a small scan on note.content header instead.
            let _ = v;
            note.content
                .lines()
                .skip(1)
                .take_while(|l| l.trim() != "---")
                .find_map(|l| l.trim().strip_prefix("google_keep_id:"))
                .map(str::trim)
                .filter(|s| !s.is_empty())
        }
        _ => None,
    }
}

/// Builds a file-name-safe title from the first line of `text`.
fn title_from(text: &str) -> String {
    let first_line = text.lines().next().unwrap_or_default();
    let cleaned: String = first_line
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_.,'!()".contains(c) { c } else { ' ' })
        .collect();
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let mut title = String::new();
    for word in words {
        if title.chars().count() + word.chars().count() + 1 > MAX_TITLE_CHARS {
            break;
        }
        if !title.is_empty() {
            title.push(' ');
        }
        title.push_str(word);
    }
    if title.is_empty() {
        "Note".into()
    } else {
        title
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 10, 24)
            .unwrap()
            .and_hms_opt(17, 6, 0)
            .unwrap()
    }

    #[test]
    fn titles_are_sanitised() {
        assert_eq!(title_from("Buy [[milk]] & eggs\nsecond line"), "Buy milk eggs");
        assert_eq!(title_from("###"), "Note");
        assert!(title_from(&"word ".repeat(50)).chars().count() <= MAX_TITLE_CHARS);
    }

    #[test]
    fn capture_creates_note_and_logs_to_daily() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(dir.path()).unwrap();
        let daily = DailyNotes::default();
        let quick = QuickNotes::default();

        let id = quick.capture(&mut vault, &daily, "Call Bob about [[Project X]]", now()).unwrap();
        assert_eq!(id.as_str(), "Quick Notes/2026-10-24 1706 Call Bob about Project X");

        let note = vault.get(&id).unwrap();
        assert!(is_quick_note(note));
        assert!(note.body().contains("[[Project X]]"));

        let daily_note = vault.get(&daily.id_for(now().date())).unwrap();
        assert!(daily_note.content.contains("- 17:06 [[Quick Notes/2026-10-24 1706 Call Bob"));

        // Same text, same minute -> unique id.
        let id2 = quick.capture(&mut vault, &daily, "Call Bob about [[Project X]]", now()).unwrap();
        assert_ne!(id, id2);
        assert_eq!(quick.recent(&vault, 10).len(), 2);
    }

    #[test]
    fn rejects_empty() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(dir.path()).unwrap();
        let r = QuickNotes::default().capture(&mut vault, &DailyNotes::default(), "  ", now());
        assert!(r.is_err());
    }
}
