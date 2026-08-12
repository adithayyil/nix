#!/usr/bin/env bash
# movie timee!!! 
# conf: ~/.config/watch/config
#   COMET_URL
set -euo pipefail

readonly CINEMETA="https://v3-cinemeta.strem.io"
readonly OPENSUBS="https://opensubtitles-v3.strem.io"

die() { echo "watch: $*" >&2; exit 1; }
urlencode() { jq -rn --arg s "$1" '$s|@uri'; }

load_config() {
  local config="${XDG_CONFIG_HOME:-$HOME/.config}/watch/config"
  # shellcheck disable=SC1090
  [ -f "$config" ] && . "$config"
  [ -n "${COMET_URL:-}" ] || die "set COMET_URL in $config [comet link]"
  COMET_URL="${COMET_URL%/manifest.json}" # tolerate a full manifest link
}

# movie name -> imdb id
resolve_imdb() {
  curl -fsSL "$CINEMETA/catalog/movie/top/search=$(urlencode "$1").json" \
    | jq -r '.metas[0].id // empty'
}

# imdb id -> chosen stream url
pick_stream() {
  local streams choice
  streams=$(curl -fsSL "$COMET_URL/stream/movie/$1.json")
  [ "$(jq '.streams | length' <<<"$streams")" -gt 0 ] || die "no streams found"

  # tab-separated "index<TAB>label"; fzf shows the label, we keep the index
  choice=$(
    jq -r '.streams | to_entries[]
             | "\(.key)\t\(.value.name) — \(.value.description // .value.title // "")"
             | gsub("\n"; " ")' <<<"$streams" \
      | fzf --delimiter='\t' --with-nth=2 --prompt='watch> ' --height=50%
  ) || return 0
  jq -r ".streams[$(cut -f1 <<<"$choice")].url" <<<"$streams"
}

# imdb id -> english subtitle url
english_subs() {
  curl -fsSL "$OPENSUBS/subtitles/movie/$1.json" 2>/dev/null \
    | jq -r 'first(.subtitles[]? | select(.lang == "eng") | .url) // empty' || true
}

main() {
  [ "$#" -ge 1 ] || die "usage: watch <movie name>"
  load_config

  local query="$*" imdb url subs subarg=()
  imdb=$(resolve_imdb "$query") && [ -n "$imdb" ] || die "no match for: $query"

  url=$(pick_stream "$imdb")
  [ -n "$url" ] || exit 0 # pickr cancelled

  subs=$(english_subs "$imdb")
  [ -n "$subs" ] && subarg=(--sub-file="$subs")

  exec mpv "${subarg[@]}" --force-seekable=yes --title="$query" "$url"
    # z/Z shift subs, j cycles subs, # cycles audio
}

main "$@"
