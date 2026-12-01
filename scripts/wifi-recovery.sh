# Launched by wifi-recovery.service with a private, persistent runtime directory.
iface=$1
state=$RUNTIME_DIRECTORY/state
profile=
failures=0
retry_after=0
if [[ -s $state ]]; then
  read -r profile failures retry_after < "$state"
fi

save_state() {
  printf '%s %d %d\n' "$profile" "$failures" "$retry_after" > "$state"
}

reset_failures() {
  if (( failures > 0 )); then
    failures=0
    save_state
  fi
}

if ! device=$(nmcli -g GENERAL.STATE,GENERAL.CON-UUID,IP4.GATEWAY device show "$iface"); then
  reset_failures
  exit 0
fi
mapfile -t fields <<< "$device"
link_state=${fields[0]%% *}
active=${fields[1]:-}
gateway=${fields[2]:-}

if [[ $link_state == 100 && -n $active && $active != -- && -n $gateway && $gateway != -- ]] &&
  ping -4 -n -q -I "$iface" -c 3 -W 1 -- "$gateway" >/dev/null; then
  if [[ $profile != "$active" ]]; then
    echo "Remembered the active Wi-Fi profile on $iface"
    profile=$active
  fi
  failures=0
  save_state
  exit 0
fi

# Only recover a previously working profile. Leave active connection attempts,
# a deliberately disabled radio, and unfamiliar profiles alone.
if [[ -z $profile ]] ||
  [[ $link_state != 30 && ( $link_state != 100 || $active != "$profile" ) ]] ||
  [[ $(nmcli radio wifi) != enabled ]]; then
  reset_failures
  exit 0
fi

read -r uptime _ < /proc/uptime
now=${uptime%%.*}
if (( now < retry_after )); then
  exit 0
fi

failures=$((failures + 1))
if (( failures < 3 )); then
  save_state
  exit 0
fi

failures=0
retry_after=$((now + 600))
save_state
if [[ $(nmcli -g connection.autoconnect connection show uuid "$profile") != yes ]]; then
  echo "Skipping Wi-Fi recovery on $iface: saved profile is not set to autoconnect"
  exit 0
fi

echo "Wi-Fi gateway unreachable for three checks; reconnecting $iface (10 minute cooldown)"
if [[ $link_state == 100 ]]; then
  nmcli --wait 5 connection down uuid "$profile" >/dev/null || echo "Could not deactivate the profile; trying to activate it anyway"
fi
nmcli --wait 35 connection up uuid "$profile" ifname "$iface" >/dev/null
