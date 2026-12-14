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
      if [[ ! $sha =~ ^[[:xdigit:]]{40}$ ]]; then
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

      # Comin runs as root and manages its own restart after activation.
      # Read the current secret for every report so rotation needn't restart it.
      credential=${lib.escapeShellArg config.sops.secrets."github/status-token".path}
      if [[ ! -r $credential ]] || ! token=$(<"$credential") ||
         [[ ! $token =~ ^[A-Za-z0-9._~-]+$ ]]; then
        log warning "$context $sha: missing or invalid GitHub status credential"
        exit 0
      fi

      payload=$(jq -cn --arg state "$state" --arg context "$context" \
        --arg description "$description" '{ $state, $context, $description }')
      if response=$(printf 'Authorization: Bearer %s\n' "$token" |
        curl --disable --silent --show-error --fail --output /dev/null --write-out '%{http_code}' \
          --connect-timeout 5 --max-time 8 --retry 2 --retry-connrefused --retry-max-time 15 \
          --header @- --header 'Accept: application/vnd.github+json' \
          --header 'X-GitHub-Api-Version: 2022-11-28' --header 'Content-Type: application/json' \
          --data "$payload" "https://api.github.com/repos/adithayyil/nix/statuses/$sha") &&
        [[ $response == 201 ]]; then
        log info "$context $sha: reported $state"
      else
        log warning "$context $sha: could not report $state (GitHub HTTP ''${response:-000})"
      fi
    '';
  };
  hook = lib.getExe reportStatus;
in
{
  sops.secrets."github/status-token".sopsFile = ../../secrets/comin.yaml;

  services.comin = {
    postBuildCommand = hook;
    postDeploymentCommand = hook;
  };
}
