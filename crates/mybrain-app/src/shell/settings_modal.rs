//! Settings modal dialog with General settings and dedicated Plugin Manager (Rune).

use mybrain_core::events_bus::AppEvent;
use mybrain_core::settings::{ColorDef, DEFAULT_UI_SCALE, default_color_palette};
use rune::{
    AlignContent, Color, Cursor, El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text,
    text_input,
};
use rune_kit::{Checkbox, Slider, Switch};

use crate::shell::app_shell::{UI_SCALE_MAX, UI_SCALE_MIN, sanitize_ui_scale};
use crate::shell::AppShell;
use crate::theme::{self, ThemeKind, Tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Plugins,
}

pub struct SettingsModalState {
    pub active_tab: SettingsTab,
    pub new_color_hex: TextEdit,
    pub new_color_label: TextEdit,
    pub daily_folder_edit: TextEdit,
    pub events_folder_edit: TextEdit,
    /// Preview scale shown while dragging the slider so `cx.zoom` never shifts mid-drag.
    pub pending_ui_scale: Option<f32>,
}

impl Default for SettingsModalState {
    fn default() -> Self {
        Self {
            active_tab: SettingsTab::General,
            new_color_hex: TextEdit::new("#2d9cdb"),
            new_color_label: TextEdit::new(""),
            daily_folder_edit: TextEdit::new("Daily"),
            events_folder_edit: TextEdit::new("Events"),
            pending_ui_scale: None,
        }
    }
}

impl SettingsModalState {
    pub fn sync_from_settings(&mut self, settings: &mybrain_core::settings::AppSettings) {
        self.daily_folder_edit = TextEdit::new(settings.daily_folder.clone());
        self.events_folder_edit = TextEdit::new(settings.events_folder.clone());
        self.pending_ui_scale = None;
    }
}

