# Claude Code Session Manager

Desktop app for browsing and resuming Claude Code sessions.

Stack: Tauri 2.x, Svelte 5, SvelteKit, and Rust.

Prerequisites on Linux: Rust 1.94+, Node 20+, pnpm, `libwebkit2gtk-4.1-dev`, `libssl-dev`, and `librsvg2-dev`.

Install and develop with `pnpm install && pnpm tauri dev`.

Build a desktop package with `pnpm tauri build`.

## Packaging

Build release desktop packages:

```bash
pnpm tauri build
```

Install the Debian package:

```bash
sudo apt install ./src-tauri/target/release/bundle/deb/<deb-path>
```

Run the AppImage:

```bash
chmod +x src-tauri/target/release/bundle/appimage/*.AppImage
src-tauri/target/release/bundle/appimage/*.AppImage
```

Uninstall the Debian package:

```bash
sudo apt remove ccsm
```
