//! Declarative Rune layout for `AppShell` (top bar, panels, workspace, status bar, overlays).

use rune::{Color, Cursor, Cx, Drag, El, Phase, TextStyle, Tx, col, el, icon, row, text};

use crate::modules::ModuleViewType;
use crate::shell::app_shell::AppShell;
use crate::shell::{command_palette, dialogs, ribbon, settings_modal, vault_switcher};
use crate::theme::{self, Tokens};

impl AppShell {
    pub fn view(&self, cx: &mut Cx<Self>) -> El {
        let t = Tokens::for_kind(self.theme_kind);
        cx.caption_color(t.text_dim);
        cx.titlebar_height(44.0);

        let top_bar = self.view_top_bar(cx, &t);
        let status_bar = self.view_status_bar(&t);
        let ribbon_el = ribbon::view_ribbon(self, &t);

        let mut middle = row()
            .key("shell-middle")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(ribbon_el);

        // Left collapsible side panel (dynamically rendered by active module)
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
                            .on_drag(|s: &mut AppShell, d: &mut Drag, _tx: &mut Tx| match d.phase {
                                Phase::Down => s.side_resize_start = s.side_panel_width,
                                Phase::Move | Phase::Up => {
                                    s.side_panel_width =
                                        (s.side_resize_start + d.dx).clamp(180.0, 480.0);
                                }
                            }),
                    );
            }
        }

        // Central main workspace (dynamically rendered by active module)
        let main_content = self
            .active_main_plugin
            .as_deref()
            .and_then(|id| self.modules.view_main(id, self, &t))
            .unwrap_or_else(|| self.view_fallback(&t));

        middle = middle.child(
            el().key("shell-main-workspace")
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .h_full()
                .fill(t.canvas)
                .child(main_content),
        );

        // Right collapsible panel (dynamically rendered by active module)
        if let Some(right_id) = self.active_right_plugin.as_deref() {
            if let Some(right_content) = self.modules.view_right_panel(right_id, self, &t) {
                middle = middle
                    .child(
                        el().key("right-panel-resizer")
                            .w(4.0)
                            .h_full()
                            .cursor(Cursor::ResizeEw)
                            .hover(t.accent.alpha(0.35))
                            .on_drag(|s: &mut AppShell, d: &mut Drag, _tx: &mut Tx| match d.phase {
                                Phase::Down => s.right_resize_start = s.right_panel_width,
                                Phase::Move | Phase::Up => {
                                    s.right_panel_width =
                                        (s.right_resize_start - d.dx).clamp(200.0, 480.0);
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

        let body = col()
            .key("shell-root")
            .w_full()
            .h_full()
            .fill(t.canvas)
            .child(top_bar)
            .child(middle)
            .child(status_bar);

        // Collect shell and module overlays dynamically
        let mut overlays = Vec::new();
        if let Some(m) = command_palette::view_command_palette(self, &t) {
            overlays.push(m);
        }
        if let Some(m) = settings_modal::view_settings_modal(self, &t) {
            overlays.push(m);
        }
        if let Some(m) = vault_switcher::view_vault_switcher(self, &t) {
            overlays.push(m);
        }
        dialogs::view_dialogs(self, &t, &mut overlays);
        self.modules.collect_overlays(self, &t, &mut overlays);

        rune_kit::root(body, overlays)
    }

    fn view_top_bar(&self, cx: &Cx<Self>, t: &Tokens) -> El {
        let insets = cx.chrome_insets();
        let vault_name = self
            .vault
            .root()
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Vault".to_string());
        let is_right_open = self.active_right_plugin.is_some();

        let brand = row()
            .gap(8.0)
            .center_y()
            .child(
                row()
                    .size(18.0, 18.0)
                    .center()
                    .radius(5.0)
                    .fill(t.accent)
                    .child(el().size(7.0, 7.0).radius(3.5).fill(t.card)),
            )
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
            .child(
                theme::primary_button(t, "+ New ▾")
                    .key("top-bar-new-btn")
                    .help("New file…")
                    .on_press(|s: &mut AppShell| {
                        crate::shell::new_file_menu::open_or_toggle(
                            s,
                            crate::shell::new_file_menu::NewFileMenuAnchor::TopBar,
                            None,
                        );
                    }),
            )
            .child(
                row()
                    .key("top-bar-backlinks-toggle")
                    .size(28.0, 28.0)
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
                    .child(icon(&theme::ICON_LINK, 15.0).color(if is_right_open {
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
                        }
                    }),
            )
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_GEAR,
                    15.0,
                    28.0,
                    t.text_dim,
                    "Settings & Modules (Ctrl+,)",
                )
                .on_press(|s: &mut AppShell| {
                    s.settings_modal_state.sync_from_settings(&s.settings);
                    s.show_settings_dialog = true;
                }),
            );

        row()
            .key("shell-top-bar")
            .w_full()
            .h(44.0)
            .pl(insets.leading + 12.0)
            .pr(insets.trailing + 12.0)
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

        col().w_full().h_full().center().child(card)
    }
}
