//! Declarative Rune layout for `AppShell` (top bar, panels, workspace, status bar, overlays).

use std::sync::atomic::Ordering;

use rune::{Color, Cursor, Cx, Drag, El, Phase, TextStyle, Tx, col, el, icon, row, text};

use crate::modules::ModuleViewType;
use crate::shell::app_shell::AppShell;
use crate::shell::{command_palette, dialogs, ribbon, settings_modal, vault_switcher};
use crate::theme::{self, Tokens};

/// Viewport width threshold below which the shell switches to compact/mobile layout.
pub const COMPACT_BREAKPOINT: f32 = 760.0;

/// Base UI zoom applied on Android so desktop-authored controls and prose feel native to phones.
const ANDROID_BASE_ZOOM: f32 = 1.25;

/// Minimum allowed user UI scale factor.
pub const UI_SCALE_MIN: f32 = 0.80;
/// Maximum allowed user UI scale factor.
pub const UI_SCALE_MAX: f32 = 1.50;
/// Minimum logical viewport dimensions kept usable under zoom.
const MIN_LOGICAL_WIDTH: f32 = 280.0;
const MIN_LOGICAL_HEIGHT: f32 = 420.0;

pub fn sanitize_ui_scale(raw: f32) -> f32 {
    if raw.is_finite() {
        raw.clamp(UI_SCALE_MIN, UI_SCALE_MAX)
    } else {
        1.0
    }
}

pub fn max_safe_zoom_for_viewport(raw_w: f32, raw_h: f32) -> f32 {
    let abs_max = if cfg!(target_os = "android") {
        UI_SCALE_MAX * ANDROID_BASE_ZOOM
    } else {
        UI_SCALE_MAX
    };
    if raw_w <= 1.0 || raw_h <= 1.0 {
        return abs_max;
    }
    (raw_w / MIN_LOGICAL_WIDTH)
        .min(raw_h / MIN_LOGICAL_HEIGHT)
        .clamp(UI_SCALE_MIN, abs_max)
}

