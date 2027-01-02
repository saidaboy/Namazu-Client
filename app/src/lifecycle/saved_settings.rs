//! The settings file each start needs before anything else reads it.

use launcher::{
    install_layout::InstallLayout,
    menu::settings_options::{SETTINGS_FILE, SettingsOptions},
};

/// Writes a missing settings file before the renderer or a join leaves the files that mark an
/// existing install, so a new player is not mistaken for one on the next launch.
pub(super) fn seed(layout: &InstallLayout) {
    let root = &layout.user_data_root;
    let existing_install = launcher_host::renderer_startup::has_started(root)
        || launcher_host::client_random_id::is_saved(root);
    let path = layout.user_config_root.join(SETTINGS_FILE);
    if let Err(error) = SettingsOptions::create_missing(&path, existing_install) {
        bevy::log::warn!("could not create the settings file: {error}");
    }
}
