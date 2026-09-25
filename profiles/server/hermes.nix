{
  config,
  hermes-agent,
  ...
}:

{
  imports = [ hermes-agent.nixosModules.default ];

  services.hermes-agent = {
    enable = true;
    addToSystemPackages = true;

    settings = {
      model = {
        provider = "opencode-go";
        default = "opencode-go/space-bunny-free";
      };

      agent.max_turns = 100;

      terminal = {
        backend = "local";
        timeout = 180;
      };

      compression = {
        enabled = true;
        threshold = 0.5;
        target_ratio = 0.2;
        protect_last_n = 20;
      };

      tool_output = {
        max_bytes = 50000;
        max_lines = 2000;
      };

      memory = {
        memory_enabled = true;
        user_profile_enabled = true;
      };
    };

    environmentFiles = [ config.sops.secrets."hermes/env".path ];

    workingDirectory = "/var/lib/hermes/workspace";

    restart = "always";
    restartSec = 5;
  };

  # addToSystemPackages points the interactive CLI at the 2770 service state
  # dir. The module only wires host users into the service group in container
  # mode, so native mode needs the group membership declared here.
  users.users.adi.extraGroups = [ config.services.hermes-agent.group ];
}
