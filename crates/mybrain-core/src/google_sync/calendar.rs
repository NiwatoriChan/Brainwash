//! Google Calendar REST API v3 sync client and offline iCalendar (`.ics`) import/export.

use chrono::{DateTime, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::events::{Event, EventDraft, EventStore};
use crate::google_sync::config::{ConflictStrategy, GoogleCalendarInfo, GoogleSyncConfig, SyncSummary};
use crate::google_sync::http::{HttpRequest, HttpTransport, url_encode};
use crate::vault::Vault;

const GCAL_BASE: &str = "https://www.googleapis.com/calendar/v3";

#[derive(Debug, Clone, Deserialize)]
struct CalendarListResponse {
    #[serde(default)]
    items: Vec<CalendarListItem>,
}

#[derive(Debug, Clone, Deserialize)]
struct CalendarListItem {
    id: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventsListResponse {
    #[serde(default)]
    items: Vec<GCalEvent>,
    #[serde(default)]
    next_sync_token: Option<String>,
}

/// Wire format for a Google Calendar v3 event resource.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GCalEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<GCalDateTime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<GCalDateTime>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recurrence: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GCalDateTime {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_time: Option<String>,
}

impl GCalEvent {
    /// Converts a local [`Event`] into a Google Calendar v3 payload.
    pub fn from_local(ev: &Event) -> Self {
        let (start, end) = match (ev.start, ev.end) {
            (None, _) => {
                let next_day = ev.date.succ_opt().unwrap_or(ev.date);
                (
                    GCalDateTime {
                        date: Some(ev.date.format("%Y-%m-%d").to_string()),
                        date_time: None,
                    },
                    GCalDateTime {
                        date: Some(next_day.format("%Y-%m-%d").to_string()),
                        date_time: None,
                    },
                )
            }
            (Some(s), Some(e)) => (
                GCalDateTime {
                    date: None,
                    date_time: Some(format!(
                        "{}T{}Z",
                        ev.date.format("%Y-%m-%d"),
                        s.format("%H:%M:%S")
                    )),
                },
                GCalDateTime {
                    date: None,
                    date_time: Some(format!(
                        "{}T{}Z",
                        ev.date.format("%Y-%m-%d"),
                        e.format("%H:%M:%S")
                    )),
                },
            ),
            (Some(s), None) => {
                let end_t = s + chrono::Duration::hours(1);
                let end_date = if end_t < s {
                    ev.date.succ_opt().unwrap_or(ev.date)
                } else {
                    ev.date
                };
                (
                    GCalDateTime {
                        date: None,
                        date_time: Some(format!(
                            "{}T{}Z",
                            ev.date.format("%Y-%m-%d"),
                            s.format("%H:%M:%S")
                        )),
                    },
                    GCalDateTime {
                        date: None,
                        date_time: Some(format!(
                            "{}T{}Z",
                            end_date.format("%Y-%m-%d"),
                            end_t.format("%H:%M:%S")
                        )),
                    },
                )
            }
        };

        Self {
            id: ev.external_id.clone(),
            etag: ev.etag.clone(),
            status: ev.status.clone(),
            summary: Some(ev.title.clone()),
            description: ev.description.clone(),
            location: ev.location.clone(),
            start: Some(start),
            end: Some(end),
            recurrence: ev
                .recurrence
                .as_deref()
                .map(|r| vec![normalize_rrule(r)])
                .unwrap_or_default(),
            updated: ev.updated.clone(),
            color_id: ev.color.clone(),
        }
    }

    /// Converts a Google Calendar v3 event into a local [`EventDraft`].
    pub fn to_draft(&self, calendar_id: &str) -> Option<EventDraft> {
        let start = self.start.as_ref()?;
        let (date, start_time) = parse_gcal_datetime(start)?;
        let end_time = self.end.as_ref().and_then(|e| {
            let (_, t) = parse_gcal_datetime(e)?;
            t
        });
        let mut draft = EventDraft::new(date);
        draft.title = self
            .summary
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("(Untitled Event)")
            .to_string();
        draft.start = start_time;
        draft.end = if start_time.is_some() {
            match end_time {
                Some(e) if Some(e) >= start_time => Some(e),
                _ => None,
            }
        } else {
            None
        };
        draft.location = self.location.clone().unwrap_or_default();
        draft.description = self.description.clone().unwrap_or_default();
        draft.external_id = self.id.clone();
        draft.calendar_id = Some(calendar_id.to_string());
        draft.etag = self.etag.clone();
        draft.updated = self.updated.clone();
        draft.recurrence = self.recurrence.first().cloned();
        draft.color = self.color_id.clone();
        draft.status = self.status.clone();
        Some(draft)
    }
}

fn parse_gcal_datetime(dt: &GCalDateTime) -> Option<(NaiveDate, Option<NaiveTime>)> {
    if let Some(ref d) = dt.date {
        let date = NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").ok()?;
        return Some((date, None));
    }
    if let Some(ref s) = dt.date_time {
        if let Ok(parsed) = DateTime::parse_from_rfc3339(s.trim()) {
            return Some((parsed.date_naive(), Some(parsed.time())));
        }
        if s.len() >= 16 {
            let date = NaiveDate::parse_from_str(&s[..10], "%Y-%m-%d").ok()?;
            let time = NaiveTime::parse_from_str(&s[11..16], "%H:%M").ok();
            return Some((date, time));
        }
    }
    None
}

fn normalize_rrule(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.to_ascii_uppercase().starts_with("RRULE:") {
        trimmed.to_string()
    } else {
        match trimmed.to_ascii_lowercase().as_str() {
            "daily" => "RRULE:FREQ=DAILY".into(),
            "weekly" => "RRULE:FREQ=WEEKLY".into(),
            "monthly" => "RRULE:FREQ=MONTHLY".into(),
            "yearly" | "annually" => "RRULE:FREQ=YEARLY".into(),
            _ => format!("RRULE:{trimmed}"),
        }
    }
}

/// Lists calendars accessible to the authenticated Google account.
pub fn list_calendars(
    transport: &dyn HttpTransport,
    access_token: &str,
) -> Result<Vec<GoogleCalendarInfo>> {
    if access_token.trim().is_empty() {
        return Err(Error::Sync("Google access token is required".into()));
    }
    let req = HttpRequest::get(format!("{GCAL_BASE}/users/me/calendarList")).bearer(access_token);
    let resp = transport.execute(&req)?;
    resp.ensure_success("Google Calendar listCalendars")?;
    let parsed: CalendarListResponse = serde_json::from_str(&resp.body)
        .map_err(|e| Error::Sync(format!("invalid calendarList JSON: {e}")))?;
    Ok(parsed
        .items
        .into_iter()
        .map(|c| GoogleCalendarInfo {
            id: c.id,
            summary: c.summary,
            primary: c.primary,
        })
        .collect())
}

/// Pulls events from Google Calendar (supports incremental `syncToken`).
pub fn pull_events(
    transport: &dyn HttpTransport,
    access_token: &str,
    calendar_id: &str,
    sync_token: Option<&str>,
) -> Result<(Vec<GCalEvent>, Option<String>)> {
    let cal = url_encode(calendar_id);
    let url = if let Some(tok) = sync_token.filter(|s| !s.trim().is_empty()) {
        format!(
            "{GCAL_BASE}/calendars/{cal}/events?syncToken={}",
            url_encode(tok)
        )
    } else {
        format!("{GCAL_BASE}/calendars/{cal}/events?singleEvents=false&maxResults=250")
    };
    let req = HttpRequest::get(url).bearer(access_token);
    let resp = transport.execute(&req)?;
    resp.ensure_success("Google Calendar listEvents")?;
    let parsed: EventsListResponse = serde_json::from_str(&resp.body)
        .map_err(|e| Error::Sync(format!("invalid events list JSON: {e}")))?;
    Ok((parsed.items, parsed.next_sync_token))
}

/// Creates a new event in Google Calendar and returns the created resource.
pub fn create_remote_event(
    transport: &dyn HttpTransport,
    access_token: &str,
    calendar_id: &str,
    payload: &GCalEvent,
) -> Result<GCalEvent> {
    let body = serde_json::to_string(payload)
        .map_err(|e| Error::Sync(format!("failed to serialize event: {e}")))?;
    let url = format!("{GCAL_BASE}/calendars/{}/events", url_encode(calendar_id));
    let req = HttpRequest::post(url, body)
        .bearer(access_token)
        .json_content();
    let resp = transport.execute(&req)?;
    resp.ensure_success("Google Calendar createEvent")?;
    serde_json::from_str(&resp.body)
        .map_err(|e| Error::Sync(format!("invalid created event JSON: {e}")))
}

/// Patches an existing event in Google Calendar.
pub fn update_remote_event(
    transport: &dyn HttpTransport,
    access_token: &str,
    calendar_id: &str,
    event_id: &str,
    payload: &GCalEvent,
) -> Result<GCalEvent> {
    let body = serde_json::to_string(payload)
        .map_err(|e| Error::Sync(format!("failed to serialize event: {e}")))?;
    let url = format!(
        "{GCAL_BASE}/calendars/{}/events/{}",
        url_encode(calendar_id),
        url_encode(event_id)
    );
    let req = HttpRequest::patch(url, body)
        .bearer(access_token)
        .json_content();
    let resp = transport.execute(&req)?;
    resp.ensure_success("Google Calendar updateEvent")?;
    serde_json::from_str(&resp.body)
        .map_err(|e| Error::Sync(format!("invalid updated event JSON: {e}")))
}

/// Deletes an event from Google Calendar.
pub fn delete_remote_event(
    transport: &dyn HttpTransport,
    access_token: &str,
    calendar_id: &str,
    event_id: &str,
) -> Result<()> {
    let url = format!(
        "{GCAL_BASE}/calendars/{}/events/{}",
        url_encode(calendar_id),
        url_encode(event_id)
    );
    let req = HttpRequest::delete(url).bearer(access_token);
    let resp = transport.execute(&req)?;
    if resp.status == 404 || resp.status == 410 {
        return Ok(());
    }
    resp.ensure_success("Google Calendar deleteEvent")?;
    Ok(())
}

/// Performs a bidirectional sync between the vault's [`EventStore`] and Google Calendar.
pub fn sync_calendar_with_vault(
    transport: &dyn HttpTransport,
    vault: &mut Vault,
    events_folder: &str,
    config: &mut GoogleSyncConfig,
) -> Result<SyncSummary> {
    if !config.has_access_token() {
        return Err(Error::Sync(
            "No Google OAuth2 access token configured. Add one in Google Sync settings.".into(),
        ));
    }

    let store = EventStore::new(events_folder);
    let cal_id = config.calendar_id.clone();
    let token = config.access_token.clone();
    let mut summary = SyncSummary::default();

    // 1. Pull remote changes from Google Calendar
    let (remote_events, next_sync_token) =
        pull_events(transport, &token, &cal_id, config.calendar_sync_token.as_deref())?;

    for remote in &remote_events {
        let Some(ref remote_id) = remote.id else {
            continue;
        };

        // Handle deleted/cancelled events
        if remote.status.as_deref() == Some("cancelled") {
            if let Some(local) = store.find_by_external_id(vault, remote_id) {
                store.delete(vault, &local)?;
                summary.deleted_local += 1;
            }
            continue;
        }

        let Some(draft) = remote.to_draft(&cal_id) else {
            summary.skipped += 1;
            continue;
        };

        if let Some(local) = store.find_by_external_id(vault, remote_id) {
            if local.etag.is_some() && local.etag == remote.etag {
                summary.skipped += 1;
                continue;
            }

            let push_local = match config.conflict_strategy {
                ConflictStrategy::LocalWins => true,
                ConflictStrategy::RemoteWins => false,
                ConflictStrategy::LastWriteWins => {
                    match (local.updated.as_deref(), remote.updated.as_deref()) {
                        (Some(l), Some(r)) => l > r,
                        _ => false,
                    }
                }
            };

            if push_local {
                let payload = GCalEvent::from_local(&local);
                let updated = update_remote_event(transport, &token, &cal_id, remote_id, &payload)?;
                let mut local_draft = local.to_draft();
                local_draft.etag = updated.etag;
                local_draft.updated = updated.updated;
                store.update(vault, &local, &local_draft)?;
                summary.updated_remote += 1;
            } else {
                store.update(vault, &local, &draft)?;
                summary.updated_local += 1;
            }
        } else {
            store.create(vault, &draft)?;
            summary.created_local += 1;
        }
    }

    // 2. Push local-only events (without an external_id) to Google Calendar
    let local_events = store.all(vault);
    for local in local_events {
        if local.is_synced() {
            continue;
        }
        let payload = GCalEvent::from_local(&local);
        match create_remote_event(transport, &token, &cal_id, &payload) {
            Ok(created) => {
                let mut updated_draft = local.to_draft();
                updated_draft.external_id = created.id;
                updated_draft.calendar_id = Some(cal_id.clone());
                updated_draft.etag = created.etag;
                updated_draft.updated = created.updated;
                store.update(vault, &local, &updated_draft)?;
                summary.created_remote += 1;
            }
            Err(e) => summary.warnings.push(format!("push '{}': {e}", local.title)),
        }
    }

    if next_sync_token.is_some() {
        config.calendar_sync_token = next_sync_token;
    }
    config.last_calendar_sync = Some(chrono::Utc::now().to_rfc3339());
    config.push_log(summary.format_short("Calendar sync"));
    Ok(summary)
}

/// Exports vault events to a standard RFC 5545 iCalendar (`.ics`) string
/// compatible with Google Calendar "Import & Export".
pub fn export_ics(events: &[Event]) -> String {
    let mut out = String::new();
    out.push_str("BEGIN:VCALENDAR\r\n");
    out.push_str("VERSION:2.0\r\n");
    out.push_str("PRODID:-//Brainwash//Events Sync//EN\r\n");
    out.push_str("CALSCALE:GREGORIAN\r\n");
    out.push_str("METHOD:PUBLISH\r\n");

    for (idx, ev) in events.iter().enumerate() {
        out.push_str("BEGIN:VEVENT\r\n");
        let uid = ev
            .external_id
            .clone()
            .unwrap_or_else(|| format!("brainwash-{}-{idx}@local", ev.date.format("%Y%m%d")));
        out.push_str(&format!("UID:{uid}\r\n"));
        out.push_str(&format!("SUMMARY:{}\r\n", ics_escape(&ev.title)));

        match (ev.start, ev.end) {
            (None, _) => {
                let next = ev.date.succ_opt().unwrap_or(ev.date);
                out.push_str(&format!("DTSTART;VALUE=DATE:{}\r\n", ev.date.format("%Y%m%d")));
                out.push_str(&format!("DTEND;VALUE=DATE:{}\r\n", next.format("%Y%m%d")));
            }
            (Some(s), Some(e)) => {
                out.push_str(&format!(
                    "DTSTART:{}T{}Z\r\n",
                    ev.date.format("%Y%m%d"),
                    s.format("%H%M%S")
                ));
                out.push_str(&format!(
                    "DTEND:{}T{}Z\r\n",
                    ev.date.format("%Y%m%d"),
                    e.format("%H%M%S")
                ));
            }
            (Some(s), None) => {
                let e = s + chrono::Duration::hours(1);
                out.push_str(&format!(
                    "DTSTART:{}T{}Z\r\n",
                    ev.date.format("%Y%m%d"),
                    s.format("%H%M%S")
                ));
                out.push_str(&format!(
                    "DTEND:{}T{}Z\r\n",
                    ev.date.format("%Y%m%d"),
                    e.format("%H%M%S")
                ));
            }
        }

        if let Some(ref loc) = ev.location {
            if !loc.trim().is_empty() {
                out.push_str(&format!("LOCATION:{}\r\n", ics_escape(loc)));
            }
        }
        if let Some(ref desc) = ev.description {
            if !desc.trim().is_empty() {
                out.push_str(&format!("DESCRIPTION:{}\r\n", ics_escape(desc)));
            }
        }
        if let Some(ref rrule) = ev.recurrence {
            let norm = normalize_rrule(rrule);
            out.push_str(&format!("{norm}\r\n"));
        }
        if let Some(ref st) = ev.status {
            out.push_str(&format!("STATUS:{}\r\n", st.to_ascii_uppercase()));
        }
        out.push_str("END:VEVENT\r\n");
    }

    out.push_str("END:VCALENDAR\r\n");
    out
}

/// Imports events from an RFC 5545 iCalendar (`.ics`) string into the vault's [`EventStore`].
pub fn import_ics_into_vault(
    ics_content: &str,
    vault: &mut Vault,
    events_folder: &str,
) -> Result<SyncSummary> {
    let unfolded = unfold_ics_lines(ics_content);
    let store = EventStore::new(events_folder);
    let mut summary = SyncSummary::default();

    let mut in_event = false;
    let mut draft: Option<EventDraft> = None;

    for raw in unfolded {
        let line = raw.trim();
        if line.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_event = true;
            draft = Some(EventDraft::new(chrono::Local::now().date_naive()));
            continue;
        }
        if line.eq_ignore_ascii_case("END:VEVENT") {
            in_event = false;
            if let Some(d) = draft.take() {
                if d.title.trim().is_empty() {
                    summary.skipped += 1;
                    continue;
                }
                if let Some(ref uid) = d.external_id {
                    if let Some(existing) = store.find_by_external_id(vault, uid) {
                        store.update(vault, &existing, &d)?;
                        summary.updated_local += 1;
                        continue;
                    }
                }
                store.create(vault, &d)?;
                summary.created_local += 1;
            }
            continue;
        }
        if !in_event {
            continue;
        }
        let Some(ref mut d) = draft else { continue };
        let Some((key_full, val)) = line.split_once(':') else {
            continue;
        };
        let key = key_full.split(';').next().unwrap_or(key_full).to_ascii_uppercase();
        match key.as_str() {
            "SUMMARY" => d.title = ics_unescape(val),
            "LOCATION" => d.location = ics_unescape(val),
            "DESCRIPTION" => d.description = ics_unescape(val),
            "UID" => {
                let u = val.trim();
                if !u.is_empty() {
                    d.external_id = Some(u.to_string());
                }
            }
            "DTSTART" => {
                if let Some((date, time)) = parse_ics_datetime(val.trim()) {
                    d.date = date;
                    d.start = time;
                }
            }
            "DTEND" => {
                if let Some((_, time)) = parse_ics_datetime(val.trim()) {
                    d.end = time;
                }
            }
            "RRULE" => d.recurrence = Some(format!("RRULE:{val}")),
            "STATUS" => d.status = Some(val.trim().to_ascii_lowercase()),
            _ => {}
        }
    }

    Ok(summary)
}

fn unfold_ics_lines(input: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in input.lines() {
        let line = raw.trim_end_matches('\r');
        if (line.starts_with(' ') || line.starts_with('\t')) && !lines.is_empty() {
            if let Some(last) = lines.last_mut() {
                last.push_str(&line[1..]);
            }
        } else {
            lines.push(line.to_string());
        }
    }
    lines
}

fn parse_ics_datetime(val: &str) -> Option<(NaiveDate, Option<NaiveTime>)> {
    if val.len() == 8 {
        let d = NaiveDate::parse_from_str(val, "%Y%m%d").ok()?;
        return Some((d, None));
    }
    if val.len() >= 15 && val.as_bytes().get(8) == Some(&b'T') {
        let d = NaiveDate::parse_from_str(&val[..8], "%Y%m%d").ok()?;
        let t = NaiveTime::parse_from_str(&val[9..15], "%H%M%S").ok();
        return Some((d, t));
    }
    None
}

fn ics_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

fn ics_unescape(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\N", "\n")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}
