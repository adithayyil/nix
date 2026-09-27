{
  pkgs,
  ...
}:

let
  # mako/libnotify notifications when opencode needs attention.
  notify = pkgs.writeText "opencode-notify.ts" ''
    export const Notify = async ({ $ }: any) => {
      const send = async (title: string, body: string, urgency = "normal") => {
        try {
          await $`notify-send -a opencode -u ''${urgency} ''${title} ''${body}`
        } catch (error) {
          console.error("opencode-notify:", error)
        }
      }

      return {
        event: async ({ event }: any) => {
          if (event.type === "session.idle") await send("opencode", "Session complete")
          else if (event.type === "session.error") await send("opencode", "Session error", "critical")
          else if (event.type === "permission.asked") await send("opencode", "Permission required")
        },
      }
    }
  '';
in
{
  programs.opencode = {
    enable = true;

    settings.plugin = [
      "opencode-direnv"
      "${notify}"
    ];
  };
}
