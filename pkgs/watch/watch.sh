# watch: search, pick, verify the stream, play with English subtitles synced
# to the audio.
#
# conf: ~/.config/watch/config (sourced as shell)
#   ADDONS=(...)        Stremio stream addon links (Comet, AIOStreams, ...),
#                       asked together; streams are listed in this order, so
#                       put the main one first and fallbacks after it
#   ADDON_URL           one more addon link (COMET_URL is read too)
#   WATCH_SYNC_MINUTES  minutes of audio fetched to sync subtitles (default 5)
#
# mpv: z/Z shift subs, j cycles subs, # cycles audio

readonly CINEMETA="https://v3-cinemeta.strem.io"
readonly OPENSUBS="https://opensubtitles-v3.strem.io"
readonly SUB_CANDIDATES=3
readonly MIN_MATCH=0.18 # watch-subscore r: right subs ~0.28, wrong ones ~0.11

die() { printf 'watch: %s\n' "$*" >&2; exit 1; }
say() { printf 'watch: %s\n' "$*" >&2; }
get() { curl -fsSL --retry 2 --connect-timeout 10 --max-time 30 "$@"; }
urlencode() { jq -rn --arg s "$1" '$s|@uri'; }

usage() {
  cat >&2 <<'EOF'
usage: watch [-b|--best] [--no-sync] <title | imdb id>
  -b, --best   play the first stream that works, without the picker
  --no-sync    use subtitles as downloaded
EOF
  exit 2
}

load_config() {
  local config="${XDG_CONFIG_HOME:-$HOME/.config}/watch/config"
  # shellcheck disable=SC1090
  if [ -f "$config" ]; then . "$config"; fi
  local links=() link seen=" "
  # word-split without globbing, so ADDONS also works as a plain string
  if declare -p ADDONS >/dev/null 2>&1; then read -ra links <<<"${ADDONS[*]}"; fi
  links+=(${ADDON_URL:+"$ADDON_URL"} ${COMET_URL:+"$COMET_URL"})
  ADDON_LIST=()
  for link in "${links[@]}"; do
    link=${link%/manifest.json}
    link=${link%/}
    [[ $seen == *" $link "* ]] && continue
    seen+="$link "
    ADDON_LIST+=("$link")
  done
  [ "${#ADDON_LIST[@]}" -gt 0 ] || die "set ADDONS=(...) in $config (Stremio addon links)"
  SYNC_MINUTES="${WATCH_SYNC_MINUTES:-5}"
}

