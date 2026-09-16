{
  pkgs,
  lib,
  ...
}:

let
  handy = pkgs.callPackage ../../pkgs/handy { };

  # Seed only — Handy rewrites this store, so home-manager can't own it after
  # first run. handy_keys reads evdev directly (push-to-talk on Wayland) and
  # needs `input` + /dev/uinput (profiles/desktop/udev.nix).
  seed = pkgs.writeText "handy-settings_store.json" (
    builtins.toJSON {
      settings = {
        settings_schema_version = 2;
        push_to_talk = true;
        experimental_enabled = true;
        keyboard_implementation = "handy_keys";
        start_hidden = true;
        autostart_enabled = false;
        audio_feedback = true;
        sound_theme = "pop";
        overlay_style = "minimal";
        overlay_position = "bottom";
        paste_method = "ctrl_shift_v";
        clipboard_handling = "copy_to_clipboard";
        selected_model = "handy-computer/canary-180m-flash-gguf/canary-180m-flash-Q8_0.gguf";
        selected_language = "en";
        append_trailing_space = true;
        typing_tool = "wtype";
        show_tray_icon = true;
        theme = "system";
        bindings.transcribe = {
          id = "transcribe";
          name = "Transcribe";
          description = "Converts your speech into text.";
          default_binding = "ctrl+space";
          current_binding = "super+period";
        };
      };
    }
  );
in
{
  home.packages = [
    handy
    pkgs.wtype
  ];

  home.activation.handySettings = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    _handy_store="$HOME/.local/share/com.pais.handy/settings_store.json"
    if [ ! -e "$_handy_store" ]; then
      $DRY_RUN_CMD mkdir -p "$(dirname "$_handy_store")"
      $DRY_RUN_CMD install -m 0644 ${seed} "$_handy_store"
    fi
  '';
}
