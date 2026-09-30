{ config, pkgs, ... }:

let
  reportStatus = pkgs.writeShellScript "comin-report-status" ''
    set -eu
    case "$COMIN_STATUS" in
      done) state=success ;;
      *) state=failure ;;
    esac
    ${pkgs.curl}/bin/curl -fsS -X POST \
      -H "Authorization: token $(${pkgs.coreutils}/bin/cat ${
        config.sops.secrets."codeberg/status-token".path
      })" \
      -H "Content-Type: application/json" \
      "https://codeberg.org/api/v1/repos/adithayyil/nix/statuses/$COMIN_GIT_SHA" \
      -d "{\"state\":\"$state\",\"context\":\"comin/$COMIN_HOSTNAME\",\"description\":\"$COMIN_STATUS\"}"
  '';
in
{
  sops.secrets."codeberg/status-token" = { };

  # server polls the repo and rebuilds itself locally on push to main.
  services.comin = {
    enable = true;
    buildTimeout = 3600;
    postDeploymentCommand = reportStatus;
    remotes = [
      {
        name = "origin";
        url = "https://codeberg.org/adithayyil/nix.git";
        branches.main.name = "main";
      }
    ];
  };
}
