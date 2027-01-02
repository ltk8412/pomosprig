desktop := "--manifest-path desktop/Cargo.toml"

default:
    @just --list

setup:
    @for tool in cargo rustfmt cargo-clippy pkg-config; do command -v "$tool" >/dev/null || exit 1; done
    cargo fetch --locked
    cargo fetch {{desktop}} --locked

run:
    cargo run {{desktop}} --locked

# Add sample history and notes to the empty debug database in .dev
seed:
    cargo run --locked --example seed

fmt:
    cargo fmt --all
    cargo fmt {{desktop}}

fmt-check:
    cargo fmt --all -- --check
    cargo fmt {{desktop}} -- --check

lint:
    cargo clippy --locked --all-targets --all-features -- -D warnings
    cargo clippy {{desktop}} --locked --all-targets -- -D warnings

test:
    cargo test --locked --all-features
    cargo test {{desktop}} --locked

check: fmt-check lint test

core-check: fmt-check
    cargo clippy --locked --all-targets --all-features -- -D warnings
    cargo test --locked --all-features

build:
    cargo build {{desktop}} --locked --release

appimage: build
    bash packaging/linux/build.sh

# Regenerate the tray pixels from the application icon (needs ImageMagick)
tray-icon:
    magick packaging/linux/pomosprig.png -resize 64x64 -depth 8 rgba:packaging/linux/tray.rgba