pub fn view_settings_modal(
    shell: &AppShell,
    t: &Tokens,
    win_w: f32,
    win_h: f32,
    insets: [f32; 4],
    effective_zoom: f32,
    requested_zoom: f32,
) -> Option<El> {
    if !shell.show_settings_dialog {
        return None;
    }

    let [sa_top, sa_right, sa_bottom, sa_left] = insets;
    let narrow = win_w < 540.0;
    let pad = if narrow { 12.0 } else { 18.0 };
    let gap = if narrow { 8.0 } else { 12.0 };
    let avail_h = (win_h - sa_top - sa_bottom - 20.0).max(160.0);
    let card_max_h = avail_h.min(620.0);
    let scroll_max_h = (card_max_h - pad * 2.0 - 68.0 - gap * 3.0).max(80.0);

    let kit = t.to_kit();

    let header = row()
        .key("settings-header")
        .w_full()
        .center_y()
        .shrink_by(0.0)
        .child(
            text(if narrow {
                "Preferences"
            } else {
                "Preferences & Plugins"
            })
            .font(theme::ts_heading())
            .color(t.text)
            .grow(1.0)
            .truncate(),
        )
        .child(
            theme::icon_button(t, &theme::ICON_CLOSE, 14.0, 28.0, t.text_dim, "Close")
                .key("settings-close-btn")
                .on_press(|s: &mut AppShell| {
                    s.show_settings_dialog = false;
                    s.settings_modal_state.pending_ui_scale = None;
                }),
        );

    let tab_btn = |key: &'static str, label: &'static str, tab: SettingsTab| {
        let active = shell.settings_modal_state.active_tab == tab;
        row()
            .key(key)
            .grow(1.0)
            .min_w(0.0)
            .px(if narrow { 8.0 } else { 14.0 })
            .h(28.0)
            .center()
            .radius(t.radius_sm)
            .fill(if active { t.card } else { Color::TRANSPARENT })
            .border(
                if active { 1.0 } else { 0.0 },
                if active {
                    t.card_border
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover(if active { t.card } else { t.hover })
            .cursor(Cursor::Pointer)
            .child(
                text(label)
                    .font(TextStyle::new(
                        if narrow { 12.0 } else { 12.5 },
                        if active { 600.0 } else { 450.0 },
                    ))
                    .color(if active { t.text } else { t.text_dim })
                    .truncate(),
            )
            .on_press(move |s: &mut AppShell| {
                s.settings_modal_state.active_tab = tab;
            })
    };

    let tabs = row()
        .w_full()
        .padding(3.0)
        .gap(4.0)
        .shrink_by(0.0)
        .radius(t.radius)
        .fill(t.field)
        .child(tab_btn(
            "settings-tab-general",
            if narrow {
                "General"
            } else {
                "General & Appearance"
            },
            SettingsTab::General,
        ))
        .child(tab_btn(
            "settings-tab-plugins",
            if narrow {
                "Plugins"
            } else {
                "Plugins & Modules"
            },
            SettingsTab::Plugins,
        ));

    let body = match shell.settings_modal_state.active_tab {
        SettingsTab::General => {
            view_general_tab(shell, t, &kit, narrow, effective_zoom, requested_zoom)
        }
        SettingsTab::Plugins => view_plugins_tab(shell, t, &kit, narrow),
    };

    let scroll = col()
        .key("settings-scroll")
        .w_full()
        .max_h(scroll_max_h)
        .min_h(0.0)
        .gap(10.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body);

    let card = col()
        .key("settings-modal")
        .w(590.0)
        .max_w_full()
        .max_h(card_max_h)
        .min_h(0.0)
        .padding(pad)
        .gap(gap)
        .radius(t.radius_lg)
        .fill(t.card)
        .border(1.0, t.card_border)
        .shadow(12.0, 32.0, t.shadow)
        .role("dialog")
        .modal(true, |s: &mut AppShell| {
            s.show_settings_dialog = false;
            s.settings_modal_state.pending_ui_scale = None;
        })
        .child(header)
        .child(tabs)
        .child(theme::hairline_h(t).shrink_by(0.0))
        .child(scroll);

    Some(
        el().key("settings-modal-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .pt(sa_top + 10.0)
            .pb(sa_bottom + 10.0)
            .pl(sa_left + 10.0)
            .pr(sa_right + 10.0)
            .fill(theme::rgba(0, 0, 0, 145))
            .center()
            .child(card),
    )
}

fn card(t: &Tokens, narrow: bool) -> El {
    col()
        .w_full()
        .padding(if narrow { 10.0 } else { 12.0 })
        .gap(if narrow { 8.0 } else { 10.0 })
        .shrink_by(0.0)
        .radius(t.radius)
        .fill(t.dock)
        .border(1.0, t.card_border)
}

fn commit_ui_scale(s: &mut AppShell, scale: f32) {
    let stepped = (sanitize_ui_scale(scale) * 20.0).round() / 20.0;
    s.settings.ui_scale = stepped.clamp(UI_SCALE_MIN, UI_SCALE_MAX);
    s.settings_modal_state.pending_ui_scale = None;
    let _ = s.settings.save_to_file(&s.settings_path);
}

fn slider_row(
    t: &Tokens,
    narrow: bool,
    label: &'static str,
    value_text: String,
    slider: El,
) -> El {
    if narrow {
        col()
            .w_full()
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .child(text(label).font(theme::ts_body()).color(t.text).grow(1.0))
                    .child(
                        text(value_text)
                            .font(theme::ts_mono(11.5))
                            .color(t.text_dim),
                    ),
            )
            .child(el().w_full().min_w(0.0).child(slider))
    } else {
        row()
            .w_full()
            .gap(12.0)
            .center_y()
            .child(text(label).font(theme::ts_body()).color(t.text).w(120.0))
            .child(el().grow(1.0).min_w(0.0).child(slider))
            .child(
                text(value_text)
                    .font(theme::ts_mono(11.5))
                    .color(t.text_dim)
                    .w(44.0),
            )
    }
}

fn view_general_tab(
    shell: &AppShell,
    t: &Tokens,
    kit: &rune_kit::Kit,
    narrow: bool,
    effective_zoom: f32,
    requested_zoom: f32,
) -> El {
    // 1. Appearance & Theme
    let mut theme_chips = row()
        .w_full()
        .gap(6.0)
        .flex_wrap()
        .align_content(AlignContent::Start);
    for kind in ThemeKind::ALL {
        let active = shell.theme_kind == kind;
        theme_chips = theme_chips.child(
            row()
                .key(format!("theme-chip-{kind}"))
                .px(10.0)
                .h(26.0)
                .center()
                .radius(t.radius_sm)
                .fill(if active { t.accent_soft } else { t.field })
                .border(1.0, if active { t.accent } else { t.field_border })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .child(
                    text(kind.label())
                        .font(TextStyle::new(11.5, if active { 600.0 } else { 450.0 }))
                        .color(if active { t.accent_text } else { t.text }),
                )
                .on_press(move |s: &mut AppShell, tx: &mut Tx| {
                    s.theme_kind = kind;
                    s.settings.theme = kind.to_string();
                    let _ = s.settings.save_to_file(&s.settings_path);
                    tx.set_color_scheme(if kind.is_dark() {
                        rune::ColorScheme::Dark
                    } else {
                        rune::ColorScheme::Light
                    });
                }),
        );
    }

    let displayed_scale = sanitize_ui_scale(
        shell
            .settings_modal_state
            .pending_ui_scale
            .unwrap_or(shell.settings.ui_scale),
    );
    let scale_span = UI_SCALE_MAX - UI_SCALE_MIN;
    let scale_norm = ((displayed_scale - UI_SCALE_MIN) / scale_span).clamp(0.0, 1.0);
    let font_norm = ((shell.settings.editor_font_size - 11.0) / (22.0 - 11.0)).clamp(0.0, 1.0);
    let delay_norm = ((shell.settings.autosave_delay_secs - 0.5) / (10.0 - 0.5)).clamp(0.0, 1.0);

    let scale_slider = Slider::new("ui-scale", scale_norm)
        .fill()
        .on_change(move |s: &mut AppShell, v: f32, done: bool| {
            let scaled = UI_SCALE_MIN + v * scale_span;
            let stepped = (sanitize_ui_scale(scaled) * 20.0).round() / 20.0;
            if done {
                commit_ui_scale(s, stepped);
            } else {
                // Defer `cx.zoom(...)` until drag completes so the slider never shifts mid-drag.
                s.settings_modal_state.pending_ui_scale = Some(stepped);
            }
        })
        .build(kit)
        .label("UI Scaling");

    let step_btn = |key: &'static str, lbl: &'static str, delta: f32| {
        row()
            .key(key)
            .size(26.0, 26.0)
            .center()
            .shrink_by(0.0)
            .radius(t.radius_sm)
            .fill(t.field)
            .border(1.0, t.field_border)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(lbl)
            .child(text(lbl).font(TextStyle::new(13.0, 600.0)).color(t.text))
            .on_press(move |s: &mut AppShell| {
                commit_ui_scale(s, s.settings.ui_scale + delta);
            })
    };

    let scale_controls = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(step_btn("ui-scale-dec", "−", -0.05))
        .child(el().grow(1.0).min_w(0.0).child(scale_slider))
        .child(step_btn("ui-scale-inc", "+", 0.05));

    let scale_capped = requested_zoom > effective_zoom + 0.01;
    let scale_block = col()
        .w_full()
        .gap(5.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text("UI Scaling").font(theme::ts_body()).color(t.text).grow(1.0))
                .child(
                    text(format!("{:.0}%", displayed_scale * 100.0))
                        .font(theme::ts_mono(11.5))
                        .color(t.text_dim),
                )
                .child(
                    theme::secondary_button(t, "Reset")
                        .key("ui-scale-reset")
                        .h(22.0)
                        .px(8.0)
                        .on_press(|s: &mut AppShell| {
                            commit_ui_scale(s, DEFAULT_UI_SCALE);
                        }),
                ),
        )
        .child(scale_controls)
        .children(scale_capped.then(|| {
            text(format!(
                "Capped at {:.0}% total zoom to keep this screen usable.",
                effective_zoom * 100.0
            ))
            .font(theme::ts_small())
            .color(t.warning)
            .wrap()
        }));

    let appearance_card = card(t, narrow)
        .key("settings-card-appearance")
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("Color Theme").font(theme::ts_body()).color(t.text))
                .child(theme_chips),
        )
        .child(theme::hairline_h(t))
        .child(scale_block);

    // 2. Typography
    let fonts = ["System", "DejaVu Sans", "Noto Sans", "Unifont"];
    let mut font_chips = row()
        .w_full()
        .gap(6.0)
        .flex_wrap()
        .align_content(AlignContent::Start);
    for fam in fonts {
        let active = shell.settings.font_family == fam;
        font_chips = font_chips.child(
            row()
                .key(format!("font-chip-{fam}"))
                .px(10.0)
                .h(24.0)
                .center()
                .radius(t.radius_sm)
                .fill(if active { t.accent_soft } else { t.field })
                .border(1.0, if active { t.accent } else { t.field_border })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .child(
                    text(fam)
                        .font(TextStyle::new(11.5, if active { 600.0 } else { 450.0 }))
                        .color(if active { t.accent_text } else { t.text }),
                )
                .on_press(move |s: &mut AppShell, tx: &mut Tx| {
                    s.settings.font_family = fam.to_string();
                    let sans = if fam == "System" {
                        "Inter".to_string()
                    } else {
                        format!("\"{fam}\", Inter")
                    };
                    tx.set_font_families(sans, "ui-monospace".to_string());
                    let _ = s.settings.save_to_file(&s.settings_path);
                }),
        );
    }

    let typography_card = card(t, narrow)
        .key("settings-card-typography")
        .child(slider_row(
            t,
            narrow,
            "Editor Font Size",
            format!("{:.0} px", shell.settings.editor_font_size),
            Slider::new("editor-font-size", font_norm)
                .fill()
                .on_change(|s: &mut AppShell, v: f32, _done: bool| {
                    s.settings.editor_font_size = (11.0 + v * 11.0).round().clamp(11.0, 22.0);
                    let _ = s.settings.save_to_file(&s.settings_path);
                })
                .build(kit)
                .label("Editor Font Size"),
        ))
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("Font Family").font(theme::ts_body()).color(t.text))
                .child(font_chips),
        );

    // 3. Saving
    let saving_card = card(t, narrow)
        .key("settings-card-saving")
        .child(
            Checkbox::new(shell.settings.autosave_enabled)
                .label("Auto-save notes while editing")
                .on_toggle(|s: &mut AppShell| {
                    s.settings.autosave_enabled = !s.settings.autosave_enabled;
                    let _ = s.settings.save_to_file(&s.settings_path);
                })
                .build(kit),
        )
        .child(slider_row(
            t,
            narrow,
            "Auto-save delay",
            format!("{:.1} s", shell.settings.autosave_delay_secs),
            Slider::new("autosave-delay", delay_norm)
                .fill()
                .on_change(|s: &mut AppShell, v: f32, _done: bool| {
                    let d = 0.5 + v * 9.5;
                    s.settings.autosave_delay_secs = (d * 2.0).round() / 2.0;
                    let _ = s.settings.save_to_file(&s.settings_path);
                })
                .build(kit)
                .label("Auto-save delay"),
        ));

    // 4. Favorite Colors Palette
    let mut palette_row = row()
        .w_full()
        .gap(6.0)
        .flex_wrap()
        .align_content(AlignContent::Start);
    for (idx, cdef) in shell.settings.effective_color_palette().iter().enumerate() {
        let swatch = theme::parse_hex_color(&cdef.hex).unwrap_or(t.text_dim);
        palette_row = palette_row.child(
            row()
                .key(format!("pal-{idx}"))
                .px(6.0)
                .h(24.0)
                .gap(5.0)
                .center_y()
                .radius(12.0)
                .fill(t.field)
                .border(1.0, t.field_border)
                .child(el().size(10.0, 10.0).radius(5.0).fill(swatch))
                .child(text(cdef.label.clone()).font(theme::ts_small()).color(t.text))
                .child(
                    text("×")
                        .font(theme::ts_small())
                        .color(t.text_faint)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppShell| {
                            if idx < s.settings.color_palette.len()
                                && s.settings.color_palette.len() > 1
                            {
                                s.settings.color_palette.remove(idx);
                                let _ = s.settings.save_to_file(&s.settings_path);
                            }
                        }),
                ),
        );
    }

    let hex_input = el()
        .w(if narrow { 92.0 } else { 96.0 })
        .h(28.0)
        .px(8.0)
        .center_y()
        .radius(t.radius_sm)
        .fill(t.field)
        .border(1.0, t.field_border)
        .child(
            text_input(&shell.settings_modal_state.new_color_hex, theme::ts_mono(11.5))
                .key("new-color-hex")
                .single_line()
                .w_full()
                .color(t.text)
                .placeholder("#2d9cdb", t.text_faint)
                .label("Hex color")
                .on_edit(|s: &mut AppShell| &mut s.settings_modal_state.new_color_hex),
        );

    let label_input = el()
        .grow(1.0)
        .min_w(0.0)
        .h(28.0)
        .px(8.0)
        .center_y()
        .radius(t.radius_sm)
        .fill(t.field)
        .border(1.0, t.field_border)
        .child(
            text_input(&shell.settings_modal_state.new_color_label, theme::ts_body())
                .key("new-color-label")
                .single_line()
                .w_full()
                .color(t.text)
                .placeholder("Label (e.g. Ocean)", t.text_faint)
                .label("Color label")
                .on_edit(|s: &mut AppShell| &mut s.settings_modal_state.new_color_label),
        );

    let add_btn = theme::primary_button(t, "Add").on_press(|s: &mut AppShell| {
        let hex = s.settings_modal_state.new_color_hex.text.trim().to_string();
        if theme::parse_hex_color(&hex).is_some() {
            let lbl = s.settings_modal_state.new_color_label.text.trim().to_string();
            let label = if lbl.is_empty() { hex.clone() } else { lbl };
            let name = label.to_lowercase().replace(' ', "_");
            s.settings.color_palette.push(ColorDef { name, label, hex });
            s.settings_modal_state.new_color_label.text.clear();
            let _ = s.settings.save_to_file(&s.settings_path);
        }
    });

    let reset_palette_btn = theme::secondary_button(t, "Reset").on_press(|s: &mut AppShell| {
        s.settings.color_palette = default_color_palette();
        let _ = s.settings.save_to_file(&s.settings_path);
    });

    let add_color_row = if narrow {
        col()
            .w_full()
            .gap(6.0)
            .child(row().w_full().gap(6.0).child(hex_input).child(label_input))
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(6.0)
                    .child(reset_palette_btn)
                    .child(add_btn),
            )
    } else {
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(hex_input)
            .child(label_input)
            .child(add_btn)
            .child(reset_palette_btn)
    };

    let palette_card = card(t, narrow)
        .key("settings-card-palette").child(palette_row).child(add_color_row);

    // 5. Folders
    let folder_row = |label: &'static str, input: El| {
        if narrow {
            col()
                .w_full()
                .gap(4.0)
                .child(text(label).font(theme::ts_body()).color(t.text))
                .child(el().w_full().child(input))
        } else {
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(text(label).font(theme::ts_body()).color(t.text).w(140.0))
                .child(el().grow(1.0).min_w(0.0).child(input))
        }
    };

    let daily_input = el()
        .w_full()
        .h(28.0)
        .px(8.0)
        .center_y()
        .radius(t.radius_sm)
        .fill(t.field)
        .border(1.0, t.field_border)
        .child(
            text_input(
                &shell.settings_modal_state.daily_folder_edit,
                theme::ts_mono(12.0),
            )
            .key("settings-daily-folder")
            .single_line()
            .w_full()
            .color(t.text)
            .label("Daily folder")
            .on_edit(|s: &mut AppShell| &mut s.settings_modal_state.daily_folder_edit),
        );

    let events_input = el()
        .w_full()
        .h(28.0)
        .px(8.0)
        .center_y()
        .radius(t.radius_sm)
        .fill(t.field)
        .border(1.0, t.field_border)
        .child(
            text_input(
                &shell.settings_modal_state.events_folder_edit,
                theme::ts_mono(12.0),
            )
            .key("settings-events-folder")
            .single_line()
            .w_full()
            .color(t.text)
            .label("Events folder")
            .on_edit(|s: &mut AppShell| &mut s.settings_modal_state.events_folder_edit),
        );

    let folders_card = card(t, narrow)
        .key("settings-card-folders")
        .child(folder_row("Daily Notes Folder", daily_input))
        .child(folder_row("Events Folder", events_input))
        .child(
            row().w_full().justify_end().child(
                theme::secondary_button(t, "Apply Folders").on_press(|s: &mut AppShell| {
                    let daily = s.settings_modal_state.daily_folder_edit.text.trim().to_string();
                    let events = s.settings_modal_state.events_folder_edit.text.trim().to_string();
                    if !daily.is_empty() {
                        s.settings.daily_folder = daily;
                    }
                    if !events.is_empty() {
                        s.settings.events_folder = events;
                    }
                    s.event_bus.emit(AppEvent::SaveSettings);
                    s.process_events();
                    s.set_status("Updated vault folders");
                }),
            ),
        );

    col()
        .w_full()
        .gap(10.0)
        .child(theme::section_label(t, "Appearance"))
        .child(appearance_card)
        .child(theme::section_label(t, "Typography"))
        .child(typography_card)
        .child(theme::section_label(t, "Saving"))
        .child(saving_card)
        .child(theme::section_label(t, "Favorite Colors Palette"))
        .child(palette_card)
        .child(theme::section_label(t, "Vault Folders"))
        .child(folders_card)
}

