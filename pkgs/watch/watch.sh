# watch: find a film or episode, pick a stream, and play it in mpv with
# English subtitles synced to the audio. Remembers where you stopped.
#
# ~/.config/watch/config (sourced):
#   TORBOX_KEY=...  TorBox API key; streams come from Torrentio and Comet
#   ADDONS=(...)    more Stremio addon links to ask
# ~/.local/state/watch/progress: title id, video id, seconds, finished, title

readonly CINEMETA=https://v3-cinemeta.strem.io
readonly OPENSUBS=https://opensubtitles-v3.strem.io
readonly TORRENTIO=https://torrentio.strem.fun
readonly COMET=https://comet.elfhosted.com
readonly STATE=${XDG_STATE_HOME:-$HOME/.local/state}/watch/progress
readonly DONE_PERCENT=92
readonly SUB_CANDIDATES=3

# shellcheck disable=SC2016 # jq, not shell
readonly JQ_STREAMS='
  # error notices sent as streams (bad key, expired plan)
  def placeholder: (.url // "" | test("/videos/[a-z0-9_]+\\.mp4$"; "i"))
    or (.name // "" | test("❌|\\berror\\b"; "i"));
  def cached: .name // "" | test("⚡|\\+\\]");
  def file: .behaviorHints.filename // (.title // .description // .name // "" | split("\n")[0]);
  # the same torrent and file, whichever addon found it
  def release: [(.behaviorHints.bingeGroup // "") + " " + (.url // "") | match("[0-9a-f]{40}"; "i").string][0] as $hash
    | "\($hash // "")/\(file)" | ascii_downcase;
  def res: [.name // "", file | match("2160p|4k|1440p|1080p|720p|576p|480p"; "i").string][0] // ""
    | ascii_downcase | sub("4k"; "2160p");
  def res_rank: {"2160p": 4, "1440p": 3, "1080p": 2, "720p": 1}[res] // 0;
  def bytes: .behaviorHints.videoSize // ([.title // .description // "" | capture("💾 ?(?<n>[0-9.]+) ?(?<u>[KMGT])B")][0]
    | if . then (.n | tonumber) * pow(1000; .u as $u | "KMGT" | index($u) + 1) else null end);
  def size: bytes | if . == null then ""
    elif . >= 1e9 then (. / 1e8 | round) as $d | "\($d / 10 | floor).\($d % 10) GB"
    else "\(. / 1e6 | round) MB" end;
  def pad($n): . + " " * ($n - length);
  def lpad($n): " " * ($n - length) + .;
  # "⚡ 1080p   1.2 GB  Show.S01E01.1080p.mkv", ⚡ = cached
  def row: "\(if cached then "⚡" else "  " end) \(res | pad(5))  \(size | lpad(7))  \(file | gsub("\\s+"; " "))";
'

say() { printf 'watch: %s\n' "$*" >&2; }
die() { say "$@"; exit 1; }
get() { curl -fsL --retry 2 --connect-timeout 10 --max-time 30 "$@"; }
hms() { printf '%d:%02d:%02d' $(($1 / 3600)) $(($1 / 60 % 60)) $(($1 % 60)); }

usage() {
  cat <<'EOF'
usage: watch [options] <title | imdb id> [sNeN]
       watch            continue something you've started
  sNeN             play that episode, e.g. watch severance s1e3
  -c, --continue   play the unfinished or next episode, without the picker
  --from-start     don't resume from the saved position
  -b, --best       play the first stream that works, without the picker
  --no-sync        use subtitles as downloaded
EOF
}

load_config() {
  local config=${XDG_CONFIG_HOME:-$HOME/.config}/watch/config
  ADDONS=()
  # shellcheck disable=SC1090
  [ ! -f "$config" ] || . "$config"
  sources=("${ADDONS[@]}")
  if [ -n "${TORBOX_KEY:-}" ]; then
    sources+=("$TORRENTIO/qualityfilter=scr,cam|torbox=$TORBOX_KEY" "$COMET/$(comet_config "$TORBOX_KEY")")
  fi
  sources=("${sources[@]%/manifest.json}")
  [ "${#sources[@]}" -gt 0 ] || die "no sources; set TORBOX_KEY in $config"
}

# TorBox key -> Comet's settings, as base64url
comet_config() {
  jq -nc --arg k "$1" '{cachedOnly: true, removeTrash: true, resultFormat: ["all"],
    deduplicateStreams: true, enableTorrent: false,
    debridServices: [{service: "torbox", apiKey: $k}],
    languages: {required: [], allowed: [], exclude: [], preferred: []},
    resolutions: {}, options: {}}' | base64 -w0 | tr '+/' '-_'
}

# Progress

# title id -> "video id<TAB>seconds<TAB>finished"
progress_get() {
  [ ! -f "$STATE" ] || awk -F'\t' -v k="$1" '$1 == k { print $2 "\t" $3 "\t" $4 }' "$STATE"
}

progress_put() { # title id, video id, seconds, finished, title
  mkdir -p "${STATE%/*}"
  { [ ! -f "$STATE" ] || awk -F'\t' -v k="$1" '$1 != k' "$STATE"; printf '%s\t%s\t%s\t%s\t%s\n' "$@"; } >"$STATE.tmp"
  mv "$STATE.tmp" "$STATE"
}

# latest first, as "title id<TAB>label"; finished films left out
progress_rows() {
  [ ! -f "$STATE" ] || tac "$STATE" | awk -F'\t' -v OFS='\t' '
    function hms(s) { return sprintf("%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60) }
    {
      show = split($2, p, ":") == 3
      if (!show && $4) next
      print $1, ($5 != "" ? $5 : $1) "  " (show ? sprintf("S%02dE%02d  ", p[2], p[3]) : "") ($4 ? "watched, next up" : "at " hms($3))
    }'
}

# Lookups

# rows are "<fields><TAB><label>"; prints the chosen row, or nothing.
# $2: row number to start on
pick() {
  fzf --delimiter='\t' --with-nth=-1 --no-sort --select-1 --exit-0 \
    --height=50% --reverse --prompt="$1" ${2:+--bind="load:pos($2)"} || true
}

# shellcheck disable=SC2016 # jq, not shell
readonly JQ_TITLE='def title_row($t): "\(.name) (\(.releaseInfo // "?" | split("–")[0]))" as $n
  | [$t, .id, $n, "\($n) [\($t)]"] | @tsv;'

# query or IMDb id, types -> "type<TAB>id<TAB>title<TAB>label"
search_titles() {
  local type types meta
  read -ra types <<<"${2:-movie series}"
  if [[ $1 =~ ^tt[0-9]+$ ]]; then
    # Cinemeta answers for any id as either type; a show has episodes
    meta=$(get "$CINEMETA/meta/series/$1.json") || true
    if jq -e '.meta.videos | length > 0' >/dev/null 2>&1 <<<"$meta"; then
      type=series
    elif [[ " ${types[*]} " == *" movie "* ]]; then
      type=movie
      meta=$(get "$CINEMETA/meta/movie/$1.json") || true
    else
      return 0
    fi
    jq -r --arg t "$type" "$JQ_TITLE"'.meta | select(.name) | title_row($t)' <<<"$meta" 2>/dev/null || true
    return 0
  fi
  for type in "${types[@]}"; do
    get "$CINEMETA/catalog/$type/top/search=$(jq -rn --arg q "$1" '$q | @uri').json" |
      jq -r --arg t "$type" "$JQ_TITLE"'(.metas // [])[:10][] | title_row($t)' || return 1
  done
}

# show id -> "episode id<TAB>label", aired only, specials last. Cinemeta
# sometimes leaves the episodes out, hence the retries.
list_episodes() {
  local meta try
  for try in 1 2 3; do
    meta=$(get "$CINEMETA/meta/series/$1.json") &&
      jq -e '.meta.videos | length > 0' >/dev/null 2>&1 <<<"$meta" && break
    meta=
    [ "$try" = 3 ] || sleep "$try"
  done
  [ -n "$meta" ] || return 1
  jq -r 'def pad: tostring | if length < 2 then "0" + . else . end;
    (now | todate) as $now
    | .meta.videos
    | map(select(.season and .episode and (.released // "") <= $now))
    | sort_by(.season == 0, .season, .episode)[]
    | [.id, "S\(.season | pad)E\(.episode | pad)  \(.name // .title // "")"] | @tsv' <<<"$meta"
}

# type, id -> JSON array of releases, each a list of copies from different
# sources, best first: cached, then by resolution, then each source's ranking
fetch_streams() {
  local i src notice ok=
  for i in "${!sources[@]}"; do
    get "${sources[i]}/stream/$1/$2.json" >"$tmp/src$i.json" &
  done
  wait
  for i in "${!sources[@]}"; do
    src=${sources[i]#*://}
    src=${src%%/*}
    if ! jq -e '.streams | type == "array"' "$tmp/src$i.json" >/dev/null 2>&1; then
      say "$src: lookup failed"
      continue
    fi
    ok=1
    notice=$(jq -r "$JQ_STREAMS"'first(.streams[] | select(placeholder)
      | .title // .description // .name | gsub("\\s+"; " ")) // empty' "$tmp/src$i.json")
    [ -z "$notice" ] || say "$src: $notice"
    jq -c --arg src "$src" "$JQ_STREAMS"'.streams | to_entries[]
      | .value + {_src: $src, _rank: .key} | select(.url and (placeholder | not))' \
      "$tmp/src$i.json" >"$tmp/streams$i.jsonl"
  done
  [ -n "$ok" ] || return 1
  cat "$tmp"/streams*.jsonl | jq -sc "$JQ_STREAMS"'sort_by((cached | not), -res_rank, ._rank)
    | reduce .[] as $s ({keys: [], copies: {}}; ($s | release) as $k
        | if .copies[$k] then .copies[$k] += [$s] else .keys += [$k] | .copies[$k] = [$s] end)
    | [.copies[.keys[]]]'
}

# url -> its ffprobe streams. Fails without video or under two minutes: the
# "downloading" and "failed" clips addons serve in place of a file.
probe() {
  timeout 45 ffprobe -v error -rw_timeout 20000000 -of json \
    -show_entries format=duration:stream=index,codec_type:stream_tags=language "$1" |
    jq -ce 'select(any(.streams[]?; .codec_type == "video") and (.format.duration // "0" | tonumber) >= 120)'
}

# type, id, release name -> English subtitle URLs, closest release name first
english_subs() {
  get "$OPENSUBS/subtitles/$1/$2.json" | jq -r --arg rel "$3" --argjson n "$SUB_CANDIDATES" '
    def words: ascii_downcase | [scan("[a-z0-9]+")] | unique;
    ($rel | words) as $want
    | [.subtitles[]? | select(.lang == "eng") | {url, s: (.movieReleaseName // "" | words | . - (. - $want) | length)}]
    | sort_by(-.s) | map(.url) | reduce .[] as $u ([]; if any(.[]; . == $u) then . else . + [$u] end)
    | .[:$n][]'
}

# Subtitle sync

mpv_cmd() {
  jq -nc '{command: $ARGS.positional}' --args "$@" |
    socat - "UNIX-CONNECT:$tmp/mpv.sock" >/dev/null 2>&1 || true
}
osd() { mpv_cmd show-text "$1" 5000; }
sync_problem() { printf '%s\n' "$1" >"$tmp/result"; osd "$1"; }

# Runs beside mpv. Times each candidate against the speech in short samples
# across the film, so drift and cuts show, and swaps in the best one whose
# samples agree, unless what mpv shows is already in sync.
sync_subs() { # stream url, audio stream, duration, subtitle urls...
  local url=$1 aidx=$2 dur=$3 i=0 s start need wins=() best delta scale file
  shift 3
  for s; do get -o "$tmp/raw$((i++)).srt" "$s" || true; done
  [ -s "$tmp/raw0.srt" ] || { sync_problem "subtitles not synced: download failed"; return; }

  if [ "${dur%.*}" -ge 600 ]; then
    for i in 10 30 50 70 90; do wins+=($((${dur%.*} * i / 100 - 45))); done
    need=3
  else
    wins=(0) need=1
  fi
  for start in "${wins[@]}"; do
    timeout 300 ffmpeg -nostdin -v error -rw_timeout 20000000 -ss "$start" -t 90 -i "$url" \
      -map "0:$aidx" -vn -ac 1 -ar 16000 -y "$tmp/w$start.wav" &&
      COLUMNS=200 timeout 300 ffsubsync "$tmp/w$start.wav" --serialize-speech \
        -i "$tmp/raw0.srt" -o /dev/null >/dev/null 2>&1 &
  done
  wait
  for i in "${!wins[@]}"; do
    start=${wins[i]}
    if [ -f "$tmp/w$start.npz" ]; then wins[i]=$start:$tmp/w$start.npz; else unset 'wins[i]'; fi
  done
  [ "${#wins[@]}" -ge "$need" ] || { sync_problem "subtitles not synced: can't read audio"; return; }

  best=$(watch-subsync fit "${wins[@]}" -- "$tmp"/raw*.srt |
    awk -v need="$need" '$5 >= need && $4 <= 1' | sort -rn | head -1) || true
  [ -n "$best" ] || { sync_problem "subtitles not synced: no match"; return; }
  read -r _ delta scale _ _ file <<<"$best"
  if [ "$file" = "$tmp/raw0.srt" ] && awk -v d="$delta" -v k="$scale" 'BEGIN { exit !(d * d < 0.09 && k == 1) }'; then
    osd "subtitles in sync"
    return
  fi
  watch-subsync apply "$delta" "$scale" "$file" "$tmp/synced.srt" ||
    { sync_problem "subtitles not synced: can't rewrite them"; return; }
  mpv_cmd sub-remove
  mpv_cmd sub-add "$tmp/synced.srt" select English eng
  osd "subtitles synced ($(printf '%+.2f' "$delta")s$([ "$scale" = 1.000000 ] || printf ', ×%s' "$scale"))"
}

# Steps of main; they share its variables

choose_title() { # query, types
  local titles row
  titles=$(search_titles "$1" "$2") || die "$1: lookup failed"
  [ -n "$titles" ] || die "$1: no match"
  row=$(pick 'title> ' <<<"$titles")
  [ -n "$row" ] || exit 0
  IFS=$'\t' read -r type key title _ <<<"$row"
}

# sets id and label; episode is ":S:E" or empty
choose_episode() {
  local episodes row n="" mark=""
  episodes=$(list_episodes "$key") || die "$title: episode lookup failed"
  [ -n "$episodes" ] || die "$title: no aired episodes"
  if [ -n "$1" ]; then
    row=$(awk -F'\t' -v v="$key$1" '$1 == v' <<<"$episodes")
    [ -n "$row" ] || die "$title: no episode $2"
  else
    if [ -n "$last" ]; then
      local target=$last
      if [ "$finished" = 1 ]; then
        target=$(awk -F'\t' -v v="$last" 'f { print $1; exit } $1 == v { f = 1 }' <<<"$episodes")
        mark=next
        [ -n "$target" ] || target=$last mark="last watched"
      else
        mark="resume $(hms "$pos")"
      fi
      n=$(awk -F'\t' -v v="$target" '$1 == v { print NR; exit }' <<<"$episodes")
    fi
    if [ "$cont" = 1 ] && [ -n "$n" ]; then
      row=$(awk -v n="$n" 'NR == n' <<<"$episodes")
    else
      [ -z "$n" ] || episodes=$(awk -v n="$n" -v m="$mark" 'NR == n { $0 = $0 "  ← " m } 1' <<<"$episodes")
      row=$(pick 'episode> ' "$n" <<<"$episodes")
      [ -n "$row" ] || exit 0
    fi
  fi
  id=${row%%$'\t'*}
  label="$title ${row#*$'\t'}"
  label=${label%%  *}
}

# sets stream, url and info (its ffprobe streams)
choose_stream() {
  local groups list row idx copies j
  groups=$(fetch_streams "$type" "$id") || die "$label: stream lookup failed"
  list=$(jq -r "$JQ_STREAMS"'to_entries[] | [.key, (.value[0] | row)] | @tsv' <<<"$groups")
  [ -n "$list" ] || die "$label: no streams"
  while :; do
    if [ "$best" = 1 ]; then row=$(head -1 <<<"$list"); else row=$(pick 'stream> ' <<<"$list"); fi
    [ -n "$row" ] || exit 0
    idx=${row%%$'\t'*}
    copies=$(jq --argjson i "$idx" '.[$i] | length' <<<"$groups")
    for ((j = 0; j < copies; j++)); do
      stream=$(jq -c --argjson i "$idx" --argjson j "$j" '.[$i][$j]' <<<"$groups")
      url=$(jq -r .url <<<"$stream")
      info=$(probe "$url") && return
      say "$(jq -r ._src <<<"$stream"): dead stream"
    done
    list=$(awk -F'\t' -v i="$idx" '$1 != i' <<<"$list")
    [ -n "$list" ] || die "$label: no working streams"
  done
}

# adds subtitles to the mpv args and starts syncing them
add_subtitles() {
  # the file's own English subtitles are in sync; --slang picks them
  jq -e 'any(.streams[]; .codec_type == "subtitle" and (.tags.language // "" | test("^(en|eng)$"; "i")))' \
    >/dev/null <<<"$info" && return
  local subs=() aidx
  mapfile -t subs < <(english_subs "$type" "$id" "$(jq -r '.behaviorHints.filename // ""' <<<"$stream")")
  [ "${#subs[@]}" -gt 0 ] || { say "no English subtitles"; return; }
  args+=(--sub-file="${subs[0]}")
  [ "$sync" = 1 ] || return 0
  aidx=$(jq '[.streams[] | select(.codec_type == "audio")]
    | (map(select(.tags.language // "" | test("^(en|eng)$"; "i"))) + .)[0].index' <<<"$info")
  [ "$aidx" != null ] || { say "no audio track; subtitles not synced"; return; }
  set -m # own process group, so cleanup stops it whole
  sync_subs "$url" "$aidx" "$(jq -r '.format.duration' <<<"$info")" "${subs[@]}" >"$tmp/sync.log" 2>&1 &
  syncpid=$!
  set +m
}

# shellcheck disable=SC2329 # runs on EXIT
cleanup() {
  [ -z "${syncpid:-}" ] || kill -- -"$syncpid" 2>/dev/null || true
  rm -rf "$tmp"
}

main() {
  local best=0 sync=1 cont=0 fresh=0
  while [ "$#" -gt 0 ]; do
    case $1 in
      -b | --best) best=1 ;;
      -c | --continue) cont=1 ;;
      --from-start) fresh=1 ;;
      --no-sync) sync=0 ;;
      -h | --help) usage; exit ;;
      --) shift; break ;;
      -*) say "unknown option: $1"; usage >&2; exit 2 ;;
      *) break ;;
    esac
    shift
  done

  if [ "$#" -eq 0 ]; then
    local rows choice
    rows=$(progress_rows)
    [ -n "$rows" ] || { usage >&2; exit 2; }
    choice=$(fzf --delimiter='\t' --with-nth=-1 --no-sort --height=50% --reverse \
      --prompt='continue> ' <<<"$rows") || exit 0
    set -- "${choice%%$'\t'*}"
    cont=1
  fi

  # trailing sNeN: ":S:E", the end of the episode's id
  local episode="" episode_name=""
  if [ "$#" -ge 2 ] && [[ ${!#} =~ ^[sS]([0-9]+)[eE]([0-9]+)$ ]]; then
    episode=":$((10#${BASH_REMATCH[1]})):$((10#${BASH_REMATCH[2]}))"
    episode_name=$(printf 'S%02dE%02d' "$((10#${BASH_REMATCH[1]}))" "$((10#${BASH_REMATCH[2]}))")
    set -- "${@:1:$#-1}"
  fi

  local sources=() type key title id label last="" pos=0 finished=0 stream url info args=()
  load_config
  tmp=$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/watch.XXXXXX")
  trap cleanup EXIT

  choose_title "$*" "${episode:+series}"
  IFS=$'\t' read -r last pos finished <<<"$(progress_get "$key")"
  id=$key label=$title
  [ "$type" != series ] || choose_episode "$episode" "$episode_name"

  args=(--force-seekable=yes --title="$label" "--slang=en,eng" --input-ipc-server="$tmp/mpv.sock"
    --script="$WATCH_PROGRESS_LUA" --script-opts="watch-progress=$tmp/progress")
  if [ "$fresh" = 0 ] && [ "$last" = "$id" ] && [ "$finished" != 1 ] && [ "${pos:-0}" -gt 30 ]; then
    args+=(--start="$pos")
    say "resuming at $(hms "$pos")"
  fi

  choose_stream
  add_subtitles

  local rc=0 at pct
  mpv "${args[@]}" "$url" || rc=$?
  [ ! -f "$tmp/result" ] || say "$(<"$tmp/result")"
  if read -r at pct 2>/dev/null <"$tmp/progress"; then
    if [ "$pct" -ge "$DONE_PERCENT" ]; then
      progress_put "$key" "$id" 0 1 "$title"
    else
      progress_put "$key" "$id" "$at" 0 "$title"
    fi
  fi
  exit "$rc"
}

main "$@"
