#!/usr/bin/env bash
# Visual smoke test: launch ccsm under various env combinations, capture a
# screenshot of the window's CLIENT AREA (excluding chrome) and verify it
# contains rendered UI (not blank).

set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/target/release/ccsm"
WIN_TITLE="Claude Code Session Manager"
# How long to wait for the WebView to render BEFORE taking the screenshot.
# WebKit/WebView2 on NVIDIA + Wayland often takes 4-8 s on first frame.
RENDER_WAIT_SEC="${RENDER_WAIT_SEC:-8}"

if [ ! -x "$BIN" ]; then
  echo "release binary missing: $BIN — run \`pnpm tauri build\` first" >&2
  exit 2
fi

OUT_DIR="$ROOT/target/visual-smoke"
mkdir -p "$OUT_DIR"

# Capture the window's INNER viewport only — crop out 32px of the GNOME-style
# titlebar (where the "Claude Code Session Manager" caption sits) so that the
# diversity heuristic measures the WebView content alone.
grab_inner() {
  local out="$1"
  local wid
  wid=$(xdotool search --name "$WIN_TITLE" 2>/dev/null | head -1)
  if [ -z "$wid" ]; then
    return 1
  fi
  # Wait a beat to ensure window is mapped & redrawn.
  sleep 0.3
  local raw="$out.raw.png"
  if ! import -window "$wid" "$raw" 2>/dev/null; then
    return 1
  fi
  # Crop top 40px (titlebar) — diversity should come from real UI rows.
  convert "$raw" -crop "+0+40" +repage "$out" 2>/dev/null && rm -f "$raw" || mv "$raw" "$out"
}

# Count distinct colors after downsampling — robust against sub-pixel noise.
distinct_colors() {
  local img="$1"
  convert "$img" -resize 200x200! -depth 6 -unique-colors txt: 2>/dev/null \
    | awk 'NR>1 {print}' | wc -l
}

# Detect "all one color" (single fill, no UI) regardless of which color it is.
solid_fill_check() {
  local img="$1"
  local dom
  # Find the most common color and how many pixels it covers (of 200x200=40000).
  dom=$(convert "$img" -resize 200x200! -depth 6 -format '%c' histogram:info: 2>/dev/null \
    | sort -rn | head -1 | awk '{print $1}' | tr -d ':')
  # If a single color covers >95% of the pixels, it's a fill, not UI.
  if [ -n "$dom" ] && [ "$dom" -gt 38000 ]; then
    echo "solid"
  else
    echo "varied"
  fi
}

run_config() {
  local name="$1"; shift
  local label="$1"; shift
  echo "=== $name: $label ==="

  local logfile="$OUT_DIR/$name.log"
  local imgfile="$OUT_DIR/$name.png"

  env "$@" "$BIN" >"$logfile" 2>&1 &
  local pid=$!

  sleep "$RENDER_WAIT_SEC"

  if ! kill -0 "$pid" 2>/dev/null; then
    echo "  RESULT: crashed before screenshot (waited ${RENDER_WAIT_SEC}s)"
    tail -3 "$logfile" | sed 's/^/    /'
    return
  fi

  if grab_inner "$imgfile"; then
    local colors fill
    colors=$(distinct_colors "$imgfile")
    fill=$(solid_fill_check "$imgfile")
    if [ "$fill" = "solid" ]; then
      echo "  RESULT: BLANK (solid fill, $colors colors total) — screenshot $imgfile"
    elif [ "$colors" -ge 30 ]; then
      echo "  RESULT: PASS — $colors distinct colors in viewport"
    else
      echo "  RESULT: PARTIAL — $colors colors (some content, no full UI)"
    fi
  else
    echo "  RESULT: window not found"
  fi

  kill -INT "$pid" 2>/dev/null
  sleep 0.5
  kill -KILL "$pid" 2>/dev/null
  wait "$pid" 2>/dev/null
  echo
}

configs=(
  "default|no env tweaks"
  "x11|GDK_BACKEND=x11"
  "nodmabuf|WEBKIT_DISABLE_DMABUF_RENDERER=1"
  "nodmabuf-nocomp|WEBKIT_DISABLE_DMABUF_RENDERER=1 + WEBKIT_DISABLE_COMPOSITING_MODE=1"
  "x11-nodmabuf|GDK_BACKEND=x11 + WEBKIT_DISABLE_DMABUF_RENDERER=1"
  "x11-nocomp|GDK_BACKEND=x11 + WEBKIT_DISABLE_COMPOSITING_MODE=1"
  "x11-both|GDK_BACKEND=x11 + WEBKIT_DISABLE_DMABUF_RENDERER=1 + WEBKIT_DISABLE_COMPOSITING_MODE=1"
  "software|LIBGL_ALWAYS_SOFTWARE=1"
  "x11-software|GDK_BACKEND=x11 + LIBGL_ALWAYS_SOFTWARE=1"
  "x11-software-nocomp|GDK_BACKEND=x11 + LIBGL_ALWAYS_SOFTWARE=1 + WEBKIT_DISABLE_COMPOSITING_MODE=1"
  "no-sandbox|WEBKIT_FORCE_SANDBOX=0 + GDK_BACKEND=x11"
)

selected="${1:-all}"

for cfg in "${configs[@]}"; do
  name="${cfg%%|*}"
  label="${cfg#*|}"
  if [ "$selected" != "all" ] && [ "$selected" != "$name" ]; then
    continue
  fi
  case "$name" in
    default)               run_config "$name" "$label" ;;
    x11)                   run_config "$name" "$label" GDK_BACKEND=x11 ;;
    nodmabuf)              run_config "$name" "$label" WEBKIT_DISABLE_DMABUF_RENDERER=1 ;;
    nodmabuf-nocomp)       run_config "$name" "$label" WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 ;;
    x11-nodmabuf)          run_config "$name" "$label" GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1 ;;
    x11-nocomp)            run_config "$name" "$label" GDK_BACKEND=x11 WEBKIT_DISABLE_COMPOSITING_MODE=1 ;;
    x11-both)              run_config "$name" "$label" GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 ;;
    software)              run_config "$name" "$label" LIBGL_ALWAYS_SOFTWARE=1 ;;
    x11-software)          run_config "$name" "$label" GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 ;;
    x11-software-nocomp)   run_config "$name" "$label" GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 ;;
    no-sandbox)            run_config "$name" "$label" GDK_BACKEND=x11 WEBKIT_FORCE_SANDBOX=0 ;;
  esac
done
