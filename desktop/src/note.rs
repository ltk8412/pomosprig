//! The session note: a multi-line input whose styles are saved as Markdown.
use gpui::{
    App, Context, Entity, Font, FontStyle, FontWeight, Global, HighlightStyle, KeyBinding,
    SharedString, StrikethroughStyle, StyledText, Window, actions, font, prelude::*, px,
};
use gpui_component::input::InputState;
use pomosprig::richtext::{RichText, Style};
use std::ops::Range;

actions!(note, [Bold, Italic]);

/// Lines that are always visible. The field also fills the height left in the window.
const ROWS: usize = 6;

/// GPUI cannot make a variable font bold, and its default on Linux is often one. These common
/// families have separate bold and italic files.
const FONTS: [&str; 8] = [
    ".SystemUIFont",
    "Ubuntu",
    "Cantarell",
    "Noto Sans",
    "Open Sans",
    "DejaVu Sans",
    "Liberation Sans",
    "Arial",
];

struct NoteFont(SharedString);
impl Global for NoteFont {}

/// The font family for text with note styles.
pub fn font_family(cx: &App) -> SharedString {
    cx.global::<NoteFont>().0.clone()
}

fn has_all_styles(family: &'static str, cx: &App) -> bool {
    let plain = font(family);
    let fonts: [Font; 4] = [
        plain.clone(),
        plain.clone().bold(),
        plain.clone().italic(),
        plain.bold().italic(),
    ];
    let ids = fonts.map(|font| cx.text_system().resolve_font(&font));
    (1..ids.len()).all(|i| !ids[..i].contains(&ids[i]))
}

pub fn init(cx: &mut App) {
    let family = FONTS.into_iter().find(|family| has_all_styles(family, cx));
    cx.set_global(NoteFont(family.unwrap_or(FONTS[0]).into()));
    cx.bind_keys([
        KeyBinding::new("ctrl-b", Bold, Some("Note")),
        KeyBinding::new("ctrl-i", Italic, Some("Note")),
    ]);
}

pub struct Note {
    pub input: Entity<InputState>,
    text: RichText,
    selection: Range<usize>,
    /// Styles chosen without a selection, for the text typed next.
    typing: Option<Style>,
}

impl Note {
    pub fn new<V: 'static>(markdown: &str, w: &mut Window, cx: &mut Context<V>) -> Self {
        let text = RichText::from_markdown(markdown);
        let input = cx.new(|cx| {
            let mut state = InputState::new(w, cx)
                // This mode leaves Tab for moving the focus.
                .auto_grow(ROWS, ROWS)
                .placeholder("Session note")
                .default_value(text.text().to_owned());
            state.set_text_styles(highlights(&text, 0), cx);
            state
        });
        Self {
            input,
            text,
            selection: 0..0,
            typing: None,
        }
    }

    pub fn markdown(&self) -> String {
        self.text.to_markdown()
    }

    /// The styles that the toolbar shows as active.
    pub fn active(&self) -> Style {
        self.typing
            .unwrap_or_else(|| self.text.style_at(self.selection.clone()))
    }

    /// Follows typing, undo and cursor movement in the input. Returns whether anything changed.
    pub fn sync(&mut self, cx: &mut App) -> bool {
        let state = self.input.read(cx);
        let (value, selection) = (state.value(), state.selection());
        let edited = value != self.text.text();
        if !edited && selection == self.selection {
            return false;
        }
        let typing = self.typing.take();
        if edited {
            self.text.edit(&value, selection.end, typing);
            self.restyle(cx);
        }
        self.selection = selection;
        true
    }

    /// Changes the selected text, or the text typed next. Returns whether the text changed.
    pub fn toggle(&mut self, style: Style, cx: &mut App) -> bool {
        self.sync(cx);
        if self.selection.is_empty() {
            self.typing = Some(self.active().toggled(style));
            return false;
        }
        self.text.toggle(self.selection.clone(), style);
        self.restyle(cx);
        true
    }

    fn restyle(&self, cx: &mut App) {
        let styles = highlights(&self.text, 0);
        self.input
            .update(cx, |state, cx| state.set_text_styles(styles, cx));
    }
}

