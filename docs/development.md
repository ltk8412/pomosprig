# Development

How to build, run and package PomoSprig. See the [project brief](../PROJECT.md) for its scope and the [design](design.md) for its behavior and architecture.

## Run from source

Install stable Rust with rustfmt and Clippy, `just`, and the Linux build dependencies listed in the [Ubuntu workflow](../.github/workflows/appimage.yml). Use a graphical Linux session with working graphics drivers. For sound, install `paplay` (Ubuntu package `pulseaudio-utils`) and use a PulseAudio-compatible server.

```sh
just setup
just run
```

The [core](../Cargo.toml) and [desktop](../desktop/Cargo.toml) have separate manifests. Setup uses both lockfiles. The desktop pins GPUI 0.2.2 and gpui-component 0.5.1. When updating the desktop lockfile, review the [xattr compatibility patch](../desktop/vendor/xattr/PATCH.md) and the [input patch](../desktop/vendor/gpui-component/PATCH.md).

## Commands

| Command | Purpose |
| --- | --- |
| `just` | List commands |
| `just run` | Run the debug build |
| `just seed` | Add sample history and notes to an empty debug database |
| `just fmt` | Format both packages |
| `just core-check` | Check formatting, lint the core, and run the core tests |
| `just check` | Include desktop linting and tray lifecycle tests |
| `just build` | Build `desktop/target/release/pomosprig` after setup |
| `just appimage` | Build a Linux x86-64 AppImage in `target/` |

**Verification status** The Linux release build passed the automated checks with Rust 1.100.1. AppImage extraction and contents were verified. A graphical desktop check exercised countdown start, pause, resume, and completion. Automated tests cover tray lifecycle and sound cue selection. Audible output depends on the host audio server.

## Debug data

Debug builds, including `just run`, are named **PomoSprig Dev** and keep their config, database and lock file in the gitignored `.dev/` folder of the repository. They ignore the XDG variables and can run beside a release build. Delete the folder to start over, and run `just seed` for sample data. Release builds use the [paths in the README](../README.md#settings).

## AppImage

Run `just appimage` on x86-64 Linux. Packaging uses `linuxdeploy` from your PATH when available. Otherwise the script downloads [linuxdeploy 1-alpha-20251107-1](https://github.com/linuxdeploy/linuxdeploy/releases/tag/1-alpha-20251107-1) with `curl`, verifies its SHA-256 checksum, and caches the tool in `target/tools/`. The first download requires GitHub access. To supply a local AppImage runtime, set [LDAI_RUNTIME_FILE](https://github.com/linuxdeploy/linuxdeploy-plugin-appimage). Running PomoSprig with `just run` or compiling it with `just build` requires no packaging tools.

The [Linux workflow](../.github/workflows/appimage.yml) runs the checks on pushes to `main`, pull requests, and manual runs. Only version tags starting with `v` also build the release and package the app. They then publish the AppImage in a GitHub release for the tag. Its file name uses the version in `desktop/Cargo.toml`, so keep that equal to the tag.
