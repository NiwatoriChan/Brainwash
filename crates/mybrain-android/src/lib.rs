//! Native Android entry point (`cdylib`) for Brainwash.
//!
//! Exports `JNI_OnLoad` on `target_os = "android"` via `rune::android_main!`, delegating
//! directly into `mybrain_app::run_app()` so every module type retains a single canonical
//! `TypeId` in `mybrain_app`.

#![forbid(unsafe_code)]

/// Launch the Brainwash application runtime on Android (and desktop tests).
pub fn start() {
    mybrain_app::run_app();
}

rune::android_main!(start);

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn android_manifest_has_required_rune_host_declarations() {
        let manifest = include_str!("../AndroidManifest.xml");
        assert!(
            manifest.contains(r#"package="io.github.niwatorichan.brainwash""#),
            "AndroidManifest.xml must declare canonical package id",
        );
        assert!(
            manifest.contains(r#"android:theme="@android:style/Theme.DeviceDefault.NoActionBar""#),
            "AndroidManifest.xml must use a NoActionBar theme so system chrome does not cover Rune",
        );
        assert!(
            manifest.contains(r#"android:name="dev.rune.RuneActivity""#),
            "AndroidManifest.xml must declare dev.rune.RuneActivity",
        );
        assert!(
            manifest.contains(r#"android:name="dev.rune.lib_name""#)
                && manifest.contains(r#"android:value="brainwash_android""#),
            "AndroidManifest.xml must point dev.rune.lib_name to brainwash_android",
        );
        assert!(
            manifest.contains(r#"android:windowSoftInputMode="adjustNothing""#),
            "AndroidManifest.xml must set adjustNothing so Rune handles keyboard_inset directly",
        );
        assert!(
            manifest.contains(r#"android.permission.ACCESS_NETWORK_STATE"#),
            "AndroidManifest.xml must declare ACCESS_NETWORK_STATE for Rune network status",
        );
        assert!(
            manifest.contains(r#"dev.rune.RuneClipboardProvider"#)
                && manifest.contains(r#"io.github.niwatorichan.brainwash.rune.clipboard"#),
            "AndroidManifest.xml must declare RuneClipboardProvider with matching authority",
        );
        assert!(
            manifest.contains(r#"dev.rune.RuneShareProvider"#)
                && manifest.contains(r#"io.github.niwatorichan.brainwash.rune.share"#),
            "AndroidManifest.xml must declare RuneShareProvider with matching authority",
        );
        assert!(
            manifest.contains(r#"android:icon="@mipmap/ic_launcher""#),
            "AndroidManifest.xml must reference @mipmap/ic_launcher",
        );
    }

    #[test]
    fn android_launcher_icons_exist_for_all_densities() {
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        for density in ["mdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi"] {
            let icon_path = crate_dir
                .join("res")
                .join(format!("mipmap-{density}"))
                .join("ic_launcher.png");
            assert!(
                icon_path.is_file(),
                "missing Android launcher icon: {}",
                icon_path.display()
            );
            let bytes = std::fs::read(&icon_path).expect("read launcher png");
            assert!(
                bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                "launcher icon {} is not a valid PNG",
                icon_path.display()
            );
        }
    }
}
