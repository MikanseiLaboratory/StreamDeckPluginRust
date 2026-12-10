use std::path::Path;

use serde::Deserialize;

use crate::registry::Registry;
use crate::{Error, Result};

#[derive(Debug, Deserialize)]
struct Manifest {
    #[serde(default, rename = "Actions")]
    actions: Vec<ManifestAction>,
}

#[derive(Debug, Deserialize)]
struct ManifestAction {
    #[serde(default, rename = "UUID")]
    uuid: String,
}

/// Compare the registered action UUIDs with the actions declared in a `manifest.json`.
///
/// This is a development and CI check, not a runtime one. Marketplace DRM protection encrypts
/// `manifest.json` at rest and the guidelines forbid reading it at runtime, so the plugin host
/// never touches it: call this from a test instead.
///
/// ```no_run
/// # use streamdeck_plugin::{verify_manifest, Registry};
/// # fn example() -> streamdeck_plugin::Result<()> {
/// let mut registry = Registry::new();
/// registry.add_registered();
/// verify_manifest(&registry, "../plugin/dev.example.plugin.sdPlugin/manifest.json")?;
/// # Ok(())
/// # }
/// ```
pub fn verify_manifest(registry: &Registry, path: impl AsRef<Path>) -> Result<()> {
    let path = path.as_ref();
    let text = std::fs::read_to_string(path)?;
    let manifest: Manifest = serde_json::from_str(&text)?;

    let registered: Vec<String> = registry
        .uuids()
        .into_iter()
        .map(|uuid| uuid.to_ascii_lowercase())
        .collect();
    let declared: Vec<String> = manifest
        .actions
        .iter()
        .map(|action| action.uuid.to_ascii_lowercase())
        .filter(|uuid| !uuid.is_empty())
        .collect();

    let missing: Vec<_> = declared
        .iter()
        .filter(|uuid| !registered.contains(uuid))
        .cloned()
        .collect();
    let extra: Vec<_> = registered
        .iter()
        .filter(|uuid| !declared.contains(uuid))
        .cloned()
        .collect();

    if missing.is_empty() && extra.is_empty() {
        return Ok(());
    }

    Err(Error::Manifest(format!(
        "manifest UUID mismatch ({}): declared but not registered {:?}, registered but not declared {:?}",
        path.display(),
        missing,
        extra
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Controller;
    use crate::registry::ActionRegistration;

    fn registry_with(uuids: &[&'static str]) -> Registry {
        let mut registry = Registry::new();
        for uuid in uuids {
            registry.add(ActionRegistration {
                uuid,
                controller: Controller::Keypad,
                // These tests only look at UUIDs, so no action is ever built.
                factory: |_| unreachable!("manifest tests never build actions"),
            });
        }
        registry
    }

    fn write_manifest(name: &str, body: &str) -> std::path::PathBuf {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-manifests");
        std::fs::create_dir_all(&dir).expect("create test directory");
        let path = dir.join(format!("{name}.json"));
        std::fs::write(&path, body).expect("write manifest");
        path
    }

    #[test]
    fn accepts_a_matching_manifest() {
        let path = write_manifest(
            "match",
            r#"{"Actions":[{"UUID":"dev.example.plugin.one"},{"UUID":"dev.example.plugin.two"}]}"#,
        );
        let registry = registry_with(&["dev.example.plugin.one", "dev.example.plugin.two"]);
        verify_manifest(&registry, &path).expect("matching manifest");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn rejects_actions_missing_from_code() {
        let path = write_manifest(
            "missing",
            r#"{"Actions":[{"UUID":"dev.example.plugin.one"},{"UUID":"dev.example.plugin.gone"}]}"#,
        );
        let registry = registry_with(&["dev.example.plugin.one"]);
        let error = verify_manifest(&registry, &path).expect_err("mismatch must fail");
        assert!(error.to_string().contains("dev.example.plugin.gone"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn rejects_actions_missing_from_the_manifest() {
        let path = write_manifest(
            "extra",
            r#"{"Actions":[{"UUID":"dev.example.plugin.one"}]}"#,
        );
        let registry = registry_with(&["dev.example.plugin.one", "dev.example.plugin.extra"]);
        let error = verify_manifest(&registry, &path).expect_err("mismatch must fail");
        assert!(error.to_string().contains("dev.example.plugin.extra"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn reports_an_unreadable_manifest_instead_of_panicking() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-manifests")
            .join("absent.json");
        let _ = std::fs::remove_file(&path);
        let registry = registry_with(&[]);
        assert!(verify_manifest(&registry, &path).is_err());
    }

    #[test]
    fn reports_an_encrypted_or_corrupt_manifest() {
        // DRM-protected manifests are not readable JSON; the host must not depend on them, and the
        // explicit check must report the problem rather than panic.
        let path = write_manifest("corrupt", "\u{0}\u{1}\u{2}not json");
        let registry = registry_with(&["dev.example.plugin.one"]);
        assert!(verify_manifest(&registry, &path).is_err());
        let _ = std::fs::remove_file(path);
    }
}
