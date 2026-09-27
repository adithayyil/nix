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
  streams=$(curl -fsSL "$COMET_URL/stream/movie/$1.json") || return 1
  [ "$(jq '.streams | length' <<<"$streams")" -gt 0 ] || return 1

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
  curl -fsSL "$OPENSUBS/subtitles/movie/$1.json" \
    | jq -r 'first(.subtitles[]? | select(.lang == "eng") | .url) // empty'
}

main() {
  [ "$#" -ge 1 ] || die "usage: watch <movie name>"
  load_config

  local query="$*" imdb url subs subarg=()
  if ! imdb=$(resolve_imdb "$query"); then
    die "metadata lookup failed for: $query"
  fi
  [ -n "$imdb" ] || die "no match for: $query"

  if ! url=$(pick_stream "$imdb"); then
    die "stream lookup failed"
  fi
  [ -n "$url" ] || exit 0 # pickr cancelled

  if ! subs=$(english_subs "$imdb"); then
    echo "watch: subtitle lookup failed; continuing without subtitles" >&2
    subs=""
  fi
  if [ -n "$subs" ]; then subarg=(--sub-file="$subs"); fi

  exec mpv "${subarg[@]}" --force-seekable=yes --title="$query" "$url"
    # z/Z shift subs, j cycles subs, # cycles audio
}

main "$@"
