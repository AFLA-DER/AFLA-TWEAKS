# Changed copies of other people's crates

`gpui-pre-windows` is the crate of the same name at version 0.3.14 (Apache-2.0,
`gpui-pre-windows/LICENSE-APACHE`), used in its place through `[patch.crates-io]`
in the main `Cargo.toml`.

One thing is changed, in `src/platform.rs` (search for "AFLA TWEAKS"): a
minimized window is not asked to draw itself at each refresh of the screen. On
a 144 Hz screen that alone took 74 of the 77 million cycles a second the
minimized app used (measured on 30/12/2026).

When gpui-kit is updated: copy the new version here, make the same change, and
drop the copy if the crate does it by itself.
