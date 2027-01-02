// Release builds open no console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod note;
mod platform;
mod theme;
mod ui;
use gpui::{
    App, Application, Bounds, Entity, Pixels, PlatformDisplay, Timer, Window, WindowBounds,
    WindowHandle, WindowOptions, prelude::*, px, size,
};
use gpui_component::Root;
use platform::Action;
use pomosprig::{
    app::Model,
    config::{APP_ID, APP_NAME},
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
    /// The window height that fits the screen used last.
    height: Cell<Option<Pixels>>,
}

impl Session {
    fn new(model: Model, tray: Receiver<Action>) -> Self {
        Self {
            model: RefCell::new(model),
            tray,
            online: Cell::new(false),
            quitting: Cell::new(false),
            height: Cell::new(None),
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
        if !self.quitting.get() {
            return false;
        }
        let mut model = self.model.borrow_mut();
        if let Err(e) = model.quit(Instant::now(), pomosprig::app::wall_now()) {
            model.error = Some(format!("Could not quit: {e:#}"));
            self.quitting.set(false);
            return false;
        }
        true
    }

    fn tick_hidden(&self, now: Instant) {
        self.model
            .borrow_mut()
            .maintain(now, pomosprig::app::wall_now());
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

const WIDTH: Pixels = px(400.);
/// Used when no screen is detected.
const DEFAULT_HEIGHT: Pixels = px(480.);

fn window_height(display: &dyn PlatformDisplay) -> Pixels {
    display.bounds().size.height * 0.8
}

/// The height for the screen that the window is on.
fn fitted_height(window: &Window, cx: &App) -> Option<Pixels> {
    if !matches!(window.window_bounds(), WindowBounds::Windowed(_)) {
        return None;
    }
    let height = window_height(window.display(cx)?.as_ref());
    // GPUI divides Wayland screen sizes by the scale rounded up to a whole number.
    let scale = window.scale_factor();
    Some(if cx.compositor_name() == "Wayland" {
        height * (scale.ceil() / scale)
    } else {
        height
    })
}

fn open(
    session: &Rc<Session>,
    focus: bool,
    height: Pixels,
    cx: &mut App,
) -> (Entity<View>, WindowHandle<Root>) {
    let view = cx.new(|_| View::new(session.clone()));
    let root = view.clone();
    let bounds = Bounds::centered(None, size(WIDTH, height), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        focus,
        app_id: Some(APP_ID.into()),
        ..Default::default()
    };
    let handle = cx
        .open_window(options, move |window, cx| {
            window.set_window_title(APP_NAME);
            let closing = root.clone();
            window.on_window_should_close(cx, move |window, cx| {
                closing.read(cx).close_to_tray(window, cx)
            });
            cx.new(|cx| Root::new(root, window, cx))
        })
        .expect("Cannot open PomoSprig");
    (view, handle)
}

fn show(session: Rc<Session>, focus: bool) {
    Application::new()
        .with_assets(icons::Icons)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            note::init(cx);
            theme::apply(session.model.borrow().settings.config.theme.colors, cx);

            cx.spawn(async move |cx| {
                // Wayland reports the screens just after the event loop starts.
                for _ in 0..20 {
                    if !matches!(cx.update(|cx| cx.displays().is_empty()), Ok(true)) {
                        break;
                    }
                    Timer::after(Duration::from_millis(10)).await;
                }
                let opened = cx.update(|cx| {
                    let tallest = (cx.displays().iter())
                        .map(|display| window_height(display.as_ref()))
                        .reduce(Pixels::max);
                    let height = session.height.get().or(tallest).unwrap_or(DEFAULT_HEIGHT);
                    (height, open(&session, focus, height, cx))
                });
                let Ok((height, (mut view, mut handle))) = opened else {
                    return;
                };
                // The screen and its scale are known once the window is visible. Ticks left to
                // wait for two equal readings:
                let mut fitting = 10;
                let mut fitted = None;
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
                            if fitting > 0 {
                                fitting -= 1;
                                let previous = fitted;
                                fitted = handle
                                    .update(cx, |_, window, cx| fitted_height(window, cx))
                                    .ok()
                                    .flatten();
                                if let Some(fit) = fitted.filter(|_| fitted == previous) {
                                    fitting = 0;
                                    session.height.set(fitted);
                                    // Growing in place could leave the screen. A new window is
                                    // placed for its size.
                                    if (fit - height).abs() > px(1.) {
                                        let old = handle;
                                        (view, handle) = open(&session, focus, fit, cx);
                                        let _ =
                                            old.update(cx, |_, window, _| window.remove_window());
                                    }
                                }
                            }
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
    let dirs = platform::dirs().expect("Cannot locate PomoSprig folders");
    let model = Model::open(&dirs, platform::audio()).expect("Cannot open PomoSprig database");
    let session = Rc::new(Session::new(model, platform::start_tray()));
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

    use pomosprig::{
        app::{Mode::Pomodoro, wall_now},
        config::Settings,
    };
    fn setup() -> (Session, Sender<Action>) {
        let (tx, rx) = channel();
        let tmp = tempfile::tempdir().unwrap();
        let (settings, warning) = Settings::open(tmp.path().join("config.yaml"));
        assert!(warning.is_none());
        let model = Model::new(Store::open(":memory:").unwrap(), settings, |_| {}).unwrap();
        let session = Session::new(model, rx);
        session.handle(Action::Available(true));
        session
            .model
            .borrow_mut()
            .set_draft(Pomodoro, "Draft".into());
        (session, tx)
    }

    #[test]
    fn tray_show_restores_paused_timer_and_note() {
        let (session, tx) = setup();
        let now = Instant::now();
        session
            .model
            .borrow_mut()
            .start(Pomodoro, now, wall_now())
            .unwrap();
        let id = session.model.borrow().run_id(Pomodoro).unwrap().to_owned();
        session
            .model
            .borrow_mut()
            .pause(
                Pomodoro,
                &id,
                "Call",
                now + Duration::from_secs(15),
                wall_now(),
            )
            .unwrap();
        session.tick_hidden(now + Duration::from_secs(2000));
        tx.send(Action::Show).unwrap();
        assert_eq!(session.wait_in_tray(), Some(true));
        let model = session.model.borrow();
        assert_eq!(model.timer.state, State::Paused);
        assert_eq!(model.timer.left(now).as_secs(), 1485);
        assert_eq!(model.draft(Pomodoro), "Draft");
    }

    #[test]
    fn hidden_completion_saves_before_tray_quit() {
        let (session, tx) = setup();
        let now = Instant::now();
        session
            .model
            .borrow_mut()
            .start(Pomodoro, now, wall_now())
            .unwrap();
        session.tick_hidden(now + Duration::from_secs(1500));
        {
            let model = session.model.borrow();
            assert_eq!(model.draft(Pomodoro), "Draft");
            assert_eq!(model.timer.phase, Phase::Short);
            assert!(matches!(model.timer.state, State::Running(_)));
        }
        tx.send(Action::Quit).unwrap();
        assert_eq!(session.wait_in_tray(), None);
        let model = session.model.borrow();
        let entries = &model.history[0].entries;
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
