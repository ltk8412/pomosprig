use crate::config::{APP_ID, APP_NAME};
use ksni::{blocking::TrayMethods, menu::StandardItem};
use std::sync::mpsc::{Receiver, Sender, channel};

const ICON_SIZE: i32 = 64;
/// Application icon as raw RGBA. Regenerate with `just tray-icon`.
const ICON_RGBA: &[u8] = include_bytes!("../packaging/linux/tray.rgba");

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Show,
    Quit,
    Available(bool),
}
struct Icon(Sender<Action>);
impl ksni::Tray for Icon {
    fn id(&self) -> String {
        APP_ID.into()
    }
    fn title(&self) -> String {
        APP_NAME.into()
    }
    // Sent as pixels because the AppImage does not install a themed icon.
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![app_icon()]
    }
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.0.send(Action::Show);
    }
    fn watcher_online(&self) {
        let _ = self.0.send(Action::Available(true));
    }
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        let _ = self.0.send(Action::Available(false));
        true
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let show = format!("Show {APP_NAME}");
        [(show, Action::Show), ("Quit".into(), Action::Quit)]
            .into_iter()
            .map(|(label, action)| {
                StandardItem {
                    label,
                    activate: Box::new(move |tray: &mut Self| {
                        let _ = tray.0.send(action);
                    }),
                    ..Default::default()
                }
                .into()
            })
            .collect()
    }
}

/// Converts the embedded RGBA pixels to the ARGB32 layout the tray protocol expects.
fn app_icon() -> ksni::Icon {
    ksni::Icon {
        width: ICON_SIZE,
        height: ICON_SIZE,
        data: ICON_RGBA
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| [a, r, g, b])
            .collect(),
    }
}

pub fn start() -> Receiver<Action> {
    let (send, recv) = channel();
    std::thread::spawn(move || match Icon(send.clone()).spawn() {
        Ok(handle) => {
            let _ = send.send(Action::Available(true));
            while !handle.is_closed() {
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            let _ = send.send(Action::Available(false));
        }
        Err(e) => eprintln!("System tray unavailable: {e}"),
    });
    recv
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_icon_is_argb() {
        let icon = app_icon();
        assert_eq!(icon.data.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        // Transparent outside the rounded corner, opaque green inside the edge.
        assert_eq!(icon.data[0], 0);
        let edge = (32 * 64 + 2) * 4;
        assert_eq!(icon.data[edge..edge + 4], [0xff, 0x16, 0x3e, 0x30]);
    }
}
