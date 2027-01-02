use crate::{
    Session,
    note::{self, Note},
    theme::AppColors,
};
use gpui::{
    BoxShadow, ClickEvent, Context, Div, Entity, SharedString, Window, div, point, prelude::*, px,
    rgb,
};
use gpui_component::ActiveTheme;
use gpui_component::{
    input::{Input, InputEvent, InputState, SelectAll},
    tooltip::Tooltip,
};
use pomosprig::{
    app::{Mode, Model, wall_now},
    config::{display, duration},
    richtext::{RichText, Style},
    storage::{Entry, local_time},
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
    notes: Vec<Note>,
    time: Option<[Entity<InputState>; 2]>,
    form: Option<PauseForm>,
    expanded: Option<String>,
    seconds: [u64; 3],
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
const CLOCK_SIZE: gpui::Pixels = px(42.);
const CLOCK_HEIGHT: gpui::Pixels = px(68.);
const EMPTY_PART: &str = "00";

/// Minutes and seconds around a fixed colon, shared by the running and editable clocks.
fn clock(minutes: impl IntoElement, seconds: impl IntoElement) -> Div {
    div()
        .flex()
        .justify_center()
        .max_w_full()
        .h(CLOCK_HEIGHT)
        .line_height(CLOCK_HEIGHT)
        .text_size(CLOCK_SIZE)
        .child(minutes)
        .child(":")
        .child(seconds)
}
/// One number of the ready clock. Clicking selects it so typing replaces it.
fn clock_part(
    id: &'static str,
    input: &Entity<InputState>,
    w: &Window,
    cx: &Context<View>,
) -> gpui::Stateful<Div> {
    // The input scrolls unless it has more than 10px after its text. Let that space overflow.
    const TAIL: gpui::Pixels = px(12.);
    let mut text = input.read(cx).value();
    if text.is_empty() {
        text = EMPTY_PART.into();
    }
    let run = w.text_style().to_run(text.len());
    let width = w
        .text_system()
        .shape_line(text, CLOCK_SIZE, &[run], None)
        .width;
    div()
        .id(id)
        .flex_none()
        .w(width)
        .rounded_md()
        .hover(|s| s.bg(cx.theme().popover))
        .tooltip(move |w, cx| Tooltip::new(format!("Click to edit {id}")).build(w, cx))
        .on_click(|_, w, cx| w.dispatch_action(Box::new(SelectAll), cx))
        .child(
            Input::new(input)
                .appearance(false)
                .w(width + TAIL)
                .min_h(CLOCK_HEIGHT)
                .p_0()
                .line_height(CLOCK_HEIGHT)
                .text_size(CLOCK_SIZE),
        )
}
/// The edited time, with missing digits filled by zeros.
fn typed_time(inputs: &[Entity<InputState>; 2], cx: &gpui::App) -> String {
    // SharedString ignores padding, so format plain strings.
    let [minutes, seconds] = inputs.each_ref().map(|i| i.read(cx).value().to_string());
    format!("{minutes:0>2}:{seconds:0>2}")
}
/// One line about a completed session. The date is left out for today.
fn summary(entry: &Entry) -> gpui::StyledText {
    let format = |wall, format| local_time(wall, format).unwrap_or_default();
    let day = format(entry.finished, "%Y-%m-%d");
    let mut text = format!("Last: {} · ", display(entry.seconds as u64));
    if day != format(wall_now(), "%Y-%m-%d") {
        text += &format!("{day} ");
    }
    text += &format!(
        "{} – {}",
        format(entry.started, "%H:%M"),
        format(entry.finished, "%H:%M")
    );
    let mut note = RichText::default();
    if let Some(markdown) = &entry.note {
        text += " · ";
        note = RichText::from_markdown(markdown).flattened();
    }
    note::styled(&text, &note)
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
            seconds: [0; 3],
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
        let value = model.countdown.input.clone();
        drop(model);
        if let Some(inputs) = &self.time
            && typed_time(inputs, cx) != value
        {
            self.refresh_time(w, cx);
        }
        w.refresh();
    }
    fn inputs(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.notes.is_empty() {
            for mode in Mode::ALL {
                let note = Note::new(self.session.model.borrow().draft(mode), w, cx);
                cx.subscribe(&note.input, move |v, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        v.notes[mode as usize].sync(cx);
                        v.save_note(mode);
                        cx.notify();
                    }
                })
                .detach();
                // Cursor movement and text composed by an input method send no change event.
                cx.observe(&note.input, move |v, _, cx| {
                    if v.notes[mode as usize].sync(cx) {
                        cx.notify();
                    }
                })
                .detach();
                self.notes.push(note);
            }
        }
        if self.session.model.borrow().countdown.state != State::Ready {
            self.time = None;
        } else if self.time.is_none() {
            self.refresh_time(w, cx);
        }
    }
    #[cfg(test)]
    pub fn note(&self, mode: Mode) -> &Note {
        &self.notes[mode as usize]
    }
    fn save_note(&self, mode: Mode) {
        let markdown = self.notes[mode as usize].markdown();
        self.session.model.borrow_mut().set_draft(mode, markdown);
    }
    fn format_note(&mut self, mode: Mode, style: Style, w: &mut Window, cx: &mut Context<Self>) {
        let note = &mut self.notes[mode as usize];
        if note.toggle(style, cx) {
            self.save_note(mode);
        }
        let input = &self.notes[mode as usize].input;
        input.update(cx, |input, cx| input.focus(w, cx));
        cx.notify();
    }
    fn note_field(&self, mode: Mode, cx: &Context<Self>) -> Div {
        let note = &self.notes[mode as usize];
        let active = note.active();
        let mut toolbar = row().justify_start().gap_1();
        for (id, style, label) in [
            ("bold", Style::BOLD, "Bold (Ctrl+B)"),
            ("italic", Style::ITALIC, "Italic (Ctrl+I)"),
            ("strikethrough", Style::STRIKETHROUGH, "Strikethrough"),
        ] {
            let button = button(id, "", active.contains(style), cx, move |v, w, cx| {
                v.format_note(mode, style, w, cx)
            });
            toolbar = toolbar.child(icon_only(button, label));
        }
        column()
            .flex_grow()
            .flex_shrink_0()
            .key_context("Note")
            .on_action(
                cx.listener(move |v, _: &note::Bold, w, cx| {
                    v.format_note(mode, Style::BOLD, w, cx)
                }),
            )
            .on_action(cx.listener(move |v, _: &note::Italic, w, cx| {
                v.format_note(mode, Style::ITALIC, w, cx)
            }))
            .child(toolbar)
            .child(
                Input::new(&note.input)
                    .flex_grow()
                    .flex_shrink_0()
                    .font_family(note::font_family(cx))
                    .bg(cx.theme().popover),
            )
    }
    fn time_parts(&self) -> [String; 2] {
        let m = self.session.model.borrow();
        let (minutes, seconds) = m.countdown.input.split_once(':').unwrap_or_default();
        [minutes.to_owned(), seconds.to_owned()]
    }
    // Show the model's time in the editors, restoring any missing zeros.
    fn sync_time(&self, w: &mut Window, cx: &mut Context<Self>) {
        for (input, value) in self.time.iter().flatten().zip(self.time_parts()) {
            if input.read(cx).value().as_ref() != value {
                input.update(cx, |state, cx| state.set_value(value, w, cx));
            }
        }
    }
    // Replace the editors after a preset or stop. Ignore delayed events from retired editors.
    fn refresh_time(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let [minutes, seconds] = self.time_parts();
        let inputs = [(minutes, 4, u32::MAX), (seconds, 2, 59)].map(|(value, digits, max)| {
            cx.new(|cx| {
                InputState::new(w, cx)
                    .placeholder(EMPTY_PART)
                    .default_value(value)
                    .validate(move |text, _| {
                        text.len() <= digits
                            && text.bytes().all(|b| b.is_ascii_digit())
                            && text.parse::<u32>().is_ok_and(|n| n <= max)
                    })
            })
        });
        for input in &inputs {
            cx.subscribe_in(input, w, |v, input, event: &InputEvent, w, cx| {
                let Some(inputs) = v.time.as_ref().filter(|t| t.contains(input)) else {
                    return;
                };
                match event {
                    InputEvent::Change => {
                        let time = typed_time(inputs, cx);
                        v.session.model.borrow_mut().edit_time(time);
                        cx.notify();
                    }
                    InputEvent::Focus => w.dispatch_action(Box::new(SelectAll), cx),
                    InputEvent::Blur => v.sync_time(w, cx),
                    InputEvent::PressEnter { .. } => w.blur(),
                }
            })
            .detach();
        }
        self.time = Some(inputs);
    }
    pub fn poll(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let mut m = self.session.model.borrow_mut();
        let before = Mode::ALL.map(|mode| m.state(mode));
        let error = m.error.clone();
        m.maintain(now, wall_now());
        let seconds = Mode::ALL.map(|mode| m.clock(mode, now));
        if self
            .form
            .as_ref()
            .is_some_and(|f| m.run_id(f.mode) != Some(f.id.as_str()))
        {
            self.form = None;
            cx.notify();
        }
        if before != Mode::ALL.map(|mode| m.state(mode))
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
    fn timer_page(&self, mode: Mode, w: &Window, cx: &Context<Self>) -> Div {
        let m = self.session.model.borrow();
        let state = m.state(mode);
        let ready = state == State::Ready;
        let mut presets = row().flex_wrap();
        let mut body = column().items_center().flex_grow().flex_shrink_0();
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
                    body = {
                        let [minutes, seconds] = self.time.as_ref().unwrap();
                        let next = seconds.clone();
                        body.child(clock(
                            clock_part("minutes", minutes, w, cx).on_key_down(
                                move |e: &gpui::KeyDownEvent, w, cx| {
                                    if e.keystroke.key_char.as_deref() == Some(":") {
                                        next.update(cx, |input, cx| input.focus(w, cx));
                                    }
                                },
                            ),
                            clock_part("seconds", seconds, w, cx),
                        ))
                    };

                    if let Err(e) = duration(&m.countdown.input) {
                        body = body.child(div().text_color(cx.theme().danger).child(e.to_string()));
                    }
                }
            }
            Mode::Stopwatch => {}
        }
        if mode != Mode::Countdown || !ready {
            let time = display(m.clock(mode, Instant::now()));
            let (minutes, seconds) = time.split_once(':').unwrap();
            body = body.child(clock(minutes.to_owned(), seconds.to_owned()));
        }
        let action = match state {
            State::Ready => "Start",
            State::Paused => "Resume",
            // The stopwatch can only be stopped, so Start stays in place but disabled.
            State::Running(_) if mode == Mode::Stopwatch => "Start",
            State::Running(_) => "Pause",
        };
        let blocker = m.running().filter(|&r| r != mode);
        let enabled = blocker.is_none()
            && (mode != Mode::Stopwatch || ready)
            && !m.needs_retry()
            && (mode != Mode::Countdown || !ready || duration(&m.countdown.input).is_ok());
        let can_stop = match mode {
            Mode::Pomodoro => !m.timer.editable() || m.timer.completed > 0,
            Mode::Countdown | Mode::Stopwatch => !ready,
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
                    control("stop", "Stop", false, can_stop, cx, move |v, w, cx| {
                        v.change(|m| m.stop(mode, Instant::now(), wall_now()));
                        if mode == Mode::Countdown {
                            v.refresh_time(w, cx);
                        }
                    })
                    .flex_1(),
                ),
        );
        if let Some(other) = blocker {
            body = body.child(format!("{} to use this timer.", other.yield_hint()));
        }
        if mode != Mode::Pomodoro || m.timer.phase == Phase::Focus {
            if let Some(entry) = m.latest(mode) {
                body = body.child(
                    div()
                        .w_full()
                        .truncate()
                        .font_family(note::font_family(cx))
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(summary(entry)),
                );
            }
            body = body.child(self.note_field(mode, cx));
        }
        body
    }
    fn history(&self, cx: &Context<Self>) -> Div {
        let m = self.session.model.borrow();
        let mut body = column();
        if m.history.is_empty() {
            return body.child("Finish a session to see it here.");
        }
        for day in &m.history {
            let date = day.date.clone();
            let open = self.expanded.as_ref() == Some(&date);
            body = body.child(button(
                &date.clone(),
                &format!(
                    "{date} · Focus {} · Timer {} · Stopwatch {}",
                    display(day.focus as u64),
                    display(day.countdown as u64),
                    display(day.stopwatch as u64)
                ),
                open,
                cx,
                move |v, _, _| v.expanded = (!open).then(|| date.clone()),
            ));
            if open {
                for entry in &day.entries {
                    let label = entry.mode.label();
                    let timestamp =
                        |wall| local_time(wall, "%Y-%m-%d %H:%M:%S").unwrap_or_default();
                    let details = format!(
                        "{label} · {}\n{} – {}",
                        display(entry.seconds as u64),
                        timestamp(entry.started),
                        timestamp(entry.finished),
                    );
                    let note = entry.note.as_deref().map(RichText::from_markdown);
                    body = body.child(
                        div()
                            .rounded_md()
                            .p_2()
                            .bg(cx.theme().popover)
                            .child(details)
                            .children(note.map(|text| {
                                div()
                                    .font_family(note::font_family(cx))
                                    .child(note::styled("", &text))
                            })),
                    );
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
        "Stopwatch" => Some("stopwatch"),
        "Pomodoro" => Some("tomato"),
        "History" => Some("history"),
        "start" if label == "Pause" => Some("player-pause"),
        "start" => Some("player-play"),
        "stop" => Some("player-stop"),
        "reload" => Some("rotate-clockwise"),
        "sound-on" => Some("volume"),
        "sound-off" => Some("volume-off"),
        "bold" => Some("bold"),
        "italic" => Some("italic"),
        "strikethrough" => Some("strikethrough"),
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
/// A square button that explains itself on hover and leaves the focus in place when clicked.
fn icon_only(button: gpui::Stateful<Div>, label: &'static str) -> gpui::Stateful<Div> {
    button
        .size(px(28.))
        .px_0()
        .on_mouse_down(gpui::MouseButton::Left, |_, w, _| w.prevent_default())
        .tooltip(move |w, cx| Tooltip::new(label).build(w, cx))
}
impl Render for View {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.inputs(w, cx);
        let m = self.session.model.borrow();
        let sound = m.settings.config.sound;
        let idle = m.idle();
        let retry = m.needs_retry();
        let mut footer = None;
        // Fill the window so that the note can take the remaining height. Scroll when it is small.
        let mut layout = column()
            .flex_grow()
            .flex_shrink_0()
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
                (Page::Timer(Mode::Stopwatch), "Stopwatch"),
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
            let settings = row().justify_end().px_3().pb_3().child(icon_only(
                control("reload", "", false, idle, cx, |v, w, cx| v.reload(w, cx)),
                if idle {
                    "Reload config"
                } else {
                    "Reload config when all timers are idle"
                },
            ));
            let (id, label) = if sound {
                ("sound-on", "Mute sounds")
            } else {
                ("sound-off", "Enable sounds")
            };
            footer = Some(settings.child(icon_only(
                button(id, "", false, cx, |v, _, _| v.change(Model::sound)),
                label,
            )));
            layout = layout.child(nav);
            if retry {
                layout = layout.child(button("retry", "Retry save", true, cx, |v, _, _| {
                    v.change(Model::retry)
                }));
            }
            layout = layout.child(match self.page {
                Page::Timer(m) => self.timer_page(m, w, cx),
                Page::History => self.history(cx),
            });
        }
        div()
            .flex()
            .flex_col()
            .tab_group()
            .size_full()
            .bg(cx.theme().background)
            .capture_key_down(cx.listener(|v, e: &gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" && v.form.take().is_some() {
                    cx.notify();
                }
            }))
            .child(
                div()
                    .id("scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(layout),
            )
            .children(footer)
    }
}
