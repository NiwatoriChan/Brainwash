//! Google Calendar & Google Keep synchronization engine.
//!
//! Provides UI-agnostic sync logic for:
//! - **Google Calendar API v3**: bidirectional event sync with incremental `syncToken`
//!   plus offline RFC 5545 `.ics` import/export.
//! - **Google Keep**: official Keep API v1 (Workspace Enterprise) plus offline
//!   Google Takeout JSON import/export (works for all personal Gmail accounts).
//! - **OAuth 2.0**: consent URL builder, authorization code exchange, and token refresh.

pub mod calendar;
pub mod config;
pub mod http;
pub mod keep;
pub mod oauth;

pub use calendar::{
    GCalDateTime, GCalEvent, create_remote_event, delete_remote_event, export_ics,
    import_ics_into_vault, list_calendars, pull_events, sync_calendar_with_vault,
    update_remote_event,
};
pub use config::{
    ConflictStrategy, GoogleCalendarInfo, GoogleSyncConfig, KeepSyncMode, SyncSummary,
};
pub use http::{CurlTransport, HttpMethod, HttpRequest, HttpResponse, HttpTransport, MockTransport};
pub use keep::{
    KeepApiBody, KeepApiListContent, KeepApiListItem, KeepApiNote, KeepApiTextContent,
    TakeoutKeepNote, TakeoutLabel, TakeoutListItem, create_api_note, export_takeout_json,
    import_takeout_note_json, import_takeout_path, keep_color_to_local, list_api_notes,
    local_color_to_keep, sync_keep_with_vault, takeout_to_draft,
};
pub use oauth::{
    DEFAULT_REDIRECT_URI, OAuthTokenResponse, SCOPE_CALENDAR, SCOPE_CALENDAR_LIST, SCOPE_KEEP,
    build_auth_url, exchange_code, refresh_access_token,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daily::DailyNotes;
    use crate::events::{EventDraft, EventStore};
    use crate::quick::QuickNotes;
    use crate::vault::Vault;
    use chrono::{NaiveDate, NaiveTime};

    #[test]
    fn ics_export_and_import_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(dir.path()).unwrap();
        let store = EventStore::default();

        let mut draft = EventDraft::new(NaiveDate::from_ymd_opt(2026, 12, 26).unwrap());
        draft.title = "Design Review".into();
        draft.start = Some(NaiveTime::from_hms_opt(10, 0, 0).unwrap());
        draft.end = Some(NaiveTime::from_hms_opt(11, 30, 0).unwrap());
        draft.location = "Room 42".into();
        draft.description = "Walk through wireframes".into();
        draft.external_id = Some("gcal-123".into());
        draft.recurrence = Some("weekly".into());
        store.create(&mut vault, &draft).unwrap();

        let ics = export_ics(&store.all(&vault));
        assert!(ics.contains("BEGIN:VCALENDAR"));
        assert!(ics.contains("SUMMARY:Design Review"));
        assert!(ics.contains("UID:gcal-123"));
        assert!(ics.contains("RRULE:FREQ=WEEKLY"));

        let dir2 = tempfile::tempdir().unwrap();
        let mut vault2 = Vault::open(dir2.path()).unwrap();
        let sum = import_ics_into_vault(&ics, &mut vault2, "Events").unwrap();
        assert_eq!(sum.created_local, 1);

        let imported = store.all(&vault2);
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].title, "Design Review");
        assert_eq!(imported[0].external_id.as_deref(), Some("gcal-123"));
        assert_eq!(imported[0].location.as_deref(), Some("Room 42"));
        assert_eq!(imported[0].time_label(), "10:00 – 11:30");

        // Re-importing same UID updates instead of duplicating.
        let sum2 = import_ics_into_vault(&ics, &mut vault2, "Events").unwrap();
        assert_eq!(sum2.updated_local, 1);
        assert_eq!(store.all(&vault2).len(), 1);
    }

    #[test]
    fn google_calendar_bidirectional_sync_with_mock() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(dir.path()).unwrap();
        let store = EventStore::default();

        // Create a local unsynced event that should be pushed to Google Calendar.
        let mut local = EventDraft::new(NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
        local.title = "Local Standup".into();
        local.start = Some(NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        local.end = Some(NaiveTime::from_hms_opt(9, 30, 0).unwrap());
        store.create(&mut vault, &local).unwrap();

        let mock = MockTransport::new(vec![
            HttpResponse {
                status: 200,
                body: r#"{
                    "items": [{
                        "id": "remote-evt-1",
                        "etag": "\"e1\"",
                        "status": "confirmed",
                        "summary": "Cloud Sync Meeting",
                        "location": "Google Meet",
                        "start": { "dateTime": "2026-12-29T14:00:00Z" },
                        "end": { "dateTime": "2026-12-29T15:00:00Z" },
                        "updated": "2026-12-25T10:00:00Z"
                    }],
                    "nextSyncToken": "tok-abc"
                }"#
                .into(),
            },
            HttpResponse {
                status: 200,
                body: r#"{
                    "id": "pushed-evt-2",
                    "etag": "\"e2\"",
                    "updated": "2026-12-25T10:01:00Z"
                }"#
                .into(),
            },
        ]);

        let mut cfg = GoogleSyncConfig {
            access_token: "test-token".into(),
            calendar_id: "primary".into(),
            ..Default::default()
        };

        let sum = sync_calendar_with_vault(&mock, &mut vault, "Events", &mut cfg).unwrap();
        assert_eq!(sum.created_local, 1);
        assert_eq!(sum.created_remote, 1);
        assert_eq!(cfg.calendar_sync_token.as_deref(), Some("tok-abc"));

        let events = store.all(&vault);
        assert_eq!(events.len(), 2);
        assert!(store.find_by_external_id(&vault, "remote-evt-1").is_some());
        assert!(store.find_by_external_id(&vault, "pushed-evt-2").is_some());
    }

    #[test]
    fn keep_takeout_import_and_export_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(dir.path()).unwrap();
        let daily = DailyNotes::default();
        let qn = QuickNotes::default();

        let sample = r#"{
            "color": "YELLOW",
            "isTrashed": false,
            "isPinned": true,
            "isArchived": false,
            "title": "Groceries",
            "listContent": [
                { "text": "Oat milk", "isChecked": false },
                { "text": "Coffee beans", "isChecked": true }
            ],
            "labels": [{ "name": "Shopping" }, { "name": "Home" }],
            "createdTimestampUsec": 1766697600000000,
            "userEditedTimestampUsec": 1766697900000000
        }"#;

        let sum = import_takeout_note_json(sample, "takeout:groceries", &mut vault, &daily, "Quick Notes").unwrap();
        assert_eq!(sum.created_local, 1);

        let note = qn.find_by_keep_id(&vault, "takeout:groceries").expect("imported note");
        assert!(crate::quick::is_pinned(note));
        assert_eq!(note.frontmatter().get("color"), Some("sand"));
        assert_eq!(crate::quick::note_labels(note), vec!["Shopping", "Home"]);
        assert!(note.body().contains("- [ ] Oat milk"));
        assert!(note.body().contains("- [x] Coffee beans"));

        // Toggle checklist item
        let id = note.id.clone();
        let line_idx = note
            .body()
            .lines()
            .position(|l| l.contains("Oat milk"))
            .unwrap();
        assert!(qn.toggle_checklist_item(&mut vault, &id, line_idx).unwrap());
        assert!(vault.get(&id).unwrap().body().contains("- [x] Oat milk"));

        // Export back to Takeout JSON
        let all_notes = qn.all(&vault);
        let exported = export_takeout_json(&all_notes).unwrap();
        assert!(exported.contains("\"title\": \"Groceries\""));
        assert!(exported.contains("\"color\": \"YELLOW\""));
        assert!(exported.contains("\"isPinned\": true"));
    }

    #[test]
    fn oauth_url_contains_scopes() {
        let url = build_auth_url("my-client-id", DEFAULT_REDIRECT_URI, true, true);
        assert!(url.contains("client_id=my-client-id"));
        assert!(url.contains("calendar.events"));
        assert!(url.contains("keep"));
    }
}
