{
  config,
  ...
}:

{
  sops.defaultSopsFile = ../secrets/secrets.yaml;
  sops.age.keyFile = "${config.xdg.configHome}/sops/age/keys.txt";

  sops.secrets."opencode/go-api-key".mode = "0400";

  # for agents
  sops.templates."agent-env" = {
    path = "${config.xdg.configHome}/agent.env";
    mode = "0400";
    content = ''
      export OPENCODE_API_KEY=${config.sops.placeholder."opencode/go-api-key"}
    '';
  };
}
