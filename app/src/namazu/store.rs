//! The player's Namazu settings file.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use client_shell::ui_resources::UiPresentationResource;
use client_ui::ui_runtime::presentation::namazu::config::NamazuConfig;

/// Larger files are not ones this client wrote.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Where the settings are kept.
#[derive(Resource)]
pub(super) struct ConfigFile(PathBuf);

impl ConfigFile {
    pub(super) fn new(root: &Path) -> Self {
        Self(root.join("namazu.json"))
    }

    /// The saved settings, or `None` when there are none to read.
    pub(super) fn read(&self) -> Option<NamazuConfig> {
        let size = std::fs::metadata(&self.0).ok()?.len();
        if size > MAX_FILE_BYTES {
            return None;
        }
        NamazuConfig::from_json(&std::fs::read_to_string(&self.0).ok()?)
    }

    /// Replaces the file in one step, so a crash leaves the old settings or the new ones.
    pub(super) fn write(&self, config: &NamazuConfig) -> std::io::Result<()> {
        if let Some(parent) = self.0.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let staged = self.0.with_extension("json.new");
        std::fs::write(&staged, config.to_json())?;
        std::fs::rename(&staged, &self.0)
    }
}

/// Installs the saved settings before the first frame.
pub(super) fn load(file: Res<ConfigFile>, mut presentation: ResMut<UiPresentationResource>) {
    if let Some(config) = file.read() {
        presentation.namazu_mut().load(config);
    }
}

/// Saves settings once a change is finished.
pub(super) fn save(file: Res<ConfigFile>, mut presentation: ResMut<UiPresentationResource>) {
    let unsaved = presentation
        .bypass_change_detection()
        .namazu_mut()
        .take_unsaved();
    if let Some(config) = unsaved
        && let Err(error) = file.write(&config)
    {
        warn!(%error, "Namazu settings were not saved");
    }
}
