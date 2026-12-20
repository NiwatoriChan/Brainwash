//! Core UI shell for Brainwash: Ribbon, AppShell, Settings, Command Palette, Dialogs.

pub mod app_shell;
pub mod command_palette;
pub mod dialogs;
pub mod new_file_menu;
pub mod ribbon;
pub mod settings_modal;
pub mod vault_switcher;

pub use app_shell::AppShell;
