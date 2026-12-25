//! Google Keep sync client (Keep API v1 for Workspace Enterprise) and
//! offline Google Takeout JSON import/export (works for all personal Gmail accounts).

use std::fs;
use std::path::Path;

use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::daily::DailyNotes;
use crate::error::{Error, Result};
use crate::frontmatter::Frontmatter;
use crate::google_sync::config::{ConflictStrategy, GoogleSyncConfig, KeepSyncMode, SyncSummary};
use crate::google_sync::http::{HttpRequest, HttpTransport};
use crate::note::Note;
use crate::quick::{
    QuickNoteDraft, QuickNotes, google_keep_id, is_archived, is_pinned, note_labels,
};
use crate::vault::Vault;

const GKEEP_BASE: &str = "https://keep.googleapis.com/v1";

/// Google Keep Takeout JSON schema (exported via takeout.google.com).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeoutKeepNote {
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub is_trashed: bool,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default)]
    pub is_archived: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text_content: String,
    #[serde(default)]
    pub list_content: Vec<TakeoutListItem>,
    #[serde(default)]
    pub labels: Vec<TakeoutLabel>,
    #[serde(default)]
    pub created_timestamp_usec: Option<i64>,
    #[serde(default)]
    pub user_edited_timestamp_usec: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeoutListItem {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub is_checked: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TakeoutLabel {
    #[serde(default)]
    pub name: String,
}

/// Official Google Keep API v1 Note resource (Workspace Enterprise).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeepApiNote {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<KeepApiBody>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_time: Option<String>,
    #[serde(default)]
    pub trashed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeepApiBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<KeepApiTextContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<KeepApiListContent>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KeepApiTextContent {
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeepApiListContent {
    #[serde(default)]
    pub list_items: Vec<KeepApiListItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeepApiListItem {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<KeepApiTextContent>,
    #[serde(default)]
    pub checked: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct KeepListNotesResponse {
    #[serde(default)]
    notes: Vec<KeepApiNote>,
}

/// Maps a Google Keep color name to Brainwash's Quick Note color ID.
pub fn keep_color_to_local(keep_color: &str) -> &'static str {
    match keep_color.trim().to_ascii_uppercase().as_str() {
        "RED" | "CORAL" => "coral",
        "ORANGE" | "PEACH" => "peach",
        "YELLOW" | "SAND" => "sand",
        "GREEN" | "MINT" => "mint",
        "TEAL" => "teal",
        "BLUE" | "SKY" => "sky",
        "CERULEAN" | "DUSK" | "DARK_BLUE" => "dusk",
        "PURPLE" | "LAVENDER" => "lavender",
        "PINK" | "BLOSSOM" => "pink",
        "BROWN" | "CLAY" => "clay",
        _ => "default",
    }
}

/// Maps a Brainwash Quick Note color ID to a Google Keep Takeout color name.
pub fn local_color_to_keep(local_color: &str) -> &'static str {
    match local_color.trim().to_ascii_lowercase().as_str() {
        "coral" => "RED",
        "peach" => "ORANGE",
        "sand" => "YELLOW",
        "mint" => "GREEN",
        "teal" => "TEAL",
        "sky" => "BLUE",
        "dusk" => "CERULEAN",
        "lavender" => "PURPLE",
        "pink" => "PINK",
        "clay" => "BROWN",
        _ => "DEFAULT",
    }
}

fn usec_to_naive_dt(usec: Option<i64>) -> NaiveDateTime {
    usec.and_then(DateTime::from_timestamp_micros)
        .map(|dt| dt.naive_local())
        .unwrap_or_else(|| chrono::Local::now().naive_local())
}

fn usec_to_rfc3339(usec: Option<i64>) -> Option<String> {
    usec.and_then(DateTime::from_timestamp_micros)
        .map(|dt| dt.to_rfc3339())
}

fn strip_leading_h1(body: &str) -> String {
    let trimmed = body.trim_start();
    if let Some(rest) = trimmed.strip_prefix("# ") {
        if let Some((_, after)) = rest.split_once('\n') {
            return after.trim().to_string();
        }
    }
    trimmed.trim().to_string()
}

/// Converts a single [`TakeoutKeepNote`] JSON into a vault [`QuickNoteDraft`].
pub fn takeout_to_draft(kn: &TakeoutKeepNote, stable_id: String) -> QuickNoteDraft {
    let body = if !kn.list_content.is_empty() {
        kn.list_content
            .iter()
            .map(|item| {
                let mark = if item.is_checked { "x" } else { " " };
                format!("- [{mark}] {}", item.text.trim())
            })
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        kn.text_content.trim().to_string()
    };

    QuickNoteDraft {
        title: (!kn.title.trim().is_empty()).then(|| kn.title.trim().to_string()),
        body,
        pinned: kn.is_pinned,
        archived: kn.is_archived,
        color: Some(keep_color_to_local(&kn.color).to_string()),
        labels: kn
            .labels
            .iter()
            .map(|l| l.name.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        google_keep_id: Some(stable_id),
        updated: usec_to_rfc3339(kn.user_edited_timestamp_usec),
        log_to_daily: false,
    }
}

/// Imports a single Google Takeout Keep `.json` note string into the vault.
pub fn import_takeout_note_json(
    json: &str,
    stable_id: &str,
    vault: &mut Vault,
    daily: &DailyNotes,
    quick_folder: &str,
) -> Result<SyncSummary> {
    let kn: TakeoutKeepNote = serde_json::from_str(json)
        .map_err(|e| Error::Sync(format!("invalid Google Keep Takeout JSON: {e}")))?;
    let mut summary = SyncSummary::default();
    if kn.is_trashed {
        summary.skipped += 1;
        return Ok(summary);
    }

    let qn = QuickNotes {
        folder: quick_folder.to_string(),
        log_to_daily: false,
    };
    let draft = takeout_to_draft(&kn, stable_id.to_string());
    if draft.title.is_none() && draft.body.trim().is_empty() {
        summary.skipped += 1;
        return Ok(summary);
    }

    if let Some(existing_id) = qn.find_by_keep_id(vault, stable_id).map(|n| n.id.clone()) {
        qn.update_note(
            vault,
            &existing_id,
            draft.title.as_deref().unwrap_or(""),
            &draft.body,
            draft.pinned,
            draft.archived,
            draft.color.as_deref().unwrap_or("default"),
            &draft.labels,
        )?;
        summary.updated_local += 1;
    } else {
        let now = usec_to_naive_dt(kn.created_timestamp_usec);
        qn.capture_keep(vault, daily, draft, now)?;
        summary.created_local += 1;
    }
    Ok(summary)
}

/// Imports all `.json` files in a Google Takeout `Keep/` directory (or a single `.json` file).
pub fn import_takeout_path(
    path: &Path,
    vault: &mut Vault,
    daily: &DailyNotes,
    quick_folder: &str,
) -> Result<SyncSummary> {
    if !path.exists() {
        return Err(Error::Sync(format!(
            "Takeout path does not exist: {}",
            path.display()
        )));
    }
    let mut total = SyncSummary::default();
    if path.is_file() {
        let raw = fs::read_to_string(path).map_err(|e| Error::io(path, e))?;
        // Support either a JSON array of notes or a single Takeout note object.
        if raw.trim_start().starts_with('[') {
            let notes: Vec<TakeoutKeepNote> = serde_json::from_str(&raw)
                .map_err(|e| Error::Sync(format!("invalid Takeout JSON array: {e}")))?;
            for (i, kn) in notes.into_iter().enumerate() {
                let single_json = serde_json::to_string(&kn)
                    .map_err(|e| Error::Sync(format!("serialize error: {e}")))?;
                let sid = format!("takeout-{i}-{}", kn.created_timestamp_usec.unwrap_or(0));
                let s = import_takeout_note_json(&single_json, &sid, vault, daily, quick_folder)?;
                total.created_local += s.created_local;
                total.updated_local += s.updated_local;
                total.skipped += s.skipped;
            }
        } else {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("takeout-note");
            let s = import_takeout_note_json(&raw, &format!("takeout:{stem}"), vault, daily, quick_folder)?;
            total.created_local += s.created_local;
            total.updated_local += s.updated_local;
            total.skipped += s.skipped;
        }
        return Ok(total);
    }

    let entries = fs::read_dir(path).map_err(|e| Error::io(path, e))?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("json") {
            let raw = match fs::read_to_string(&p) {
                Ok(r) => r,
                Err(e) => {
                    total.warnings.push(format!("{}: {e}", p.display()));
                    continue;
                }
            };
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("note");
            match import_takeout_note_json(&raw, &format!("takeout:{stem}"), vault, daily, quick_folder) {
                Ok(s) => {
                    total.created_local += s.created_local;
                    total.updated_local += s.updated_local;
                    total.skipped += s.skipped;
                }
                Err(e) => total.warnings.push(format!("{stem}: {e}")),
            }
        }
    }
    Ok(total)
}

/// Exports vault quick notes to a Google Takeout-compatible JSON array.
pub fn export_takeout_json(notes: &[&Note]) -> Result<String> {
    let items: Vec<TakeoutKeepNote> = notes
        .iter()
        .map(|note| {
            let fm = note.frontmatter();
            let title = fm
                .get("title")
                .map(str::to_owned)
                .unwrap_or_else(|| note.id.name().to_string());
            let body = strip_leading_h1(note.body());
            let is_checklist = body
                .lines()
                .filter(|l| !l.trim().is_empty())
                .all(|l| l.trim().starts_with("- [ ] ") || l.trim().starts_with("- [x] ") || l.trim().starts_with("- [X] "));

            let (text_content, list_content) = if is_checklist && !body.trim().is_empty() {
                let items = body
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| {
                        let t = l.trim();
                        if let Some(rest) = t.strip_prefix("- [x] ").or_else(|| t.strip_prefix("- [X] ")) {
                            TakeoutListItem {
                                text: rest.to_string(),
                                is_checked: true,
                            }
                        } else if let Some(rest) = t.strip_prefix("- [ ] ") {
                            TakeoutListItem {
                                text: rest.to_string(),
                                is_checked: false,
                            }
                        } else {
                            TakeoutListItem {
                                text: t.to_string(),
                                is_checked: false,
                            }
                        }
                    })
                    .collect();
                (String::new(), items)
            } else {
                (body, Vec::new())
            };

            let labels = note_labels(note)
                .into_iter()
                .map(|name| TakeoutLabel { name })
                .collect();

            TakeoutKeepNote {
                color: local_color_to_keep(fm.get("color").unwrap_or("default")).to_string(),
                is_trashed: false,
                is_pinned: is_pinned(note),
                is_archived: is_archived(note),
                title,
                text_content,
                list_content,
                labels,
                created_timestamp_usec: Some(Utc::now().timestamp_micros()),
                user_edited_timestamp_usec: Some(Utc::now().timestamp_micros()),
            }
        })
        .collect();

    serde_json::to_string_pretty(&items)
        .map_err(|e| Error::Sync(format!("failed to export Keep JSON: {e}")))
}

/// Lists notes via the official Google Keep API v1 (Workspace Enterprise).
pub fn list_api_notes(
    transport: &dyn HttpTransport,
    access_token: &str,
) -> Result<Vec<KeepApiNote>> {
    if access_token.trim().is_empty() {
        return Err(Error::Sync("Google access token is required for Keep API v1".into()));
    }
    let req = HttpRequest::get(format!("{GKEEP_BASE}/notes")).bearer(access_token);
    let resp = transport.execute(&req)?;
    resp.ensure_success("Google Keep listNotes")?;
    let parsed: KeepListNotesResponse = serde_json::from_str(&resp.body)
        .map_err(|e| Error::Sync(format!("invalid Keep API JSON: {e}")))?;
    Ok(parsed.notes)
}

/// Creates a note via the official Google Keep API v1 (Workspace Enterprise).
pub fn create_api_note(
    transport: &dyn HttpTransport,
    access_token: &str,
    note: &KeepApiNote,
) -> Result<KeepApiNote> {
    let body = serde_json::to_string(note)
        .map_err(|e| Error::Sync(format!("failed to serialize Keep note: {e}")))?;
    let req = HttpRequest::post(format!("{GKEEP_BASE}/notes"), body)
        .bearer(access_token)
        .json_content();
    let resp = transport.execute(&req)?;
    resp.ensure_success("Google Keep createNote")?;
    serde_json::from_str(&resp.body)
        .map_err(|e| Error::Sync(format!("invalid created Keep note JSON: {e}")))
}

fn keep_api_note_to_draft(kn: &KeepApiNote) -> QuickNoteDraft {
    let body = if let Some(ref b) = kn.body {
        if let Some(ref list) = b.list {
            list.list_items
                .iter()
                .map(|item| {
                    let mark = if item.checked { "x" } else { " " };
                    let txt = item
                        .text
                        .as_ref()
                        .map(|t| t.text.as_str())
                        .unwrap_or_default();
                    format!("- [{mark}] {}", txt.trim())
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else if let Some(ref text) = b.text {
            text.text.trim().to_string()
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    QuickNoteDraft {
        title: kn
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        body,
        pinned: false,
        archived: false,
        color: Some("default".into()),
        labels: Vec::new(),
        google_keep_id: kn.name.clone(),
        updated: kn.update_time.clone(),
        log_to_daily: false,
    }
}

/// Syncs Quick Notes with Google Keep according to [`KeepSyncMode`].
pub fn sync_keep_with_vault(
    transport: &dyn HttpTransport,
    vault: &mut Vault,
    daily: &DailyNotes,
    config: &mut GoogleSyncConfig,
) -> Result<SyncSummary> {
    let folder = config.quick_notes_folder.clone();
    let qn = QuickNotes {
        folder: folder.clone(),
        log_to_daily: false,
    };

    let summary = match config.keep_mode {
        KeepSyncMode::TakeoutJson => {
            if config.takeout_path.trim().is_empty() {
                return Err(Error::Sync(
                    "Set a Google Takeout Keep JSON file or folder path first.".into(),
                ));
            }
            import_takeout_path(Path::new(config.takeout_path.trim()), vault, daily, &folder)?
        }
        KeepSyncMode::WorkspaceApi => {
            if !config.has_access_token() {
                return Err(Error::Sync(
                    "Google OAuth2 access token is required for Keep API v1.".into(),
                ));
            }
            let token = config.access_token.clone();
            let remote_notes = list_api_notes(transport, &token)?;
            let mut sum = SyncSummary::default();

            for rn in &remote_notes {
                let Some(ref rname) = rn.name else { continue };
                if rn.trashed {
                    if let Some(id) = qn.find_by_keep_id(vault, rname).map(|n| n.id.clone()) {
                        vault.delete(&id)?;
                        sum.deleted_local += 1;
                    }
                    continue;
                }
                let draft = keep_api_note_to_draft(rn);
                if let Some(existing) = qn.find_by_keep_id(vault, rname) {
                    let existing_id = existing.id.clone();
                    let local_updated = existing.frontmatter().get("updated").map(str::to_owned);
                    let keep_local = match config.conflict_strategy {
                        ConflictStrategy::LocalWins => true,
                        ConflictStrategy::RemoteWins => false,
                        ConflictStrategy::LastWriteWins => {
                            match (local_updated.as_deref(), rn.update_time.as_deref()) {
                                (Some(l), Some(r)) => l > r,
                                _ => false,
                            }
                        }
                    };
                    if keep_local {
                        sum.skipped += 1;
                    } else {
                        qn.update_note(
                            vault,
                            &existing_id,
                            draft.title.as_deref().unwrap_or(""),
                            &draft.body,
                            is_pinned(existing),
                            is_archived(existing),
                            existing.frontmatter().get("color").unwrap_or("default"),
                            &note_labels(existing),
                        )?;
                        sum.updated_local += 1;
                    }
                } else {
                    let now = chrono::Local::now().naive_local();
                    qn.capture_keep(vault, daily, draft, now)?;
                    sum.created_local += 1;
                }
            }

            // Push unsynced local quick notes to Keep API v1
            let local_ids: Vec<_> = qn
                .all(vault)
                .into_iter()
                .filter(|n| google_keep_id(n).is_none())
                .map(|n| n.id.clone())
                .collect();
            for id in local_ids {
                let Some(note) = vault.get(&id) else { continue };
                let fm = note.frontmatter();
                let title = fm
                    .get("title")
                    .map(str::to_owned)
                    .unwrap_or_else(|| note.id.name().to_string());
                let body_text = strip_leading_h1(note.body());
                let payload = KeepApiNote {
                    title: Some(title),
                    body: Some(KeepApiBody {
                        text: Some(KeepApiTextContent { text: body_text }),
                        list: None,
                    }),
                    ..Default::default()
                };
                match create_api_note(transport, &token, &payload) {
                    Ok(created) => {
                        if let Some(ref remote_name) = created.name {
                            if let Some(n) = vault.get(&id) {
                                let (mut fm_edit, body_raw) = Frontmatter::parse(&n.content);
                                let body_owned = body_raw.to_owned();
                                fm_edit.set("google_keep_id", remote_name);
                                if let Some(ref ut) = created.update_time {
                                    fm_edit.set("updated", ut);
                                }
                                vault.save(&id, &format!("{}{body_owned}", fm_edit.render()))?;
                            }
                        }
                        sum.created_remote += 1;
                    }
                    Err(e) => sum.warnings.push(format!("push '{}': {e}", id.name())),
                }
            }
            sum
        }
    };

    config.last_keep_sync = Some(Utc::now().to_rfc3339());
    config.push_log(summary.format_short("Keep sync"));
    Ok(summary)
}
