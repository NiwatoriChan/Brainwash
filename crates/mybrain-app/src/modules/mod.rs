//! Standard extensible module architecture for Brainwash on Rune.
//!
//! Every built-in and custom feature module implements [`Module`] and registers
//! inside [`ModuleRegistry`] with zero `unsafe` code and zero hardcoded fields
//! on `AppShell`.

pub mod api;
pub mod backlinks;
pub mod canvas;
pub mod custom;
pub mod daily;
pub mod drawing;
pub mod emoji;
pub mod events;
pub mod explorer;
pub mod graph;
pub mod html_reader;
pub mod markdown;
pub mod quick_note;
pub mod registry;
pub mod sdk;

pub use api::*;
pub use drawing as noteful;
pub use registry::ModuleRegistry;

use mybrain_core::settings::AppSettings;

/// Registers all 11 built-in Brainwash modules in default ribbon/display order.
pub fn register_builtin_modules(registry: &mut ModuleRegistry, settings: &AppSettings) {
    registry.register(explorer::ExplorerModule::new(), settings);
    registry.register(markdown::MarkdownModule::new(), settings);
    registry.register(quick_note::QuickNoteModule::new(), settings);
    registry.register(daily::DailyModule::new(), settings);
    registry.register(canvas::CanvasModule::new(), settings);
    registry.register(drawing::DrawingModule::new(), settings);
    registry.register(graph::GraphModule::new(), settings);
    registry.register(events::EventsModule::new(), settings);
    registry.register(html_reader::HtmlReaderModule::from_settings(settings), settings);
    registry.register(backlinks::BacklinksModule::new(), settings);
    registry.register(emoji::EmojiModule::new(), settings);
}

impl ModuleRegistry {
    /// Creates a registry populated with all built-in modules plus any modules
    /// registered in [`custom::register_custom_modules`].
    pub fn with_defaults(settings: &AppSettings) -> Self {
        let mut registry = Self::new();
        register_builtin_modules(&mut registry, settings);
        custom::register_custom_modules(&mut registry, settings);
        registry
    }
}