fn view_plugins_tab(shell: &AppShell, t: &Tokens, kit: &rune_kit::Kit, narrow: bool) -> El {
    let mut list = col().w_full().gap(8.0);
    for info in shell.modules.modules_info() {
        let module_id = info.id;
        let next_enabled = !info.enabled;
        let custom_settings = shell.modules.view_settings_for(module_id, shell, t);
        let title_row = row()
            .w_full()
            .gap(6.0)
            .flex_wrap()
            .align_content(AlignContent::Start)
            .center_y()
            .child(
                text(info.name)
                    .font(theme::ts_body_bold())
                    .color(t.text),
            )
            .child(theme::pill(
                t,
                info.view_type.badge(),
                t.field,
                t.text_dim,
            ))
            .child(
                text(format!("{} · v{}", info.id, info.version))
                    .font(theme::ts_mono(10.5))
                    .color(t.text_faint),
            );
        list = list.child(
            card(t, narrow)
                .key(format!("plugin-row-{module_id}"))
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(3.0)
                                .child(title_row)
                                .child(
                                    text(info.description)
                                        .font(theme::ts_small())
                                        .color(t.text_dim)
                                        .wrap(),
                                ),
                        )
                        .child(
                            Switch::new(info.enabled)
                                .label(format!("Enable {}", info.name))
                                .on_toggle(move |s: &mut AppShell| {
                                    s.toggle_module_enabled(module_id, next_enabled);
                                })
                                .build(kit),
                        ),
                )
                .children(custom_settings),
        );
    }
    list
}
