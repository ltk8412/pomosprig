use gpui::{App, Hsla, rgb};
use gpui_component::{Theme, ThemeMode};
use pomosprig::theme::{Color, Palette};

pub struct AppColors(pub Palette);
impl gpui::Global for AppColors {}

pub fn apply(p: Palette, cx: &mut App) {
    fn color(value: Color) -> Hsla {
        rgb(value.0).into()
    }
    cx.set_global(AppColors(p));
    Theme::change(ThemeMode::Dark, None, cx);
    let t = Theme::global_mut(cx);
    t.background = color(p.background);
    t.foreground = color(p.text);
    t.popover = color(p.surface);
    t.popover_foreground = color(p.text);
    t.border = color(p.border);
    t.input = t.border;
    t.ring = color(p.focus_ring);
    t.caret = t.foreground;
    t.selection = color(p.primary_background);
    t.primary = t.selection;
    t.primary_foreground = color(p.primary_text);
    t.primary_hover = color(p.primary_hover);
    t.secondary = color(p.control_background);
    t.secondary_foreground = color(p.control_text);
    t.secondary_hover = color(p.control_hover);
    t.muted_foreground = color(p.muted_text);
    t.muted = color(p.disabled_background);
    t.danger = color(p.error_text);
}
