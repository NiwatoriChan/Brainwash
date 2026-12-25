//! Configuration, state, and summary types for Google Calendar & Google Keep sync.

use serde::{Deserialize, Serialize};

/// Conflict resolution policy when both a local item and a remote item changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictStrategy {
    /// Most recent `updated` timestamp wins.
    #[default]
    LastWriteWins,
    /// Local vault version always overwrites the remote version.
    LocalWins,
    /// Remote Google version always overwrites the local vault version.
    RemoteWins,
}

impl ConflictStrategy {
    pub fn label(self) -> &'static str {
        match self {
            ConflictStrategy::LastWriteWins => "Last Write Wins",
            ConflictStrategy::LocalWins => "Local Wins",
            ConflictStrategy::RemoteWins => "Remote Wins",
        }
    }

    pub fn next(self) -> Self {
        match self {
            ConflictStrategy::LastWriteWins => ConflictStrategy::LocalWins,
            ConflictStrategy::LocalWins => ConflictStrategy::RemoteWins,
            ConflictStrategy::RemoteWins => ConflictStrategy::LastWriteWins,
        }
    }
}

/// Sync backend mode for Google Keep.
///
/// Google's official Keep REST API (`keep.googleapis.com/v1`) is restricted to
/// Google Workspace Enterprise accounts. Personal Gmail accounts can use
/// Google Takeout JSON import/export directly offline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeepSyncMode {
    /// Import/export Google Keep Takeout JSON files (works for all accounts, offline).
    #[default]
    TakeoutJson,
    /// Official Google Keep API v1 (requires Workspace Enterprise + OAuth token).
    WorkspaceApi,
}

impl KeepSyncMode {
    pub fn label(self) -> &'static str {
        match self {
            KeepSyncMode::TakeoutJson => "Takeout JSON (All Accounts)",
            KeepSyncMode::WorkspaceApi => "Keep API v1 (Workspace)",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            KeepSyncMode::TakeoutJson => KeepSyncMode::WorkspaceApi,
            KeepSyncMode::WorkspaceApi => KeepSyncMode::TakeoutJson,
        }
    }
}

/// Metadata for a calendar returned by Google Calendar `calendarList`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleCalendarInfo {
    pub id: String,
    pub summary: String,
    pub primary: bool,
}

/// Persistent configuration stored under `AppSettings::plugin_configs["core.google_sync"]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GoogleSyncConfig {
    /// Enable Google Calendar synchronization.
    pub calendar_enabled: bool,
    /// Enable Google Keep synchronization for Quick Notes.
    pub keep_enabled: bool,
    /// Google Calendar ID to sync with (default `"primary"`).
    pub calendar_id: String,
    /// Display name of the selected calendar.
    pub calendar_name: String,
    /// Whether to automatically poll/sync on an interval while open.
    pub auto_sync: bool,
    /// Auto-sync interval in minutes (minimum 1).
    pub auto_sync_interval_mins: u32,
    /// Conflict resolution strategy.
    pub conflict_strategy: ConflictStrategy,
    /// Google Keep backend mode.
    pub keep_mode: KeepSyncMode,
    /// Folder in vault for Quick Notes (default `"Quick Notes"`).
    pub quick_notes_folder: String,
    /// Optional path to a Google Takeout Keep folder or JSON file.
    pub takeout_path: String,
    /// Optional path for `.ics` calendar import/export.
    pub ics_path: String,
    /// OAuth 2.0 Client ID (Desktop app credential from Google Cloud Console).
    pub client_id: String,
    /// OAuth 2.0 Client Secret.
    pub client_secret: String,
    /// OAuth 2.0 Access Token (Bearer).
    pub access_token: String,
    /// OAuth 2.0 Refresh Token.
    pub refresh_token: String,
    /// Incremental Google Calendar `nextSyncToken` from last successful sync.
    pub calendar_sync_token: Option<String>,
    /// Last successful Google Calendar sync RFC3339 timestamp.
    pub last_calendar_sync: Option<String>,
    /// Last successful Google Keep sync RFC3339 timestamp.
    pub last_keep_sync: Option<String>,
    /// Recent sync activity log lines (newest first, capped at 25).
    pub sync_log: Vec<String>,
}

impl Default for GoogleSyncConfig {
    fn default() -> Self {
        Self {
            calendar_enabled: true,
            keep_enabled: true,
            calendar_id: "primary".into(),
            calendar_name: "Primary".into(),
            auto_sync: false,
            auto_sync_interval_mins: 15,
            conflict_strategy: ConflictStrategy::LastWriteWins,
            keep_mode: KeepSyncMode::TakeoutJson,
            quick_notes_folder: "Quick Notes".into(),
            takeout_path: String::new(),
            ics_path: String::new(),
            client_id: String::new(),
            client_secret: String::new(),
            access_token: String::new(),
            refresh_token: String::new(),
            calendar_sync_token: None,
            last_calendar_sync: None,
            last_keep_sync: None,
            sync_log: Vec::new(),
        }
    }
}

impl GoogleSyncConfig {
    /// Returns `true` if a non-empty OAuth2 access token is configured.
    pub fn has_access_token(&self) -> bool {
        !self.access_token.trim().is_empty()
    }

    /// Returns `true` if OAuth2 client ID and refresh token are configured.
    pub fn can_refresh_token(&self) -> bool {
        !self.client_id.trim().is_empty() && !self.refresh_token.trim().is_empty()
    }

    /// Appends a timestamped entry to the sync log (newest first, max 25).
    pub fn push_log(&mut self, msg: impl Into<String>) {
        let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        self.sync_log.insert(0, format!("[{ts}] {}", msg.into()));
        self.sync_log.truncate(25);
    }
}

/// Summary returned after running a Calendar or Keep sync operation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncSummary {
    pub created_local: usize,
    pub updated_local: usize,
    pub created_remote: usize,
    pub updated_remote: usize,
    pub deleted_local: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

impl SyncSummary {
    pub fn total_changes(&self) -> usize {
        self.created_local
            + self.updated_local
            + self.created_remote
            + self.updated_remote
            + self.deleted_local
    }

    pub fn format_short(&self, label: &str) -> String {
        format!(
            "{label}: +{} local, ~{} local, +{} remote, ~{} remote, -{} local ({} unchanged)",
            self.created_local,
            self.updated_local,
            self.created_remote,
            self.updated_remote,
            self.deleted_local,
            self.skipped
        )
    }
}
