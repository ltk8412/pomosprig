//! Tabler outline icons, embedded for offline use. See assets/icons/LICENSE.
use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

pub struct Icons;

macro_rules! icons {
    ($($name:literal),+ $(,)?) => {
        const ASSETS: &[(&str, &[u8])] = &[
            $(($name, include_bytes!(concat!("../assets/icons/", $name, ".svg")))),+
        ];
    };
}

icons!(
    "player-play",
    "player-pause",
    "player-stop",
    "rotate-clockwise",
    "clock",
    "stopwatch",
    "tomato",
    "history",
    "volume",
    "volume-off",
    "bold",
    "italic",
    "strikethrough"
);

impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(ASSETS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ASSETS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| (*name).into())
            .collect())
    }
}
