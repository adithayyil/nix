#!/usr/bin/env bash

# fetches firefox ext guid + latest xpi url from an link or slug
# output is a snippet for programs/firefox.nix `ExtensionSettings`
#
# usage: ./ff-ext.sh <url-or-slug>
#   ./ff-ext.sh https://addons.mozilla.org/en-CA/firefox/addon/vimium-ff/
#   ./ff-ext.sh vimium-ff

set -euo pipefail

if [ $# -lt 1 ]; then
  echo "usage: $0 <url-or-slug>" >&2
  exit 1
fi

input=$1
slug=$(echo "$input" | sed -E 's#.*/addon/([^/?#]+).*#\1#')

api="https://addons.mozilla.org/api/v5/addons/addon/${slug}/"
json=$(curl -fsSL "$api")

guid=$(echo "$json" | jq -r '.guid')
name=$(echo "$json" | jq -r '.name["en-US"] // .name | tostring')
xpi=$(echo "$json"  | jq -r '.current_version.file.url // .current_version.files[0].url')
ver=$(echo "$json"  | jq -r '.current_version.version')

cat <<EOF
# ${name} (${ver})
"${guid}" = {
  install_url = "${xpi}";
  installation_mode = "force_installed";
  private_browsing = true;
};
EOF
