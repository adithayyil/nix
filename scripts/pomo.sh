#!/usr/bin/env bash
# pomo                       -> session 1, 25/5
# pomo [session#]            -> resume numbering
# pomo [work] [break]        -> custom times, session 1
# pomo [session#] [work] [break]
#   loops until Ctrl-C

set -euo pipefail

die() { echo "pomo: $*" >&2; exit 2; }
is_pos_int() { [[ $1 =~ ^[0-9]+$ ]] && (( $1 > 0 )); }

case $# in
  0) n=1;   work=25; brk=5  ;;
  1) n=$1;  work=25; brk=5  ;;
  2) n=1;   work=$1; brk=$2 ;;
  *) n=$1;  work=$2; brk=$3 ;;
esac

is_pos_int "$work" || die "work duration must be a positive integer"
is_pos_int "$brk" || die "break duration must be a positive integer"
[[ $n =~ ^[0-9]+$ ]] || die "session number must be a non-negative integer"

break_screen() {  # fullscreen foot window, counts down brk, then exits
  ( sleep 0.3; swaymsg '[app_id=pomobreak] fullscreen enable' >/dev/null 2>&1 || true ) &
  BRK=$brk N=$n LC_ALL=C.UTF-8 foot -a pomobreak bash -c '
    iris=$'"'"'\033[1;38;2;144;122;169m'"'"'; dim=$'"'"'\033[38;2;144;140;170m'"'"'; rst=$'"'"'\033[0m'"'"'
    trap "tput cnorm" EXIT; tput civis 2>/dev/null
    sleep 1  # let swaymsg fullscreen settle, then measure
    cols=$(tput cols); top=$(( $(tput lines) / 2 - 2 )); printf "\033[2J"
    c() { printf "%*s%b%s%b\n" $(( (cols - ${#1}) / 2 )) "" "$2" "$1" "$rst"; }
    for ((s=BRK*60; s>0; s--)); do
      printf "\033[H"; for ((i=0; i<top; i++)); do echo; done  # home, no clear = no blink
      c "take a break" "$iris"; echo
      c "$(printf "%d:%02d" $((s/60)) $((s%60)))" "$dim"; echo
      c "#$N done" "$dim"
      sleep 1
    done' 2>/dev/null
}

while :; do
  for ((s=work*60; s>0; s--)); do
    printf '\r#%d  work  %d:%02d ' "$n" $((s/60)) $((s%60)); sleep 1
  done
  printf '\n'
  break_screen
  ((++n))
done
