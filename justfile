desktop := "--manifest-path desktop/Cargo.toml"

default:
    @just --list

[linux]
setup:
    @for tool in cargo rustfmt cargo-clippy pkg-config; do command -v "$tool" >/dev/null || exit 1; done
    cargo fetch --locked
    cargo fetch {{desktop}} --locked

[windows]
setup:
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

# Build the portable Windows exe in target/, with the licenses of its bundled parts
[windows]
exe: build
    version=$(awk -F '"' '/^version =/ {print $2; exit}' desktop/Cargo.toml) && \
    mkdir -p target && \
    cp desktop/target/release/pomosprig.exe "target/PomoSprig-$version-x86_64.exe" && \
    cat desktop/vendor/gpui-component/LICENSE-APACHE desktop/assets/icons/LICENSE > "target/PomoSprig-$version-licenses.txt"

# Regenerate the exe icon from the application icon (needs ImageMagick)
exe-icon:
    magick packaging/linux/pomosprig.png -define icon:auto-resize=256,64,48,32,16 packaging/windows/pomosprig.ico

# Regenerate the tray pixels from the application icon (needs ImageMagick)
tray-icon:
    magick packaging/linux/pomosprig.png -resize 64x64 -depth 8 rgba:desktop/assets/tray.rgba
