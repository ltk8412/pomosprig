use crate::Session;
use gpui::{ClickEvent, Context, Div, Entity, SharedString, Window, div, prelude::*, px, rgb};
use gpui_component::{
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};
use pomosprig::{
    profile::Profile,
    timer::{Phase, State},
};
use std::{rc::Rc, time::Instant};

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Clock,
    Profiles,
    History,
}
struct Editor {
    id: Option<i64>,
    fields: Vec<Entity<InputState>>,
}
pub struct View {
    session: Rc<Session>,
    page: Page,
    note: Option<Entity<InputState>>,
    editor: Option<Editor>,
    saving_profile: bool,
    expanded: Option<String>,
    seconds: u64,
}
fn button<F: Fn(&mut View, &mut Window, &mut Context<View>) + 'static>(
    id: &str,
    label: &str,
    primary: bool,
    cx: &Context<View>,
    f: F,
) -> gpui::Stateful<Div> {
    let icon = match id {
        "Timer" => Some("clock"),
        "Profiles" => Some("user"),
        "History" => Some("history"),
        "start" if label == "Pause" => Some("player-pause"),
        "start" => Some("player-play"),
        "reset" => Some("rotate-clockwise"),
        "sound-on" => Some("volume"),
        "sound-off" => Some("volume-off"),
        _ => None,
    };
    let color = rgb(if primary { 0xffffff } else { 0x27483b });
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .id(SharedString::from(id.to_owned()))
        .cursor_pointer()
        .rounded_md()
        .px_2()
        .py_1()
        .text_size(px(13.))
        .bg(rgb(if primary { 0x27634d } else { 0xe5ece4 }))
        .text_color(color)
        .hover(|s| s.opacity(0.78))
        .when_some(icon, |b, name| {
            b.child(gpui::svg().path(name).size(px(16.)).text_color(color))
        })
        .when(!label.is_empty(), |b| b.child(label.to_owned()))
        .on_click(cx.listener(move |v, _: &ClickEvent, w, cx| {
            f(v, w, cx);
            cx.notify()
        }))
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
            page: Page::Clock,
            note: None,
            editor: None,
            saving_profile: false,
            expanded: None,
            seconds: 0,
        }
    }
    pub fn close_to_tray(&self, window: &Window, cx: &gpui::App) -> bool {
        if !self.session.online.get() {
            window.minimize_window();
            return false;
        }
        self.sync_note(cx);
        true
    }
    fn sync_note(&self, cx: &gpui::App) {
        if let Some(note) = &self.note {
            self.session
                .model
                .borrow_mut()
                .set_draft(&note.read(cx).value());
        }
    }
    fn restore_note(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.note.is_none() && self.session.model.borrow().timer.phase == Phase::Focus {
            let text = self.session.model.borrow().draft().to_owned();
            let input = cx.new(|cx| {
                InputState::new(w, cx)
                    .placeholder("Session note")
                    .default_value(text)
            });
            cx.subscribe(&input, |view, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    view.session
                        .model
                        .borrow_mut()
                        .set_draft(&input.read(cx).value());
                }
            })
            .detach();
            self.note = Some(input);
        }
    }
    fn advance(&mut self, toggle: bool, cx: &mut Context<Self>) {
        let now = Instant::now();
        let event = self.session.model.borrow_mut().advance(now, toggle);
        let secs = self
            .session
            .model
            .borrow()
            .timer
            .left(now)
            .as_secs_f64()
            .ceil() as u64;
        if secs != self.seconds || event.is_some() {
            self.seconds = secs;
            cx.notify()
        }
    }
    pub fn poll(&mut self, cx: &mut Context<Self>) {
        if self.session.model.borrow_mut().poll() {
            if self.saving_profile && self.session.model.borrow().error.is_none() {
                self.editor = None;
                self.page = Page::Clock;
            }
            self.saving_profile = false;
            cx.notify();
        }
        self.advance(false, cx);
    }
    fn clock(&self, cx: &Context<Self>) -> Div {
        let timer = &self.session.model.borrow().timer;
        let name = match timer.phase {
            Phase::Focus => "Focus",
            Phase::Long => "Long break",
            Phase::Short => "Short break",
        };
        let action = match timer.state {
            State::Ready => "Start",
            State::Running(_) => "Pause",
            State::Paused => "Resume",
        };
        let seconds = timer.left(Instant::now()).as_secs_f64().ceil() as u64;
        let count = u64::from(timer.profile.breaks) + 1;
        let index = match timer.phase {
            Phase::Short => u64::from(timer.completed),
            _ => u64::from(timer.completed) + 1,
        };
        let mut body = column()
            .gap_1()
            .items_center()
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(0x47745a))
                    .child(format!("{name}   ·   {index} / {count}")),
            )
            .child(div().text_size(px(48.)).line_height(px(54.)).child(format!(
                "{:02}:{:02}",
                seconds / 60,
                seconds % 60
            )))
            .child(
                row()
                    .w_full()
                    .child(
                        button("start", action, true, cx, |v, _, cx| v.advance(true, cx))
                            .flex_1()
                            .h(px(34.)),
                    )
                    .child(
                        button("reset", "Reset", false, cx, |v, _, _| {
                            v.session.model.borrow_mut().timer.reset();
                        })
                        .flex_1()
                        .h(px(34.)),
                    ),
            );
        if timer.phase == Phase::Focus
            && let Some(note) = &self.note
        {
            body = body.child(Input::new(note))
        }
        body
    }
    fn edit(&mut self, p: Profile, w: &mut Window, cx: &mut Context<Self>) {
        self.session.model.borrow_mut().error = None;
        let fields = [
            p.name,
            p.focus.to_string(),
            p.short.to_string(),
            p.long.to_string(),
            p.breaks.to_string(),
        ]
        .into_iter()
        .map(|value| cx.new(|cx| InputState::new(w, cx).default_value(value)))
        .collect();
        self.editor = Some(Editor { id: p.id, fields })
    }
    fn apply_profile(&mut self, profile: Profile) {
        if !self.session.model.borrow().busy() {
            self.saving_profile = true;
            self.session.model.borrow_mut().save(profile);
        }
    }
    fn save(&mut self, cx: &Context<Self>) {
        let Some(e) = &self.editor else { return };
        let val = |i: usize| e.fields[i].read(cx).value().to_string();
        let number = |i, name: &str| {
            val(i)
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("{name} must be a whole number ≥ 0"))
        };
        let parsed = (|| {
            let p = Profile {
                id: e.id,
                name: val(0),
                focus: number(1, "Focus")?,
                short: number(2, "Short break")?,
                long: number(3, "Long break")?,
                breaks: number(4, "Short break count")?,
            };
            p.validate().map_err(|e| e.to_string())?;
            Ok::<_, String>(p)
        })();
        match parsed {
            Ok(p) => self.apply_profile(p),
            Err(e) => self.session.model.borrow_mut().error = Some(e),
        }
    }
    fn profiles(&self, cx: &Context<Self>) -> Div {
        let mut body = column();
        if !self.session.model.borrow().timer.editable() {
            return body.child("Profiles can be changed before starting focus.");
        }
        if let Some(e) = &self.editor {
            body = body.child(
                row()
                    .child(button("save", "Save & use", true, cx, |v, _, cx| {
                        v.save(cx)
                    }))
                    .child(button("cancel", "Cancel", false, cx, |v, _, _| {
                        v.editor = None;
                        v.session.model.borrow_mut().error = None;
                    })),
            );
            for (field, label) in e.fields.iter().zip([
                "Profile name",
                "Focus (min)",
                "Short break (min)",
                "Long break (min)",
                "Short breaks before long break",
            ]) {
                body = body.child(label).child(Input::new(field));
            }
            return body;
        }
        body = body.child(button("create", "+ New profile", true, cx, |v, w, cx| {
            v.edit(
                Profile {
                    name: String::new(),
                    ..Profile::default()
                },
                w,
                cx,
            )
        }));
        for (i, p) in self.session.model.borrow().data.profiles.iter().enumerate() {
            let profile = p.clone();
            let edit = p.clone();
            body = body.child(
                row()
                    .justify_between()
                    .child(format!("{}{}", if i == 0 { "✓ " } else { "" }, p.name))
                    .when(i != 0, |r| {
                        r.child(button(
                            &format!("use{i}"),
                            "Use",
                            true,
                            cx,
                            move |v, _, _| v.apply_profile(profile.clone()),
                        ))
                    })
                    .child(button(
                        &format!("edit{i}"),
                        "Edit",
                        false,
                        cx,
                        move |v, w, cx| v.edit(edit.clone(), w, cx),
                    )),
            );
        }
        body
    }
    fn history(&self, cx: &Context<Self>) -> Div {
        let mut body = column();
        if self.session.model.borrow().data.history.is_empty() {
            return body.child("Finish a focus session to see it here.");
        }
        for day in &self.session.model.borrow().data.history {
            let date = day.date.clone();
            let open = self.expanded.as_ref() == Some(&date);
            body = body.child(button(
                &day.date,
                &format!(
                    "{}   {}     {} min",
                    if open { "−" } else { "+" },
                    date,
                    day.total / 60
                ),
                false,
                cx,
                move |v, _, _| v.expanded = (!open).then(|| date.clone()),
            ));
            if open {
                for s in &day.entries {
                    body = body.child(format!(
                        "{} min   {}",
                        s.seconds / 60,
                        s.note.as_deref().unwrap_or("")
                    ))
                }
            }
        }
        body
    }
}
impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.restore_note(window, cx);
        let mut nav = row().w_full().gap_1();
        for (label, page) in [
            ("Timer", Page::Clock),
            ("Profiles", Page::Profiles),
            ("History", Page::History),
        ] {
            let selected = self.page == page;
            nav = nav.child(
                button(label, label, selected, cx, move |v, _, _| {
                    v.page = page;
                    v.editor = None;
                    if v.session.model.borrow().retry.is_none() {
                        v.session.model.borrow_mut().error = None;
                    }
                })
                .flex_1()
                .px_1()
                .h(px(28.)),
            )
        }
        let sound = self.session.model.borrow().data.sound;
        nav = nav.child(
            button(
                if sound { "sound-on" } else { "sound-off" },
                "",
                false,
                cx,
                |v, _, _| v.session.model.borrow_mut().toggle_sound(),
            )
            .size(px(28.))
            .px_0()
            .tooltip(move |w, cx| {
                Tooltip::new(if sound {
                    "Mute timer sounds"
                } else {
                    "Enable timer sounds"
                })
                .build(w, cx)
            }),
        );
        let body = match self.page {
            Page::Clock => self.clock(cx),
            Page::Profiles => self.profiles(cx),
            Page::History => self.history(cx),
        };
        let mut layout = column()
            .p_3()
            .text_size(px(14.))
            .text_color(rgb(0x163e30))
            .child(nav);
        if let Some(e) = &self.session.model.borrow().error {
            layout = layout.child(div().text_color(rgb(0x983a29)).child(e.clone()))
        }
        if let Some(error) = &self.session.model.borrow().draft_error {
            layout = layout
                .child(div().text_color(rgb(0x983a29)).child(error.clone()))
                .child(button(
                    "retry-note",
                    "Retry note save",
                    true,
                    cx,
                    |v, _, _| v.session.model.borrow_mut().flush_draft(),
                ));
        }
        if self.session.model.borrow().retry.is_some() {
            layout = layout.child(
                row()
                    .child(button("retry", "Retry save", true, cx, |v, _, _| {
                        v.session.model.borrow_mut().retry()
                    }))
                    .child(button(
                        "discard",
                        "Discard session",
                        false,
                        cx,
                        |v, _, _| {
                            let mut model = v.session.model.borrow_mut();
                            model.retry = None;
                            model.error = None;
                        },
                    )),
            )
        }
        div()
            .id("scroll")
            .size_full()
            .bg(rgb(0xf7f8f2))
            .overflow_y_scroll()
            .child(layout.child(body))
    }
}
