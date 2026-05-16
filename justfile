# User-local install prefix; override with `just install PREFIX=/usr/local` for system-wide.
PREFIX := env_var_or_default("PREFIX", env_var("HOME") + "/.local")
BIN_DIR := PREFIX + "/bin"
APP_DIR := PREFIX + "/share/applications"
ICON_DIR := PREFIX + "/share/icons/hicolor/128x128/apps"
APP_NAME := "ccsm"
DISPLAY_NAME := "Claude Code Session Manager"

# Default: print available recipes.
default:
    @just --list

# Build the standalone release binary (embeds the frontend via custom-protocol).
build:
    pnpm install --frozen-lockfile
    pnpm build:bin
    @ls -lh target/release/{{APP_NAME}}

# Install binary + icon + .desktop entry to PREFIX (default: ~/.local).
install: build
    #!/usr/bin/env bash
    set -euo pipefail
    install -Dm755 target/release/{{APP_NAME}} {{BIN_DIR}}/{{APP_NAME}}
    install -Dm644 src-tauri/icons/128x128.png {{ICON_DIR}}/{{APP_NAME}}.png
    mkdir -p {{APP_DIR}}
    cat > {{APP_DIR}}/{{APP_NAME}}.desktop <<EOF
    [Desktop Entry]
    Type=Application
    Version=1.0
    Name={{DISPLAY_NAME}}
    GenericName=Session browser
    Comment=Browse, search and resume Claude Code sessions
    Exec=env WEBKIT_DISABLE_DMABUF_RENDERER=1 {{BIN_DIR}}/{{APP_NAME}} %U
    Icon={{APP_NAME}}
    Terminal=false
    Categories=Development;Utility;
    Keywords=claude;ai;sessions;chat;
    StartupNotify=true
    StartupWMClass={{APP_NAME}}
    EOF
    update-desktop-database -q {{APP_DIR}} 2>/dev/null || true
    gtk-update-icon-cache -q -t {{PREFIX}}/share/icons/hicolor 2>/dev/null || true
    echo "installed:"
    echo "  binary:  {{BIN_DIR}}/{{APP_NAME}}"
    echo "  icon:    {{ICON_DIR}}/{{APP_NAME}}.png"
    echo "  desktop: {{APP_DIR}}/{{APP_NAME}}.desktop"

# Remove installed files.
uninstall:
    rm -f {{BIN_DIR}}/{{APP_NAME}}
    rm -f {{ICON_DIR}}/{{APP_NAME}}.png
    rm -f {{APP_DIR}}/{{APP_NAME}}.desktop
    -update-desktop-database -q {{APP_DIR}} 2>/dev/null || true
    -gtk-update-icon-cache -q -t {{PREFIX}}/share/icons/hicolor 2>/dev/null || true
    @echo "uninstalled from {{PREFIX}}"

# Run the freshly-built binary with the WebKit DMA-BUF workaround.
run: build
    WEBKIT_DISABLE_DMABUF_RENDERER=1 ./target/release/{{APP_NAME}}
