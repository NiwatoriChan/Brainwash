//! Reference custom module template demonstrating the full standard Brainwash Module API.
//!
//! This module is intentionally **not** registered on the default ribbon at startup so the
//! workspace stays uncluttered, but it is compiled and tested end-to-end against `AppShell`
//! and headless `rune::Runtime`.
//!
//! To enable it, add this single line in `modules/custom/mod.rs`:
//! ```ignore
//! registry.register(template::ScratchpadModule::new(), settings);
//! ```

use std::any::Any;

use mybrain_core::events_bus::AppEvent;
use mybrain_core::settings::AppSettings;
use rune::{El, Icon, ScrollSpec, TextEdit, col, el, row, text, text_input};
use serde::{Deserialize, Serialize};

use crate::modules::sdk::{
    self, AppShell, FileHandler, Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest,
    ModuleShortcut, ModuleViewType, RibbonButton, RibbonSlot, Tokens, theme,
};

pub const ID: &str = "custom.scratchpad";

pub static ICON_SCRATCHPAD: Icon = Icon {
    name: "bw-custom-scratchpad",
    view: 16.0,
    body: r#"<rect x="2.5" y="2.5" width="11" height="11" rx="2" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M5 6.2H11M5 9.2H9.2" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/>"#,
};

const FILE_HANDLERS: &[FileHandler] = &[FileHandler {
    extensions: &[".scratch"],
    badge: "scratch",
    icon: ModuleIcon::Svg(&ICON_SCRATCHPAD),
    create_label: Some("New scratchpad"),
    header_create_command: None,
    header_create_tooltip: None,
}];

/// Example typed module configuration persisted in `AppSettings::plugin_configs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScratchpadConfig {
    pub default_header: String,
    pub show_poll_counter: bool,
}

impl Default for ScratchpadConfig {
    fn default() -> Self {
        Self {
            default_header: "Scratchpad".into(),
            show_poll_counter: true,
        }
    }
}

/// Complete example custom module covering every hook in [`Module`].
pub struct ScratchpadModule {
    pub buffer: TextEdit,
    pub active_path: Option<String>,
    pub show_help_modal: bool,
    pub poll_ticks: u64,
    pub config: ScratchpadConfig,
}

impl Default for ScratchpadModule {
    fn default() -> Self {
        Self::new()
    }
}

impl ScratchpadModule {
    pub fn new() -> Self {
        Self {
            buffer: TextEdit::new(""),
            active_path: None,
            show_help_modal: false,
            poll_ticks: 0,
            config: ScratchpadConfig::default(),
        }
    }

    pub fn load_config(&mut self, settings: &AppSettings) {
        if let Some(val) = settings.plugin_configs.get(ID) {
            if let Ok(parsed) = serde_json::from_value::<ScratchpadConfig>(val.clone()) {
                self.config = parsed;
            }
        }
    }

    pub fn save_buffer(&mut self, ctx: &mut ModuleContext) {
        let rel = self
            .active_path
            .clone()
            .unwrap_or_else(|| "Quick.scratch".to_string());
        let path = ctx.vault.root().join(&rel);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::write(&path, self.buffer.text.as_bytes()).is_ok() {
            self.active_path = Some(rel.clone());
            ctx.toast(format!("Saved scratchpad: {rel}"));
        }
    }
}