impl AppShell {
    pub fn view(&self, cx: &mut Cx<Self>) -> El {
        let prev_zoom = f32::from_bits(self.applied_zoom.load(Ordering::Relaxed));
        let prev_zoom = if prev_zoom.is_finite() && prev_zoom > 0.05 {
            prev_zoom
        } else {
            1.0
        };
        let (prev_win_w, prev_win_h) = cx.window_size();
        let raw_w = prev_win_w * prev_zoom;
        let raw_h = prev_win_h * prev_zoom;

        let user_scale = sanitize_ui_scale(self.settings.ui_scale);
        let requested_zoom = if cfg!(target_os = "android") {
            user_scale * ANDROID_BASE_ZOOM
        } else {
            user_scale
        };
        let max_safe_zoom = max_safe_zoom_for_viewport(raw_w, raw_h);
        let effective_zoom = requested_zoom.clamp(UI_SCALE_MIN, max_safe_zoom);
        self.applied_zoom
            .store(effective_zoom.to_bits(), Ordering::Relaxed);
        cx.zoom(effective_zoom);

        let t = Tokens::for_kind(self.theme_kind);
        let win_w = if prev_win_w > 1.0 {
            raw_w / effective_zoom
        } else {
            prev_win_w
        };
        let win_h = if prev_win_h > 1.0 {
            raw_h / effective_zoom
        } else {
            prev_win_h
        };
        let is_compact = win_w < COMPACT_BREAKPOINT;
        self.compact_layout.store(is_compact, Ordering::Relaxed);

        let [sa_top, sa_right, sa_bottom, sa_left] =
            cx.safe_area().map(|v| v / effective_zoom);
        let kb_inset = cx.keyboard_inset() / effective_zoom;
        let bottom_inset = sa_bottom.max(kb_inset);

        cx.caption_color(t.text_dim);
        if !cfg!(target_os = "android") && !is_compact {
            cx.titlebar_height(44.0);
        }

        let top_bar = self.view_top_bar(cx, &t, is_compact, sa_top, sa_left, sa_right);

        // Central main workspace (dynamically rendered by active module)
        let main_content = self
            .active_main_plugin
            .as_deref()
            .and_then(|id| self.modules.view_main(id, self, &t))
            .unwrap_or_else(|| self.view_fallback(&t));

        let main_workspace = el()
            .key("shell-main-workspace")
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .h_full()
            .fill(t.canvas)
            .child(main_content);

        let mut overlays = Vec::new();

        let body = if is_compact {
            // Compact/mobile layout: full-width workspace, bottom ribbon (hidden while IME is up),
            // and slide-over drawers for side/right panels.
            let drawer_w = (win_w - 48.0).clamp(240.0, 320.0);
            if let Some(side_id) = self.active_side_plugin.as_deref() {
                if let Some(side_content) = self.modules.view_side_panel(side_id, self, &t) {
                    overlays.push(compact_drawer_overlay(
                        "shell-side-panel",
                        drawer_w,
                        true,
                        [sa_top, sa_right, bottom_inset, sa_left],
                        &t,
                        side_content,
                        |s: &mut AppShell| s.active_side_plugin = None,
                    ));
                }
            } else if let Some(right_id) = self.active_right_plugin.as_deref() {
                if let Some(right_content) = self.modules.view_right_panel(right_id, self, &t) {
                    overlays.push(compact_drawer_overlay(
                        "shell-right-panel",
                        drawer_w,
                        false,
                        [sa_top, sa_right, bottom_inset, sa_left],
                        &t,
                        right_content,
                        |s: &mut AppShell| s.active_right_plugin = None,
                    ));
                }
            }

            let middle = row()
                .key("shell-middle")
                .w_full()
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .pl(sa_left)
                .pr(sa_right)
                .child(main_workspace);

            let mut root_col = col()
                .key("shell-root")
                .w_full()
                .h_full()
                .fill(t.canvas)
                .child(top_bar)
                .child(middle);

            if kb_inset <= 1.0 {
                root_col = root_col.child(ribbon::view_ribbon_compact(self, &t).shrink_by(0.0));
            }
            if bottom_inset > 0.0 {
                root_col = root_col.child(
                    el().key("shell-bottom-inset")
                        .w_full()
                        .h(bottom_inset)
                        .min_h(bottom_inset)
                        .shrink_by(0.0)
                        .fill(if kb_inset > 1.0 { t.canvas } else { t.dock }),
                );
            }
            root_col
        } else {
            // Desktop three-pane layout: permanent left ribbon, collapsible side & right panels.
            let ribbon_el = ribbon::view_ribbon(self, &t);
            let mut middle = row()
                .key("shell-middle")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .pl(sa_left)
                .pr(sa_right)
                .child(ribbon_el);

            if let Some(side_id) = self.active_side_plugin.as_deref() {
                if let Some(side_content) = self.modules.view_side_panel(side_id, self, &t) {
                    middle = middle
                        .child(
                            el().key("shell-side-panel")
                                .w(self.side_panel_width)
                                .h_full()
                                .min_h(0.0)
                                .fill(t.dock)
                                .border_sides([0.0, 1.0, 0.0, 0.0], t.separator)
                                .child(side_content),
                        )
                        .child(
                            el().key("side-panel-resizer")
                                .w(4.0)
                                .h_full()
                                .cursor(Cursor::ResizeEw)
                                .hover(t.accent.alpha(0.35))
                                .on_drag(|s: &mut AppShell, d: &mut Drag, _tx: &mut Tx| {
                                    match d.phase {
                                        Phase::Down => s.side_resize_start = s.side_panel_width,
                                        Phase::Move | Phase::Up => {
                                            s.side_panel_width =
                                                (s.side_resize_start + d.dx).clamp(180.0, 480.0);
                                        }
                                    }
                                }),
                        );
                }
            }

            middle = middle.child(main_workspace);

            if let Some(right_id) = self.active_right_plugin.as_deref() {
                if let Some(right_content) = self.modules.view_right_panel(right_id, self, &t) {
                    middle = middle
                        .child(
                            el().key("right-panel-resizer")
                                .w(4.0)
                                .h_full()
                                .cursor(Cursor::ResizeEw)
                                .hover(t.accent.alpha(0.35))
                                .on_drag(|s: &mut AppShell, d: &mut Drag, _tx: &mut Tx| {
                                    match d.phase {
                                        Phase::Down => s.right_resize_start = s.right_panel_width,
                                        Phase::Move | Phase::Up => {
                                            s.right_panel_width =
                                                (s.right_resize_start - d.dx).clamp(200.0, 480.0);
                                        }
                                    }
                                }),
                        )
                        .child(
                            el().key("shell-right-panel")
                                .w(self.right_panel_width)
                                .h_full()
                                .min_h(0.0)
                                .fill(t.dock)
                                .border_sides([0.0, 0.0, 0.0, 1.0], t.separator)
                                .child(right_content),
                        );
                }
            }

            let status_bar = self.view_status_bar(&t);
            let mut root_col = col()
                .key("shell-root")
                .w_full()
                .h_full()
                .fill(t.canvas)
                .child(top_bar)
                .child(middle)
                .child(status_bar);

            if bottom_inset > 0.0 {
                root_col = root_col.child(
                    el().key("shell-bottom-inset")
                        .w_full()
                        .h(bottom_inset)
                        .min_h(bottom_inset)
                        .shrink_by(0.0)
                        .fill(t.chrome),
                );
            }
            root_col
        };

        // Collect shell and module overlays dynamically (always above drawers)
        if let Some(m) = command_palette::view_command_palette(self, &t) {
            overlays.push(m);
        }
        if let Some(m) = settings_modal::view_settings_modal(
            self,
            &t,
            win_w,
            win_h,
            [sa_top, sa_right, bottom_inset, sa_left],
            effective_zoom,
            requested_zoom,
        ) {
            overlays.push(m);
        }
        if let Some(m) = vault_switcher::view_vault_switcher(self, &t) {
            overlays.push(m);
        }
        dialogs::view_dialogs(self, &t, &mut overlays);
        self.modules.collect_overlays(self, &t, &mut overlays);

        rune_kit::root(body, overlays)
    }

