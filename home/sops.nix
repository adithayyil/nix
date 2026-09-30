{
  config,
  ...
}:

{
  sops.defaultSopsFile = ../secrets/think.yaml;
  sops.age.keyFile = "${config.xdg.configHome}/sops/age/keys.txt";

  # declaration only exists to feed the template below
  sops.secrets."opencode/go-api-key" = { };
  sops.templates."agent-env" = {
    path = "${config.xdg.configHome}/agent.env";
    content = ''
      export OPENCODE_API_KEY=${config.sops.placeholder."opencode/go-api-key"}
    '';
  };
}