impl Module for ScratchpadModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Scratchpad (Template)",
            version: "0.1.0",
            description: "Reference custom module showing the full standard Module SDK.",
            view_type: ModuleViewType::MainWorkspace,
            ribbon_button: Some(RibbonButton {
                icon: ModuleIcon::Svg(&ICON_SCRATCHPAD),
                tooltip: "Scratchpad (Ctrl+Shift+K)",
                slot: RibbonSlot::Top,
                view_type: ModuleViewType::MainWorkspace,
                priority: 95,
            }),
            file_handlers: FILE_HANDLERS,
            default_enabled: true,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn on_enable(&mut self, ctx: &mut ModuleContext) {
        if let Some(cfg) = ctx.config::<ScratchpadConfig>(ID) {
            self.config = cfg;
        }
    }

    fn on_disable(&mut self, ctx: &mut ModuleContext) {
        ctx.set_config(ID, &self.config);
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        vec![
            ModuleCommand {
                id: "open".into(),
                title: "Open Scratchpad".into(),
                shortcut: Some("Ctrl+Shift+K".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "help".into(),
                title: "Scratchpad Help Overlay".into(),
                shortcut: None,
                module_id: ID,
            },
        ]
    }

    fn shortcuts(&self) -> Vec<ModuleShortcut> {
        vec![ModuleShortcut::cmd_shift('k', "open")]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "open" => ctx.activate_module(ID),
            "help" => self.show_help_modal = !self.show_help_modal,
            _ => {}
        }
    }

    fn on_event(&mut self, event: &AppEvent, ctx: &mut ModuleContext) {
        if matches!(event, AppEvent::VaultReloaded) {
            if let Some(cfg) = ctx.config::<ScratchpadConfig>(ID) {
                self.config = cfg;
            }
        }
    }

    fn on_poll(&mut self, _t: f32, is_active: bool, _ctx: &mut ModuleContext) -> bool {
        if is_active {
            self.poll_ticks = self.poll_ticks.saturating_add(1);
            false
        } else {
            false
        }
    }

    fn dismiss_overlay(&mut self) -> bool {
        if self.show_help_modal {
            self.show_help_modal = false;
            true
        } else {
            false
        }
    }

    fn open_file(&mut self, rel_path: &str, ctx: &mut ModuleContext) -> bool {
        let path = ctx.vault.root().join(rel_path);
        match std::fs::read_to_string(path) {
            Ok(content) => {
                self.active_path = Some(rel_path.to_string());
                self.buffer = TextEdit::new(content);
                ctx.activate_module(ID);
                true
            }
            Err(_) => false,
        }
    }

    fn create_file_in_folder(&mut self, folder: Option<&str>, ctx: &mut ModuleContext) {
        let rel = match folder {
            Some(f) if !f.is_empty() => format!("{f}/Untitled.scratch"),
            _ => "Untitled.scratch".to_string(),
        };
        let path = ctx.vault.root().join(&rel);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&path, format!("# {}\n", self.config.default_header));
        let _ = self.open_file(&rel, ctx);
    }

    fn active_file(&self) -> Option<&str> {
        self.active_path.as_deref()
    }

    fn view_main(&self, _shell: &AppShell, t: &Tokens) -> Option<El> {
        let header = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(self.config.default_header.clone())
                    .font(theme::ts_heading())
                    .color(t.text)
                    .grow(1.0),
            )
            .children(self.config.show_poll_counter.then(|| {
                theme::pill(
                    t,
                    format!("ticks: {}", self.poll_ticks),
                    t.field,
                    t.text_dim,
                )
            }))
            .child(
                theme::secondary_button(t, "Help")
                    .key("scratchpad-help-btn")
                    .on_press(sdk::on_module::<Self>(|m| {
                        m.show_help_modal = true;
                    })),
            )
            .child(
                theme::primary_button(t, "Save").on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                    m.save_buffer(ctx);
                })),
            );

        let editor = el()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(12.0)
            .radius(t.radius)
            .fill(t.card)
            .border(1.0, t.card_border)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(
                text_input(&self.buffer, theme::ts_body())
                    .key("scratchpad-input")
                    .return_inserts_newline(true)
                    .w_full()
                    .color(t.text)
                    .placeholder("Write temporary notes here…", t.text_faint)
                    .label("Scratchpad input")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.buffer)),
            );

        Some(
            col()
                .key("scratchpad-root")
                .w_full()
                .h_full()
                .min_h(0.0)
                .padding(20.0)
                .gap(12.0)
                .child(header)
                .child(editor),
        )
    }

    fn view_overlays(&self, _shell: &AppShell, t: &Tokens, overlays: &mut Vec<El>) {
        if !self.show_help_modal {
            return;
        }
        let body = col()
            .w_full()
            .gap(10.0)
            .child(
                text("Scratchpad Help")
                    .font(theme::ts_heading())
                    .color(t.text),
            )
            .child(
                text("Press Escape to dismiss this modal, or Ctrl+Shift+K to jump here from anywhere.")
                    .font(theme::ts_body())
                    .color(t.text_dim)
                    .wrap(),
            )
            .child(
                row().w_full().justify_end().child(
                    theme::primary_button(t, "Close").on_press(sdk::on_module::<Self>(|m| {
                        m.show_help_modal = false;
                    })),
                ),
            );
        overlays.push(theme::modal_overlay(
            "scratchpad-help-modal",
            380.0,
            t,
            body,
            sdk::on_module::<Self>(|m| m.show_help_modal = false),
        ));
    }

    fn view_settings(&self, _shell: &AppShell, t: &Tokens) -> Option<El> {
        let label = if self.config.show_poll_counter {
            "Hide poll counter"
        } else {
            "Show poll counter"
        };
        Some(
            row()
                .key("scratchpad-settings")
                .w_full()
                .pt(6.0)
                .gap(8.0)
                .center_y()
                .child(
                    text("Template settings:")
                        .font(theme::ts_small())
                        .color(t.text_faint),
                )
                .child(
                    theme::secondary_button(t, label)
                        .h(24.0)
                        .on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                            m.config.show_poll_counter = !m.config.show_poll_counter;
                            ctx.set_config(ID, &m.config);
                        })),
                ),
        )
    }
}
