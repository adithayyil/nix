{
  config,
  lib,
  pkgs,
  ...
}:

{
  services.greetd = {
    enable = true;
    settings = {
      default_session = {
        command = "${pkgs.tuigreet}/bin/tuigreet --time --remember --theme border=#907aa9;text=#575279;prompt=#907aa9;time=#797593;action=#907aa9;button=#575279;container=#faf4ed;input=#fffaf3;background=#faf4ed --cmd sway";
        user = "greeter";
      };
    };
  };
}