    fn view_top_bar(
        &self,
        cx: &Cx<Self>,
        t: &Tokens,
        is_compact: bool,
        sa_top: f32,
        sa_left: f32,
        sa_right: f32,
    ) -> El {
        let insets = cx.chrome_insets();
        let is_right_open = self.active_right_plugin.is_some();

        let brand_mark = row()
            .size(18.0, 18.0)
            .center()
            .radius(5.0)
            .fill(t.accent)
            .child(el().size(7.0, 7.0).radius(3.5).fill(t.card));

        let icon_btn_sz = if is_compact { 38.0 } else { 28.0 };
        let icon_sz = if is_compact { 18.0 } else { 15.0 };

        let backlinks_btn = row()
            .key("top-bar-backlinks-toggle")
            .size(icon_btn_sz, icon_btn_sz)
            .center()
            .radius(t.radius_sm)
            .fill(if is_right_open {
                t.accent.alpha(0.20)
            } else {
                Color::TRANSPARENT
            })
            .border(
                if is_right_open { 1.0 } else { 0.0 },
                if is_right_open {
                    t.accent
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label("Toggle Connections & Backlinks")
            .help("Toggle Connections & Backlinks (Ctrl+Shift+B)")
            .child(icon(&theme::ICON_LINK, icon_sz).color(if is_right_open {
                t.accent_text
            } else {
                t.text_dim
            }))
            .on_press(|s: &mut AppShell| {
                if s.active_right_plugin.is_some() {
                    s.active_right_plugin = None;
                } else if let Some(id) =
                    s.modules.first_enabled_with_view(ModuleViewType::RightPanel)
                {
                    s.active_right_plugin = Some(id.to_string());
                    if s.is_compact_layout() {
                        s.active_side_plugin = None;
                    }
                }
            });

        let new_btn = if is_compact {
            row()
                .key("top-bar-new-btn")
                .size(38.0, 38.0)
                .center()
                .radius(t.radius_sm)
                .fill(t.accent)
                .hover(t.accent.alpha(0.88))
                .press(t.accent.alpha(0.76))
                .cursor(Cursor::Pointer)
                .role("button")
                .label("New file")
                .help("New file…")
                .child(icon(&theme::ICON_PLUS, 18.0).color(Color::WHITE))
                .on_press(|s: &mut AppShell| {
                    crate::shell::new_file_menu::open_or_toggle(
                        s,
                        crate::shell::new_file_menu::NewFileMenuAnchor::TopBar,
                        None,
                    );
                })
        } else {
            theme::primary_button(t, "+ New ▾")
                .key("top-bar-new-btn")
                .help("New file…")
                .on_press(|s: &mut AppShell| {
                    crate::shell::new_file_menu::open_or_toggle(
                        s,
                        crate::shell::new_file_menu::NewFileMenuAnchor::TopBar,
                        None,
                    );
                })
        };

        let settings_btn = theme::icon_button(
            t,
            &theme::ICON_GEAR,
            icon_sz,
            icon_btn_sz,
            t.text_dim,
            "Settings & Modules (Ctrl+,)",
        )
        .on_press(|s: &mut AppShell| {
            s.settings_modal_state.sync_from_settings(&s.settings);
            s.show_settings_dialog = true;
        });

        let bar = if is_compact {
            let is_side_open = self.active_side_plugin.is_some();
            let explorer_toggle = row()
                .key("top-bar-explorer-toggle")
                .size(38.0, 38.0)
                .center()
                .radius(t.radius_sm)
                .fill(if is_side_open {
                    t.accent.alpha(0.20)
                } else {
                    Color::TRANSPARENT
                })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label("Toggle File Explorer")
                .child(icon(&theme::ICON_FOLDER, 18.0).color(if is_side_open {
                    t.accent_text
                } else {
                    t.text_dim
                }))
                .on_press(|s: &mut AppShell| {
                    if s.active_side_plugin.is_some() {
                        s.active_side_plugin = None;
                    } else if let Some(id) =
                        s.modules.first_enabled_with_view(ModuleViewType::SidePanel)
                    {
                        s.active_side_plugin = Some(id.to_string());
                        s.active_right_plugin = None;
                    }
                });

            let search_pill = row()
                .key("top-bar-search-trigger")
                .grow(1.0)
                .min_w(0.0)
                .h(38.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(t.radius)
                .fill(t.field)
                .border(1.0, t.field_border)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label("Search notes or commands")
                .child(icon(&theme::ICON_SEARCH, 15.0).color(t.text_faint))
                .child(
                    text("Search…")
                        .font(theme::ts_body())
                        .color(t.text_faint)
                        .grow(1.0)
                        .truncate(),
                )
                .on_press(|s: &mut AppShell| {
                    s.command_palette_state.is_open = true;
                    s.command_palette_state.query.focused = true;
                });

            row()
                .key("shell-top-bar")
                .w_full()
                .h(52.0)
                .pl(sa_left + 8.0)
                .pr(sa_right + 8.0)
                .gap(6.0)
                .center_y()
                .fill(t.chrome)
                .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
                .child(explorer_toggle)
                .child(search_pill)
                .child(new_btn)
                .child(backlinks_btn)
                .child(settings_btn)
        } else {
            let vault_name = self
                .vault
                .root()
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Vault".to_string());

            let brand = row()
                .gap(8.0)
                .center_y()
                .child(brand_mark)
                .child(
                    text("Brainwash")
                        .font(TextStyle::new(14.5, 700.0))
                        .color(t.text),
                );

            let vault_btn = theme::ghost_button(t, format!("{vault_name} ▾"), t.text_dim)
                .help("Open or switch vault (Ctrl+O)")
                .on_press(|s: &mut AppShell| {
                    s.vault_switcher_state.is_open = true;
                    s.vault_switcher_state.input_path.focused = true;
                });

            let search_pill = row()
                .key("top-bar-search-trigger")
                .w(290.0)
                .max_w_full()
                .h(28.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(t.radius)
                .fill(t.field)
                .border(1.0, t.field_border)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label("Search notes or commands")
                .child(icon(&theme::ICON_SEARCH, 13.0).color(t.text_faint))
                .child(
                    text("Search notes or > commands…")
                        .font(theme::ts_small())
                        .color(t.text_faint)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    text("Ctrl P")
                        .font(theme::ts_mono(10.0))
                        .color(t.text_faint),
                )
                .on_press(|s: &mut AppShell| {
                    s.command_palette_state.is_open = true;
                    s.command_palette_state.query.focused = true;
                });

            let right_controls = row()
                .gap(6.0)
                .center_y()
                .child(new_btn)
                .child(backlinks_btn)
                .child(settings_btn);

            row()
                .key("shell-top-bar")
                .w_full()
                .h(44.0)
                .pl(insets.leading + sa_left + 12.0)
                .pr(insets.trailing + sa_right + 12.0)
                .gap(10.0)
                .center_y()
                .fill(t.chrome)
                .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
                .window_drag()
                .child(brand)
                .child(vault_btn)
                .child(el().grow(1.0))
                .child(search_pill)
                .child(el().grow(1.0))
                .child(right_controls)
        };

        if sa_top > 0.0 {
            col()
                .w_full()
                .pt(sa_top)
                .shrink_by(0.0)
                .fill(t.chrome)
                .child(bar)
        } else {
            bar.shrink_by(0.0)
        }
    }

    fn view_status_bar(&self, t: &Tokens) -> El {
        let enabled_count = self
            .modules
            .modules_info()
            .into_iter()
            .filter(|m| m.enabled)
            .count();

        let mut bar = row()
            .key("shell-status-bar")
            .w_full()
            .h(26.0)
            .px(14.0)
            .gap(8.0)
            .center_y()
            .fill(t.chrome)
            .border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
            .child(
                text(format!("{} notes", self.vault.len()))
                    .font(theme::ts_small())
                    .color(t.text_faint),
            );

        if let Some(ref note_id) = self.active_note {
            if let Some(note) = self.vault.get(note_id) {
                let words = note.content.split_whitespace().count();
                let chars = note.content.chars().count();
                bar = bar
                    .child(text("·").font(theme::ts_small()).color(t.text_faint))
                    .child(
                        text(format!("{words} words"))
                            .font(theme::ts_small())
                            .color(t.text_faint),
                    )
                    .child(text("·").font(theme::ts_small()).color(t.text_faint))
                    .child(
                        text(format!("{chars} characters"))
                            .font(theme::ts_small())
                            .color(t.text_faint),
                    );
            }
        }

        bar = bar
            .child(text("·").font(theme::ts_small()).color(t.text_faint))
            .child(
                text(format!("{enabled_count} modules active"))
                    .font(theme::ts_small())
                    .color(t.text_faint),
            )
            .child(el().grow(1.0));

        if let Some(msg) = self.active_status() {
            bar = bar.child(
                text(msg.to_string())
                    .font(theme::ts_small())
                    .color(t.accent_text),
            );
        }

        bar
    }

    fn view_fallback(&self, t: &Tokens) -> El {
        let enabled_workspaces: Vec<_> = self
            .modules
            .modules_info()
            .into_iter()
            .filter(|m| m.enabled && m.view_type == ModuleViewType::MainWorkspace)
            .collect();

        let mut btns = col().w_full().gap(6.0).items_center();
        for m in enabled_workspaces {
            let mid = m.id.to_string();
            btns = btns.child(
                theme::primary_button(t, format!("Open {}", m.name))
                    .w(220.0)
                    .h(32.0)
                    .on_press(move |s: &mut AppShell| {
                        s.active_main_plugin = Some(mid.clone());
                    }),
            );
        }

        let card = col()
            .w(440.0)
            .max_w_full()
            .padding(28.0)
            .gap(12.0)
            .items_center()
            .radius(t.radius_lg)
            .fill(t.card)
            .border(1.0, t.card_border)
            .shadow(6.0, 24.0, t.shadow)
            .child(
                text("No Active Workspace View")
                    .font(theme::ts_heading())
                    .color(t.text),
            )
            .child(
                text("The previously active view is closed or disabled. Choose an enabled workspace below:")
                    .font(theme::ts_body())
                    .color(t.text_dim)
                    .wrap(),
            )
            .child(btns)
            .child(
                theme::ghost_button(t, "Open Module Manager", t.accent_text).on_press(
                    |s: &mut AppShell| {
                        s.settings_modal_state.active_tab = settings_modal::SettingsTab::Plugins;
                        s.show_settings_dialog = true;
                    },
                ),
            );

        col().w_full().h_full().center().px(16.0).child(card)
    }
}

/// Slide-over drawer overlay for compact/mobile viewports with a tap-to-dismiss scrim.
fn compact_drawer_overlay(
    key: &'static str,
    width: f32,
    from_left: bool,
    insets: [f32; 4],
    t: &Tokens,
    content: El,
    on_close: impl Fn(&mut AppShell) + 'static,
) -> El {
    let [top, right, bottom, left] = insets;
    let border_sides = if from_left {
        [0.0, 1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };

    let mut drawer = el()
        .key(key)
        .w(width)
        .h_full()
        .min_h(0.0)
        .pt(top)
        .pb(bottom)
        .fill(t.dock)
        .border_sides(border_sides, t.separator)
        .shadow(10.0, 28.0, t.shadow)
        .child(content);
    drawer = if from_left {
        drawer.pl(left)
    } else {
        drawer.pr(right)
    };

    let backdrop = el()
        .key(format!("{key}-backdrop"))
        .grow(1.0)
        .h_full()
        .fill(theme::rgba(0, 0, 0, 130))
        .on_press(on_close);

    let container = row()
        .key(format!("{key}-scrim"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .w_full()
        .h_full();

    if from_left {
        container.child(drawer).child(backdrop)
    } else {
        container.child(backdrop).child(drawer)
    }
}
