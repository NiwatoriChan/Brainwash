//! Drop-in registration hook for custom user/community modules.
//!
//! To add a custom module:
//! 1. Create `src/modules/custom/<your_module>/mod.rs` implementing [`crate::modules::Module`].
//! 2. Declare `pub mod <your_module>;` below.
//! 3. Add a single line inside [`register_custom_modules`]:
//!    ```ignore
//!    registry.register(<your_module>::YourModule::new(), settings);
//!    ```

pub mod template;

use mybrain_core::settings::AppSettings;

use crate::modules::ModuleRegistry;

/// Register custom modules here. No changes to `AppShell`, `ModuleRegistry`,
/// `Explorer`, or `settings_modal` are needed.
pub fn register_custom_modules(_registry: &mut ModuleRegistry, _settings: &AppSettings) {
    // Example:
    // _registry.register(template::ScratchpadModule::new(), _settings);
}