/// Read-only text with its styles, after an unstyled prefix.
pub fn styled(prefix: &str, text: &RichText) -> StyledText {
    StyledText::new(format!("{prefix}{}", text.text()))
        .with_highlights(highlights(text, prefix.len()))
}

fn highlights(text: &RichText, offset: usize) -> Vec<(Range<usize>, HighlightStyle)> {
    let highlight = |(range, style): (Range<usize>, Style)| {
        let highlight = HighlightStyle {
            font_weight: style.contains(Style::BOLD).then_some(FontWeight::BOLD),
            font_style: style.contains(Style::ITALIC).then_some(FontStyle::Italic),
            strikethrough: (style.contains(Style::STRIKETHROUGH)).then(|| StrikethroughStyle {
                thickness: px(1.),
                ..Default::default()
            }),
            ..Default::default()
        };
        (range.start + offset..range.end + offset, highlight)
    };
    text.spans().into_iter().map(highlight).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Session, ui::View};
    use gpui::{Entity, TestAppContext, VisualTestContext};
    use gpui_component::Root;
    use pomosprig::{
        app::{Mode::Pomodoro, Model},
        config::Settings,
        storage::Store,
    };
    use std::{rc::Rc, sync::mpsc::channel};

    fn session(draft: &str) -> Rc<Session> {
        let tmp = tempfile::tempdir().unwrap();
        let (settings, _) = Settings::open(tmp.path().join("config.yaml"));
        let store = Store::open(":memory:").unwrap();
        store.save_draft("focus", draft).unwrap();
        let model = Model::new(store, settings, Box::new(|_| {})).unwrap();
        Rc::new(Session::new(model, channel().1))
    }

    /// Opens the window with the note focused.
    fn open<'a>(
        session: &Rc<Session>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<View>, &'a mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            init(cx);
            crate::theme::apply(Default::default(), cx);
        });
        let view = cx.new(|_| View::new(session.clone()));
        let root = view.clone();
        let (_, cx) = cx.add_window_view(|w, cx| Root::new(root, w, cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            let input = view.read(cx).note(Pomodoro).input.clone();
            input.update(cx, |input, cx| input.focus(w, cx));
        });
        cx.run_until_parked();
        (view, cx)
    }

    #[gpui::test]
    fn shortcuts_format_and_save(cx: &mut TestAppContext) {
        let session = session("");
        let draft = || session.model.borrow().draft(Pomodoro).to_owned();
        let (_, cx) = open(&session, cx);
        cx.simulate_input("one two");
        cx.simulate_keystrokes("shift-left shift-left shift-left ctrl-b");
        assert_eq!(draft(), "one **two**");
        cx.simulate_keystrokes("ctrl-i ctrl-b");
        assert_eq!(draft(), "one *two*");
        // Without a selection, the style applies to what is typed next.
        cx.simulate_keystrokes("right ctrl-i ctrl-b");
        cx.simulate_input("x*");
        cx.simulate_keystrokes("ctrl-b enter");
        cx.simulate_input("y");
        assert_eq!(draft(), "one *two***x\\***\ny");
        cx.simulate_keystrokes("ctrl-a backspace");
        assert_eq!(draft(), "");
    }

    #[gpui::test]
    fn saved_styles_are_restored(cx: &mut TestAppContext) {
        let session = session("**one** two");
        let (view, cx) = open(&session, cx);
        let active = |cx: &mut VisualTestContext| {
            cx.read(|cx| {
                let note = view.read(cx).note(Pomodoro);
                assert_eq!(note.input.read(cx).value(), "one two");
                note.active()
            })
        };
        assert_eq!(active(cx), Style::default());
        cx.simulate_keystrokes("right");
        assert_eq!(active(cx), Style::BOLD);
        cx.simulate_keystrokes("end");
        assert_eq!(active(cx), Style::default());
        // Moving the cursor discards a style chosen for typing.
        cx.simulate_keystrokes("ctrl-b");
        assert_eq!(active(cx), Style::BOLD);
        cx.simulate_keystrokes("left");
        assert_eq!(active(cx), Style::default());
        assert_eq!(session.model.borrow().draft(Pomodoro), "**one** two");
    }
}
