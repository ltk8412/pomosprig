use ksni::{blocking::TrayMethods, menu::StandardItem};
use std::sync::mpsc::{Receiver, Sender, channel};
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Show,
    Quit,
    Available(bool),
}
struct Icon(Sender<Action>);
impl ksni::Tray for Icon {
    fn id(&self) -> String {
        "pomosprig".into()
    }
    fn title(&self) -> String {
        "PomoSprig".into()
    }
    fn icon_name(&self) -> String {
        "alarm-symbolic".into()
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
        [("Show PomoSprig", Action::Show), ("Quit", Action::Quit)]
            .into_iter()
            .map(|(label, action)| {
                StandardItem {
                    label: label.into(),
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