host_of() {
  local h=${1#*://}
  printf '%s\n' "${h%%/*}"
}

# type, id -> {"streams": [...]} from every addon, asked in parallel, in
# config order; each stream gets "_src", its addon's host. An addon that is
# down or broken is reported and skipped; fails only if all of them fail.
fetch_streams() {
  local i ok=0 pids=()
  for i in "${!ADDON_LIST[@]}"; do
    get "${ADDON_LIST[$i]}/stream/$1/$2.json" >"$tmp/addon$i.json" 2>/dev/null &
    pids+=("$!")
  done
  for i in "${!ADDON_LIST[@]}"; do
    if wait "${pids[$i]}" && jq -e '.streams | type == "array"' "$tmp/addon$i.json" >/dev/null 2>&1; then
      ok=1
    else
      say "$(host_of "${ADDON_LIST[$i]}"): stream lookup failed, skipping it"
      : >"$tmp/addon$i.json"
    fi
  done
  [ "$ok" = 1 ] || return 1
  for i in "${!ADDON_LIST[@]}"; do
    [ -s "$tmp/addon$i.json" ] || continue
    jq -c --arg src "$(host_of "${ADDON_LIST[$i]}")" '.streams[] | . + {_src: $src}' "$tmp/addon$i.json"
  done | jq -sc '{streams: .}'
}

# rows are "<fields...><TAB><label>"; prints the chosen row, nothing if cancelled
pick() {
  fzf --delimiter='\t' --with-nth=-1 --no-sort --select-1 --exit-0 \
    --height=50% --reverse --prompt="$1" || true
}

# query or IMDb id -> "type<TAB>imdb id<TAB>label"
search_titles() {
  local q type
  if [[ $1 =~ ^tt[0-9]+$ ]]; then
    for type in movie series; do
      get "$CINEMETA/meta/$type/$1.json" 2>/dev/null | jq -r --arg t "$type" '.meta // empty
        | select(.name) | [$t, .id, "\(.name) (\(.releaseInfo // "?")) [\($t)]"] | @tsv' || true
    done
    return
  fi
  q=$(urlencode "$1")
  for type in movie series; do
    get "$CINEMETA/catalog/$type/top/search=$q.json" |
      jq -r --arg t "$type" '.metas[:10][]
        | [$t, .id, "\(.name) (\(.releaseInfo // "?")) [\($t)]"] | @tsv' ||
      return 1
  done
}

# series imdb id -> "episode id<TAB>label" for aired episodes, specials last
list_episodes() {
  get "$CINEMETA/meta/series/$1.json" | jq -r '
    def pad: tostring | if length < 2 then "0" + . else . end;
    (now | todate) as $now
    | .meta.videos
    | map(select((.released // "") <= $now))
    | sort_by(.season == 0, .season, .episode)[]
    | [.id, "S\(.season | pad)E\(.episode | pad)  \(.name // .title // "")"]
    | @tsv'
}

# url -> ffprobe JSON of its streams; fails unless it has video
probe() {
  timeout 45 ffprobe -v error -rw_timeout 20000000 \
    -show_entries stream=index,codec_type:stream_tags=language -of json "$1" |
    jq -ce 'select(any(.streams[]?; .codec_type == "video"))'
}

# type, id, release name -> English subtitle URLs, closest release name first
english_subs() {
  get "$OPENSUBS/subtitles/$1/$2.json" | jq -r --arg rel "$3" --argjson n "$SUB_CANDIDATES" '
    def toks: ascii_downcase | [scan("[a-z0-9]+")] | unique;
    ($rel | toks) as $want
    | [.subtitles[]? | select(.lang == "eng")
       | {url, s: (.movieReleaseName // "" | toks | map(select(IN($want[]))) | length)}]
    | sort_by(-.s)
    | reduce .[] as $x ([]; if any(.[]; .url == $x.url) then . else . + [$x] end)
    | .[:$n][].url'
}

mpv_cmd() {
  jq -nc '{command: $ARGS.positional}' --args "$@" |
    socat - "UNIX-CONNECT:$tmp/mpv.sock" >/dev/null 2>&1 || true
}
osd() { mpv_cmd show-text "$1" 5000; }

# Runs beside mpv: sync each candidate to the film's audio, keep the one whose
# timing best matches the speech, and load it. Summary goes to $tmp/result.
sync_subs() { # stream url, audio stream index, subtitle url...
  local url=$1 aidx=$2 i=0 s best r lag file offset note ref=()
  shift 2
  for s in "$@"; do
    get -o "$tmp/raw$i.srt" "$s" || say "download failed: $s"
    i=$((i + 1))
  done

  timeout $((SYNC_MINUTES * 60 + 300)) ffmpeg -nostdin -v error -rw_timeout 20000000 \
    -t $((SYNC_MINUTES * 60)) -i "$url" -map "0:$aidx" -vn -ac 1 -ar 16000 \
    -y "$tmp/ref.wav" ||
    { echo "subtitle sync failed: couldn't read audio" >"$tmp/result"; osd "$(<"$tmp/result")"; return; }

  for s in "$tmp"/raw*.srt; do
    [ -s "$s" ] || continue
    i=${s##*/raw}
    i=${i%.srt}
    # the first run saves the speech track as ref.npz; later runs reuse it
    ref=("$tmp/ref.npz")
    [ -f "$tmp/ref.npz" ] || ref=("$tmp/ref.wav" --serialize-speech)
    COLUMNS=200 timeout 300 ffsubsync "${ref[@]}" -i "$s" -o "$tmp/sync$i.srt" \
      >"$tmp/ffsubsync$i.log" 2>&1 || say "ffsubsync failed on candidate $i"
  done

  best=$(watch-subscore "$tmp/ref.npz" "$tmp"/sync*.srt 2>/dev/null | sort -rn | head -1) || true
  if [ -z "$best" ]; then
    echo "subtitle sync failed: no candidate could be aligned" >"$tmp/result"
    osd "$(<"$tmp/result")"
    return
  fi
  read -r r lag file <<<"$best"
  i=${file##*/sync}
  i=${i%.srt}
  offset=$(grep -oE 'offset seconds: [-0-9.]+' "$tmp/ffsubsync$i.log" | grep -oE '[-0-9.]+$' || echo "?")

  note="verified"
  if awk -v r="$r" -v l="$lag" -v m="$MIN_MATCH" 'BEGIN { exit !(r < m || l > 0.5 || l < -0.5) }'; then
    note="low confidence, check with z/Z"
  fi
  mpv_cmd sub-add "$file" select "English (synced)" eng
  printf 'subs synced: shifted %ss, match %s (%s)\n' "$offset" "$r" "$note" >"$tmp/result"
  osd "$(<"$tmp/result")"
}

# shellcheck disable=SC2329 # runs from the EXIT trap
cleanup() {
  if [ -n "${syncpid:-}" ]; then kill -- -"$syncpid" 2>/dev/null || true; fi
  rm -rf "$tmp"
}

main() {
  local best=0 sync=1
  while [ "$#" -gt 0 ]; do
    case $1 in
      -b | --best) best=1 ;;
      --no-sync) sync=0 ;;
      -h | --help) usage ;;
      --) shift; break ;;
      -*) usage ;;
      *) break ;;
    esac
    shift
  done
  [ "$#" -ge 1 ] || usage
  load_config
  tmp=$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/watch.XXXXXX")
  trap cleanup EXIT

  local query="$*" titles row type id label
  titles=$(search_titles "$query") || die "metadata lookup failed for: $query"
  [ -n "$titles" ] || die "no match for: $query"
  row=$(pick 'title> ' <<<"$titles")
  [ -n "$row" ] || exit 0
  IFS=$'\t' read -r type id label <<<"$row"
  label=${label% \[*\]}

  if [ "$type" = series ]; then
    local episodes
    episodes=$(list_episodes "$id") || die "episode lookup failed"
    [ -n "$episodes" ] || die "no aired episodes for: $label"
    row=$(pick 'episode> ' <<<"$episodes")
    [ -n "$row" ] || exit 0
    id=${row%%$'\t'*}
    label="$label ${row#*$'\t'}"
    label=${label%%  *}
  fi

  local streams list idx url info stream
  streams=$(fetch_streams "$type" "$id") || die "stream lookup failed on every addon"
  # tag rows with their addon only when there is more than one
  list=$(jq -r --argjson tag "$((${#ADDON_LIST[@]} > 1))" '.streams | to_entries[] | select(.value.url)
    | [.key, ((if $tag == 1 then "[\(.value._src)] " else "" end)
        + "\(.value.name // "") — \(.value.description // .value.title // "")" | gsub("\\s+"; " "))]
    | @tsv' <<<"$streams")
  [ -n "$list" ] || die "no streams for: $label"

  while :; do
    if [ "$best" = 1 ]; then row=$(head -1 <<<"$list"); else row=$(pick 'stream> ' <<<"$list"); fi
    [ -n "$row" ] || exit 0
    idx=${row%%$'\t'*}
    stream=$(jq -c --argjson i "$idx" '.streams[$i]' <<<"$streams")
    url=$(jq -r .url <<<"$stream")
    say "checking stream…"
    info=$(probe "$url") && break
    say "dead stream ($(jq -r '._src' <<<"$stream")): $(jq -r '.description // .name | gsub("\\s+"; " ")' <<<"$stream")"
    list=$(awk -F'\t' -v i="$idx" '$1 != i' <<<"$list")
    [ -n "$list" ] || die "no working streams for: $label"
  done

  local args=(--force-seekable=yes --title="$label" "--slang=en,eng"
    --input-ipc-server="$tmp/mpv.sock")

  if jq -e 'any(.streams[]; .codec_type == "subtitle"
      and (.tags.language // "" | test("^(en|eng)$"; "i")))' >/dev/null <<<"$info"; then
    say "using the stream's own English subtitles"
  else
    local release subs=() aidx
    release=$(jq -r '.behaviorHints.filename // .title // .description // .name // ""' <<<"$stream")
    if list=$(english_subs "$type" "$id" "$release"); then
      [ -z "$list" ] || mapfile -t subs <<<"$list"
    else
      say "subtitle lookup failed; continuing without subtitles"
    fi
    if [ "${#subs[@]}" -gt 0 ]; then
      args+=(--sub-file="${subs[0]}")
      if [ "$sync" = 1 ]; then
        # first English audio track, else the first one
        aidx=$(jq '[.streams[] | select(.codec_type == "audio")]
          | (map(select(.tags.language // "" | test("^(en|eng)$"; "i")))[0] // .[0]).index' <<<"$info")
        if [ "$aidx" = null ]; then
          say "no audio track to sync against"
        else
          set -m # own process group, so cleanup stops ffmpeg/ffsubsync too
          sync_subs "$url" "$aidx" "${subs[@]}" >"$tmp/sync.log" 2>&1 &
          syncpid=$!
          set +m
        fi
      fi
    else
      say "no English subtitles found"
    fi
  fi

  local rc=0
  mpv "${args[@]}" "$url" || rc=$?
  if [ -f "$tmp/result" ]; then say "$(<"$tmp/result")"; fi
  exit "$rc"
}

main "$@"
