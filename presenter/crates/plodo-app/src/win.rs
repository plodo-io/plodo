//! Windows only: the product for the installer and the updater (R5-3). Shape taken from spikes/p4-update/src/win.rs.

use rune_update::win_install::ProductSpec;

use crate::app::{APP_ID, DATA_FOLDER};

const EXE_NAME: &str = "plodo.exe";
const PUBLISHER: &str = "Thinkability ApS";

/// One `ProductSpec` for the installer entry and for the update dispatch (R5-3): the install folder, the
/// publisher, no URL scheme, and the channel of the build.
pub fn product_spec() -> ProductSpec {
    let channel = plodo_core::channel::build_channel(env!("CARGO_PKG_VERSION")).identity();
    ProductSpec::new("plodo", APP_ID, EXE_NAME, env!("CARGO_PKG_VERSION"))
        .with_folder(DATA_FOLDER)
        .with_publisher(PUBLISHER)
        .with_scheme("")
        .with_app_artifact(crate::update::FEED_APP, crate::update::FEED_ARTIFACT)
        .with_channels(channel, channel)
}
