# Input selection color and text styles

The source comes from the Apache-2.0 licensed gpui-component 0.5.1 crate. PomoSprig uses an opaque highlight for text selection. The change in `src/input/element.rs` paints the selected glyphs in ordinary inputs, but not code editors, with the theme's primary foreground.

Multi-line inputs can also show styled text for session notes. `InputState::set_text_styles` in `src/input/state.rs` takes styles for byte ranges, and `InputState::selection` exposes the selected range. `src/input/element.rs` draws the styles. Text that contains bold is wrapped with the width of the bold font, because the wrapper measures with a single font. `separate_fonts` works around GPUI 0.2 ignoring a font change between runs of the same color. Plain multi-line text is also wrapped before its first frame, not after it.

Review these changes when updating the dependency.

Running Cargo directly in this directory makes this manifest the resolution root. It references the sibling xattr patch so standalone component tests build with the same Linux compatibility fix as the desktop app.
