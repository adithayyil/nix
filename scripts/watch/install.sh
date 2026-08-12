#!/usr/bin/env sh
# `watch` installer
set -eu

BASE="https://watch.mangoes.win"
BIN="${BIN:-$HOME/.local/bin}"
CONF="${XDG_CONFIG_HOME:-$HOME/.config}/watch"

mkdir -p "$BIN" "$CONF"
echo "installing watch -> $BIN/watch"
curl -fsSL "$BASE/watch" -o "$BIN/watch"
chmod +x "$BIN/watch"

[ -f "$CONF/config" ] || printf 'COMET_URL="https://comet.mangoes.win"\n' > "$CONF/config"

missing=
for c in curl jq fzf mpv; do
  command -v "$c" >/dev/null 2>&1 || missing="$missing $c"
done
[ -n "$missing" ] && {
  echo "missing deps:$missing" >&2
  echo "  macOS:  brew install$missing" >&2
  echo "  Linux: DO IT YOURSELF$missing" >&2
  echo "  Windows: KILL YOURSELF$missing" >&2
}

case ":$PATH:" in
  *":$BIN:"*) ;;
  *) echo "note: add $BIN to your PATH" >&2 ;;
esac

echo "done. set COMET_URL in $CONF/config, then: watch <movie>"
