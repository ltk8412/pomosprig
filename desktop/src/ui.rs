use crate::{Session, theme::AppColors};
use gpui::{
    BoxShadow, ClickEvent, Context, Div, Entity, SharedString, Window, div, point, prelude::*, px,
    rgb,
};
use gpui_component::ActiveTheme;
use gpui_component::{
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};
use pomosprig::{
    app::{Mode, Model, wall_now},
    config::{display, duration},
    storage::local_time,
    theme::Palette,
    timer::{Phase, State},
};
use std::{rc::Rc, time::Instant};
#[derive(PartialEq, Clone, Copy)]
enum Page {
    Timer(Mode),
    History,
}
struct PauseForm {
    mode: Mode,
    id: String,
    reason: Entity<InputState>,
}
pub struct View {
    session: Rc<Session>,
    page: Page,
    notes: Vec<Entity<InputState>>,
    time: Option<Entity<InputState>>,
    form: Option<PauseForm>,
    expanded: Option<String>,
    seconds: [u64; 2],
}
fn button<F: Fn(&mut View, &mut Window, &mut Context<View>) + 'static>(
    id: &str,
    label: &str,
    primary: bool,
    cx: &Context<View>,
    f: F,
) -> gpui::Stateful<Div> {
    control(id, label, primary, true, cx, f)
}
fn row() -> Div {
    div().flex().items_center().justify_center().gap_2()
}
fn column() -> Div {
    div().flex().flex_col().gap_2().w_full()
}
impl View {
    pub fn new(session: Rc<Session>) -> Self {
        Self {
            session,
            page: Page::Timer(Mode::Pomodoro),
            notes: vec![],
            time: None,
            form: None,
            expanded: None,
            seconds: [0; 2],
        }
    }
    pub fn close_to_tray(&self, window: &Window, _cx: &gpui::App) -> bool {
        if self.session.online.get() {
            true
        } else {
            window.minimize_window();
            false
        }
    }
    fn change(&self, apply: impl FnOnce(&mut Model) -> anyhow::Result<()>) {
        let mut m = self.session.model.borrow_mut();
        let result = apply(&mut m);
        m.report(result);
    }
    fn reload(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut model = self.session.model.borrow_mut();
        if let Err(error) = model.reload() {
            model.report(Err(error));
            return;
        }
        model.report(Ok(()));
        crate::theme::apply(model.settings.config.theme.colors, cx);
        if let Some(input) = &self.time
            && input.read(cx).value().as_ref() != model.countdown.input
        {
            let value = model.countdown.input.clone();
            drop(model);
            input.update(cx, |state, cx| state.set_value(value, w, cx));
        }
        w.refresh();
    }
    fn inputs(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.notes.is_empty() {
            for mode in [Mode::Pomodoro, Mode::Countdown] {
                let text = self.session.model.borrow().draft(mode).to_owned();
                let input = cx.new(|cx| {
                    InputState::new(w, cx)
                        .placeholder("Session note")
                        .default_value(text)
                });
                cx.subscribe(&input, move |v, input, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        v.session
                            .model
                            .borrow_mut()
                            .set_draft(mode, input.read(cx).value().to_string());
                    }
                })
                .detach();
                self.notes.push(input);
            }
        }
        if self.session.model.borrow().countdown.state != State::Ready {
            self.time = None;
        } else if self.time.is_none() {
            self.refresh_time(w, cx);
        }
    }
    // Replace the editor after a preset or reload. Ignore delayed events from retired editors.
    fn refresh_time(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let value = self.session.model.borrow().countdown.input.clone();
        let input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("Minutes:seconds")
                .default_value(value)
        });
        cx.subscribe(&input, |v, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) && v.time.as_ref() == Some(&input) {
                v.session
                    .model
                    .borrow_mut()
                    .edit_time(input.read(cx).value().to_string());
                cx.notify();
            }
        })
        .detach();
        self.time = Some(input);
    }
    pub fn poll(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let mut m = self.session.model.borrow_mut();
        let before = [m.timer.state, m.countdown.state];
        let error = m.error.clone();
        m.maintain(now, wall_now());
        let seconds = [Mode::Pomodoro, Mode::Countdown]
            .map(|mode| m.left(mode, now).as_secs_f64().ceil() as u64);
        if self
            .form
            .as_ref()
            .is_some_and(|f| m.run_id(f.mode) != Some(f.id.as_str()))
        {
            self.form = None;
            cx.notify();
        }
        if before != [m.timer.state, m.countdown.state]
            || seconds != self.seconds
            || error != m.error
        {
            self.seconds = seconds;
            cx.notify();
        }
    }
    fn action(&mut self, mode: Mode, w: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.session.model.borrow().state(mode), State::Running(_)) {
            let id = self.session.model.borrow().run_id(mode).unwrap().to_owned();
            let reason = cx.new(|cx| InputState::new(w, cx).placeholder("Reason for pausing"));
            cx.subscribe(&reason, |_, _, _: &InputEvent, cx| cx.notify())
                .detach();
            reason.update(cx, |input, cx| input.focus(w, cx));
            self.form = Some(PauseForm { mode, id, reason });
        } else {
            self.change(|m| m.start(mode, Instant::now(), wall_now()));
        }
    }
    fn confirm(&mut self, cx: &Context<Self>) {
        if let Some(f) = &self.form {
            let result = self.session.model.borrow_mut().pause(
                f.mode,
                &f.id,
                &f.reason.read(cx).value(),
                Instant::now(),
                wall_now(),
            );
            if result.is_ok() {
                self.form = None;
            }
            self.session.model.borrow_mut().report(result);
        }
    }
    fn timer_page(&self, mode: Mode, cx: &Context<Self>) -> Div {
        let m = self.session.model.borrow();
        let state = m.state(mode);
        let ready = state == State::Ready;
        let mut presets = row().flex_wrap();
        let mut body = column().items_center();
        match mode {
            Mode::Pomodoro => {
                for (i, p) in m.settings.config.pomodoro_presets.iter().enumerate() {
                    let name = p.name.clone();
                    let selected = m.timer.profile.name == p.name;
                    presets = presets.child(control(
                        &format!("p{i}"),
                        &p.name,
                        selected,
                        m.timer.editable(),
                        cx,
                        move |v, _, _| v.change(|m| m.select(&name)),
                    ));
                }
                let phase = match m.timer.phase {
                    Phase::Focus => "Focus",
                    Phase::Short => "Short break",
                    Phase::Long => "Long break",
                };
                let index = u64::from(m.timer.completed) + u64::from(m.timer.phase != Phase::Short);
                body =
                    body.child(presets)
                        .child(div().text_color(cx.theme().muted_foreground).child(format!(
                            "{phase} · {index} / {}",
                            u64::from(m.timer.profile.breaks) + 1
                        )));
                if !m.timer.editable() && m.timer.profile != *m.settings.config.active() {
                    body = body.child("Preset change applies at the next focus session");
                }
            }
            Mode::Countdown => {
                for (i, p) in m.settings.config.timer_presets.iter().enumerate() {
                    let p = p.clone();
                    let label = p.name.clone();
                    let selected = m.countdown.preset.as_ref() == Some(&label);
                    presets = presets.child(control(
                        &format!("t{i}"),
                        &label,
                        selected,
                        ready,
                        cx,
                        move |v, w, cx| {
                            v.session
                                .model
                                .borrow_mut()
                                .countdown
                                .edit(display(p.time.as_secs()), Some(p.name.clone()));
                            v.refresh_time(w, cx);
                        },
                    ));
                }
                body = body.child(presets);
                if ready {
                    body = body
                        .child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child("Initial time (minutes:seconds)"),
                        )
                        .child(Input::new(self.time.as_ref().unwrap()).bg(cx.theme().popover));
                    if let Err(e) = duration(&m.countdown.input) {
                        body = body.child(div().text_color(cx.theme().danger).child(e.to_string()));
                    }
                }
            }
        }
        if mode == Mode::Pomodoro || !ready {
            body = body.child(div().text_size(px(42.)).child(display(
                m.left(mode, Instant::now()).as_secs_f64().ceil() as u64,
            )));
        }
        let action = match state {
            State::Ready => "Start",
            State::Paused => "Resume",
            State::Running(_) => "Pause",
        };
        let blocked = matches!(m.state(mode.other()), State::Running(_));
        let enabled = !blocked
            && !m.needs_retry()
            && (mode != Mode::Countdown || !ready || duration(&m.countdown.input).is_ok());
        let (end_id, end_label, can_end) = match mode {
            Mode::Pomodoro => ("stop", "Stop", !m.timer.editable() || m.timer.completed > 0),
            Mode::Countdown => ("reset", "Reset", true),
        };
        body = body.child(
            row()
                .w_full()
                .child(
                    control("start", action, true, enabled, cx, move |v, w, cx| {
                        v.action(mode, w, cx)
                    })
                    .flex_1(),
                )
                .child(
                    control(end_id, end_label, false, can_end, cx, move |v, w, cx| {
                        v.change(|m| m.reset(mode, wall_now()));
                        if mode == Mode::Countdown {
                            v.refresh_time(w, cx);
                        }
                    })
                    .flex_1(),
                ),
        );
        if blocked {
            body = body.child(format!("Pause {} to use this timer.", mode.other().label()));
        }
        if mode == Mode::Countdown || m.timer.phase == Phase::Focus {
            body = body.child(Input::new(&self.notes[mode as usize]).bg(cx.theme().popover));
        }
        body
    }
    fn history(&self, cx: &Context<Self>) -> Div {
        let m = self.session.model.borrow();
        let mut body = column();
        if m.history.is_empty() {
            return body.child("Finish a focus session or countdown to see it here.");
        }
        for day in &m.history {
            let date = day.date.clone();
            let open = self.expanded.as_ref() == Some(&date);
            body = body.child(button(
                &date.clone(),
                &format!(
                    "{date} · Focus {} · Timer {}",
                    display(day.focus as u64),
                    display(day.countdown as u64)
                ),
                open,
                cx,
                move |v, _, _| v.expanded = (!open).then(|| date.clone()),
            ));
            if open {
                for entry in &day.entries {
                    let label = if entry.timer { "Timer" } else { "Pomodoro" };
                    let timestamp =
                        |wall| local_time(wall, "%Y-%m-%d %H:%M:%S").unwrap_or_default();
                    body = body.child(div().rounded_md().p_2().bg(cx.theme().popover).child(
                        format!(
                            "{label} · {}\n{} – {}\n{}",
                            display(entry.seconds as u64),
                            timestamp(entry.started),
                            timestamp(entry.finished),
                            entry.note.as_deref().unwrap_or("")
                        ),
                    ));
                }
            }
        }
        body
    }
}
// Separate the ring from the fill with a gap in the page color, so that it stays
// visible when both have similar brightness. It fits the 4 px gap between tabs.
fn focus_ring(p: Palette) -> Vec<BoxShadow> {
    [(3., p.focus_ring), (1., p.background)]
        .map(|(spread, color)| BoxShadow {
            color: rgb(color.0).into(),
            offset: point(px(0.), px(0.)),
            // GPUI draws nothing at zero blur. This is small enough to look solid.
            blur_radius: px(0.1),
            spread_radius: px(spread),
        })
        .into()
}
fn control<F: Fn(&mut View, &mut Window, &mut Context<View>) + 'static>(
    id: &str,
    label: &str,
    primary: bool,
    enabled: bool,
    cx: &Context<View>,
    f: F,
) -> gpui::Stateful<Div> {
    let icon = match id {
        "Timer" => Some("clock"),
        "Pomodoro" => Some("tomato"),
        "History" => Some("history"),
        "start" if label == "Pause" => Some("player-pause"),
        "start" => Some("player-play"),
        "stop" => Some("player-stop"),
        "reset" | "reload" => Some("rotate-clockwise"),
        "sound-on" => Some("volume"),
        "sound-off" => Some("volume-off"),
        _ => None,
    };
    let p = cx.global::<AppColors>().0;
    let (background, foreground, hover) = if !enabled {
        (
            p.disabled_background,
            p.disabled_text,
            p.disabled_background,
        )
    } else if primary {
        (p.primary_background, p.primary_text, p.primary_hover)
    } else {
        (p.control_background, p.control_text, p.control_hover)
    };
    let color = rgb(foreground.0);
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .id(SharedString::from(id.to_owned()))
        .rounded_md()
        .px(px(9.))
        .py(px(5.))
        .text_size(px(13.))
        .bg(rgb(background.0))
        .text_color(color)
        .when_some(icon, |b, name| {
            b.child(gpui::svg().path(name).size(px(16.)).text_color(color))
        })
        .when(!label.is_empty(), |b| b.child(label.to_owned()))
        .when(enabled, |b| {
            b.cursor_pointer()
                .tab_index(0)
                .focus(|s| s.shadow(focus_ring(p)))
                .hover(|s| s.bg(rgb(hover.0)))
                .on_click(cx.listener(move |v, _: &ClickEvent, w, cx| {
                    f(v, w, cx);
                    cx.notify()
                }))
        })
}
impl Render for View {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.inputs(w, cx);
        let m = self.session.model.borrow();
        let sound = m.settings.config.sound;
        let idle = m.idle();
        let retry = m.needs_retry();
        let mut layout = column()
            .p_3()
            .text_size(px(14.))
            .text_color(cx.theme().foreground);
        for msg in [&m.config_warning, &m.error].into_iter().flatten() {
            layout = layout.child(div().text_color(cx.theme().danger).child(msg.clone()));
        }
        drop(m);
        if let Some(f) = &self.form {
            layout = layout
                .child(format!("Pause {}", f.mode.label()))
                .child(Input::new(&f.reason).bg(cx.theme().popover))
                .child(
                    row()
                        .child(control(
                            "confirm",
                            "Confirm pause",
                            true,
                            !f.reason.read(cx).value().trim().is_empty(),
                            cx,
                            |v, _, cx| v.confirm(cx),
                        ))
                        .child(button("cancel", "Cancel", false, cx, |v, _, _| {
                            v.form = None
                        })),
                );
        } else {
            let mut nav = row().gap_1();
            for (page, label) in [
                (Page::Timer(Mode::Pomodoro), "Pomodoro"),
                (Page::Timer(Mode::Countdown), "Timer"),
                (Page::History, "History"),
            ] {
                nav = nav.child(button(
                    label,
                    label,
                    self.page == page,
                    cx,
                    move |v, _, _| v.page = page,
                ));
            }
            nav = nav.child(
                control("reload", "", false, idle, cx, |v, w, cx| {
                    v.reload(w, cx);
                })
                .size(px(28.))
                .px_0()
                .on_mouse_down(gpui::MouseButton::Left, |_, w, _| w.prevent_default())
                .tooltip(move |w, cx| {
                    Tooltip::new(if idle {
                        "Reload config"
                    } else {
                        "Reload config when both timers are idle"
                    })
                    .build(w, cx)
                }),
            );
            nav = nav.child(
                button(
                    if sound { "sound-on" } else { "sound-off" },
                    "",
                    false,
                    cx,
                    |v, _, _| v.change(Model::sound),
                )
                .size(px(28.))
                .px_0()
                .tooltip(move |w, cx| {
                    Tooltip::new(if sound {
                        "Mute sounds"
                    } else {
                        "Enable sounds"
                    })
                    .build(w, cx)
                }),
            );
            layout = layout.child(nav);
            if retry {
                layout = layout.child(button("retry", "Retry save", true, cx, |v, _, _| {
                    v.change(Model::retry)
                }));
            }
            layout = layout.child(match self.page {
                Page::Timer(m) => self.timer_page(m, cx),
                Page::History => self.history(cx),
            });
        }
        div()
            .id("scroll")
            .tab_group()
            .size_full()
            .bg(cx.theme().background)
            .overflow_y_scroll()
            .capture_key_down(cx.listener(|v, e: &gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" && v.form.take().is_some() {
                    cx.notify();
                }
            }))
            .child(layout)
    }
}
