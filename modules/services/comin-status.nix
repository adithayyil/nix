{
  config,
  lib,
  pkgs,
  ...
}:

let
  reportStatus = pkgs.writeShellApplication {
    name = "comin-report-status";
    runtimeInputs = [
      pkgs.curl
      pkgs.jq
      pkgs.util-linux
    ];
    text = ''
      log() {
        logger -t comin-report-status -p "user.$1" -- "$2" || printf '%s\n' "$2" >&2
      }

      sha=''${COMIN_GIT_SHA:-}
      context=comin/${lib.escapeShellArg config.services.comin.hostname}
      if [[ ! $sha =~ ^([[:xdigit:]]{40}|[[:xdigit:]]{64})$ ]]; then
        log warning "$context: no valid commit SHA; skipping status"
        exit 0
      fi

      phase=''${COMIN_PHASE:-}
      status=''${COMIN_STATUS:-}
      case "$phase/$status" in
        build/built|build/'already built'|build/failed)
          context+=/build
          # The pinned comin can pass "built" even when COMIN_ERROR_MSG is set.
          if [[ $status == failed || -n ''${COMIN_ERROR_MSG:-} ]]; then
            state=failure
            description="NixOS build failed; see comin journal"
          else
            state=success
            description="NixOS build succeeded"
          fi
          ;;
        deploy/done)
          state=success
          description="NixOS deployment succeeded"
          ;;
        deploy/failed)
          state=failure
          description="NixOS deployment failed; see comin journal"
          ;;
        *)
          log warning "$context $sha: unexpected comin phase or status; skipping report"
          exit 0
          ;;
      esac

      if [[ -z ''${CREDENTIALS_DIRECTORY:-} ]] ||
         ! token=$(<"$CREDENTIALS_DIRECTORY/comin-codeberg-token") ||
         [[ ! $token =~ ^[A-Za-z0-9._~-]+$ ]]; then
        log warning "$context $sha: missing or invalid Codeberg status credential"
        exit 0
      fi

      payload=$(jq -cn --arg state "$state" --arg context "$context" \
        --arg description "$description" '{ $state, $context, $description }')
      if response=$(printf 'Authorization: token %s\n' "$token" |
        curl --disable --silent --show-error --fail --output /dev/null --write-out '%{http_code}' \
          --connect-timeout 5 --max-time 8 --retry 2 --retry-connrefused --retry-max-time 15 \
          --header @- --header 'Content-Type: application/json' --data "$payload" \
          "https://codeberg.org/api/v1/repos/adithayyil/nix/statuses/$sha") &&
        [[ $response == 2[0-9][0-9] ]]; then
        log info "$context $sha: reported $state"
      else
        log warning "$context $sha: could not report $state (Codeberg HTTP ''${response:-000})"
      fi
    '';
  };
  hook = lib.getExe reportStatus;
in
{
  sops.secrets."codeberg/status-token".sopsFile = ../../secrets/comin.yaml;

  services.comin = {
    postBuildCommand = hook;
    postDeploymentCommand = hook;
  };
  systemd.services.comin.serviceConfig.LoadCredential = [
    "comin-codeberg-token:${config.sops.secrets."codeberg/status-token".path}"
  ];
}
