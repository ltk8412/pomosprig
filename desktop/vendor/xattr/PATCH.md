# Linux compatibility for xattr 0.2.3

GPUI 0.2.2 depends on gpui_http_client, which uses zed-async-tar 0.5.0-zed. That crate requires xattr 0.2. The desktop manifest patches it to this copy of the [crates.io release](https://crates.io/crates/xattr/0.2.3), with the original MIT and Apache licenses.

The only source change is in `src/sys/mod.rs`. Linux and Android use `libc::ENODATA` to report an absent extended attribute. This keeps `get` returning `Ok(None)` when the legacy `libc::ENOATTR` alias is unavailable. Other targets retain their original behavior.

Remove the patch and update the desktop lockfile when the dependency chain no longer requires this workaround.
