mod icons;
mod ui;
use gpui::{App, Application, Bounds, Timer, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_component::Root;
use pomosprig::{
    app::Model,
    tray::{self, Action},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};
use ui::View;

const TICK: Duration = Duration::from_millis(100);

// GPUI 0.2 stops the Linux platform loop when the last window closes.
// The session and tray therefore belong to the process, outside that loop.
struct Session {
    model: RefCell<Model>,
    tray: Receiver<Action>,
    online: Cell<bool>,
    quitting: Cell<bool>,
}

impl Session {
    fn new(model: Model, tray: Receiver<Action>) -> Self {
        Self {
            model: RefCell::new(model),
            tray,
            online: Cell::new(false),
            quitting: Cell::new(false),
        }
    }

    fn handle(&self, action: Action) {
        match action {
            Action::Available(online) => self.online.set(online),
            Action::Quit => self.quitting.set(true),
            Action::Show => {}
        }
    }

    fn can_exit(&self) -> bool {
        let model = self.model.borrow();
        if !self.quitting.get() || model.busy() {
            return false;
        }
        if model.retry.is_some() || model.draft_error.is_some() {
            self.quitting.set(false);
            return false;
        }
        true
    }

    fn tick_hidden(&self, now: Instant) {
        let mut model = self.model.borrow_mut();
        model.poll();
        model.advance(now, false);
    }

    // Return the requested focus policy for a new window, or None on tray Quit.
    fn wait_in_tray(&self) -> Option<bool> {
        loop {
            self.tick_hidden(Instant::now());
            let quitting = self.quitting.get();
            if self.can_exit() {
                return None;
            }
            if quitting && !self.quitting.get() {
                return Some(true);
            }
            if !self.online.get() {
                return Some(false);
            }
            match self.tray.recv_timeout(TICK) {
                Ok(Action::Show) => return Some(true),
                Ok(action) => self.handle(action),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    self.online.set(false);
                    return Some(false);
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

fn show(session: Rc<Session>, focus: bool) {
    Application::new()
        .with_assets(icons::Icons)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            let view = cx.new(|_| View::new(session.clone()));
            let bounds = Bounds::centered(None, size(px(320.), px(240.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                focus,
                app_id: Some("pomosprig".into()),
                ..Default::default()
            };
            let root = view.clone();
            let handle = cx
                .open_window(options, move |window, cx| {
                    window.set_window_title("PomoSprig");
                    let closing = root.clone();
                    window.on_window_should_close(cx, move |window, cx| {
                        closing.read(cx).close_to_tray(window, cx)
                    });
                    cx.new(|cx| Root::new(root, window, cx))
                })
                .expect("Cannot open PomoSprig");

            cx.spawn(async move |cx| {
                loop {
                    Timer::after(TICK).await;
                    if cx
                        .update(|cx| {
                            for action in session.tray.try_iter() {
                                session.handle(action);
                                match action {
                                    Action::Show => {
                                        let _ = handle
                                            .update(cx, |_, window, _| window.activate_window());
                                    }
                                    Action::Available(_) => view.update(cx, |_, cx| cx.notify()),
                                    Action::Quit => {}
                                }
                            }
                            view.update(cx, |v, cx| v.poll(cx));
                            if session.can_exit() {
                                cx.quit();
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
        });
}

fn main() {
    let model = Model::open().expect("Cannot open PomoSprig database");
    let session = Rc::new(Session::new(model, tray::start()));
    let mut focus = true;
    loop {
        show(session.clone(), focus);
        let Some(next) = session.wait_in_tray() else {
            break;
        };
        focus = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pomosprig::{
        storage::Store,
        timer::{Phase, State},
    };
    use std::sync::mpsc::{Sender, channel};

    fn setup() -> (Session, Sender<Action>) {
        let (tx, rx) = channel();
        let model = Model::new(Store::open(":memory:").unwrap(), |_| {}).unwrap();
        let session = Session::new(model, rx);
        session.handle(Action::Available(true));
        session.model.borrow_mut().set_draft("Draft");
        (session, tx)
    }

    #[test]
    fn tray_show_restores_paused_timer_and_note() {
        let (session, tx) = setup();
        let now = Instant::now();
        session.model.borrow_mut().advance(now, true);
        session
            .model
            .borrow_mut()
            .advance(now + Duration::from_secs(15), true);
        session.tick_hidden(now + Duration::from_secs(2000));
        tx.send(Action::Show).unwrap();
        assert_eq!(session.wait_in_tray(), Some(true));
        let model = session.model.borrow();
        assert_eq!(model.timer.state, State::Paused);
        assert_eq!(model.timer.left(now).as_secs(), 1485);
        assert_eq!(model.draft(), "Draft");
    }

    #[test]
    fn hidden_completion_saves_before_tray_quit() {
        let (session, tx) = setup();
        let now = Instant::now();
        session.model.borrow_mut().advance(now, true);
        session.tick_hidden(now + Duration::from_secs(1500));
        assert_eq!(session.model.borrow().draft(), "Draft");
        tx.send(Action::Quit).unwrap();
        assert_eq!(session.wait_in_tray(), None);
        let model = session.model.borrow();
        assert_eq!(model.timer.phase, Phase::Short);
        let entries = &model.data.history[0].entries;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].note.as_deref(), Some("Draft"));
    }

    #[test]
    fn losing_tray_restores_without_focus_or_exit() {
        let (session, tx) = setup();
        tx.send(Action::Available(false)).unwrap();
        assert_eq!(session.wait_in_tray(), Some(false));
        assert!(!session.can_exit());
    }
}
