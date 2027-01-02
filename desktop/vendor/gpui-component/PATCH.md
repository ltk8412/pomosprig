# Input selection color

The source comes from the Apache-2.0 licensed gpui-component 0.5.1 crate. PomoSprig uses an opaque highlight for text selection. The change in `src/input/element.rs` paints the selected glyphs in ordinary single-line inputs with the theme's primary foreground. Review this change when updating the dependency.

Running Cargo directly in this directory makes this manifest the resolution root. It references the sibling xattr patch so standalone component tests build with the same Linux compatibility fix as the desktop app.
