//! Platform-aware storage paths for desktop (Linux/macOS/Windows) and Android.
//!
//! Desktop paths preserve the historical XDG / home directory layout
//! (`~/.config/brainwash/last_vault.txt`, `~/BrainwashVault`, `~/.cache/brainwash`),
//! while Android resolves app-private storage via Rune's JNI-captured
//! `Context.getFilesDir()` and `Context.getCacheDir()`.

use std::path::{Path, PathBuf};

/// Application reverse-DNS identifier shared across desktop bundles and Android.
pub const APP_ID: &str = "io.github.niwatorichan.brainwash";

/// Directory for persistent Brainwash config files (`last_vault.txt`, etc.).
pub fn config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        if let Some(files) = rune::android::files_dir() {
            return Some(files.join("config"));
        }
        if let Some(app_dirs) = rune::dirs::AppDirs::new(APP_ID) {
            return Some(app_dirs.config().to_path_buf());
        }
        None
    }
    #[cfg(not(target_os = "android"))]
    {
        dirs::config_dir().map(|d| d.join("brainwash"))
    }
}

/// Directory for disposable cached files (remote markdown images, PDF raster pages).
pub fn cache_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Some(cache) = rune::android::cache_dir() {
            return cache.join("brainwash");
        }
        if let Some(app_dirs) = rune::dirs::AppDirs::new(APP_ID) {
            return app_dirs.cache().to_path_buf();
        }
        if let Some(files) = rune::android::files_dir() {
            return files.join("cache");
        }
        std::env::temp_dir().join("brainwash")
    }
    #[cfg(not(target_os = "android"))]
    {
        dirs::cache_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("brainwash")
    }
}

/// Default vault directory used when no CLI path or saved `last_vault.txt` is available.
pub fn default_vault_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Some(files) = rune::android::files_dir() {
            return files.join("BrainwashVault");
        }
        if let Some(app_dirs) = rune::dirs::AppDirs::new(APP_ID) {
            return app_dirs.data().join("BrainwashVault");
        }
        PathBuf::from("./vault")
    }
    #[cfg(not(target_os = "android"))]
    {
        if let Some(mut home) = dirs::home_dir() {
            home.push("BrainwashVault");
            home
        } else {
            PathBuf::from("./vault")
        }
    }
}

/// Path to the file remembering the most recently opened vault directory.
pub fn last_vault_config_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("last_vault.txt"))
}

/// Persist the most recently opened vault directory path.
pub fn save_last_vault(path: &Path) {
    if let Some(cfg) = last_vault_config_path() {
        if let Some(parent) = cfg.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(cfg, path.to_string_lossy().as_bytes());
    }
}
