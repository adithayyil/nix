{
  pkgs,
  lib,
  ...
}:

let
  handy = pkgs.callPackage ../../pkgs/handy { };
  s1Mini = pkgs.callPackage ../../pkgs/s1-mini { };

  # Local cleanup server behind Handy's post-processing (custom provider).
  cleanup = {
    port = 18090;
    model = "s1-mini";
  };

  # Seed only — Handy rewrites this store, so home-manager can't own it after
  # first run. handy_keys reads evdev directly (push-to-talk on Wayland) and
  # needs `input` + /dev/uinput (hosts/think/udev.nix).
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
        selected_model = "handy-computer/parakeet-unified-en-0.6b-gguf/parakeet-unified-en-0.6b-Q8_0.gguf";
        selected_language = "en";
        append_trailing_space = true;
        typing_tool = "wtype";
        show_tray_icon = true;
        theme = "system";
        # Cleanup is the everyday binding; plain transcription is the fallback.
        bindings.transcribe = {
          id = "transcribe";
          name = "Transcribe";
          description = "Converts your speech into text.";
          default_binding = "ctrl+space";
          current_binding = "ctrl+shift+space";
        };
        bindings.transcribe_with_post_process = {
          id = "transcribe_with_post_process";
          name = "Transcribe with Post-Processing";
          description = "Converts your speech into text and applies AI post-processing.";
          default_binding = "ctrl+shift+space";
          current_binding = "super+period";
        };

        # The S1-mini chat template supplies its own system prompt and control
        # line, so the prompt is only the transcript.
        post_process_enabled = true;
        post_process_provider_id = "custom";
        post_process_providers = [
          {
            id = "custom";
            label = "Custom";
            base_url = "http://127.0.0.1:${toString cleanup.port}/v1";
            allow_base_url_edit = true;
            models_endpoint = "/models";
            supports_structured_output = false;
          }
        ];
        post_process_models.custom = cleanup.model;
        post_process_prompts = [
          {
            id = "s1_mini";
            name = "S1-mini";
            prompt = "\${output}";
          }
        ];
        post_process_selected_prompt_id = "s1_mini";
      };
    }
  );
in
{
  home.packages = [
    handy
    pkgs.wtype
  ];

  # Always on, so the first dictation after login has no model-load delay.
  systemd.user.services.s1-mini = {
    Unit.Description = ''"S1-mini" by "Superwhisper" dictation cleanup server'';
    Service = {
      ExecStart = lib.concatStringsSep " " [
        (lib.getExe' pkgs.llama-cpp-vulkan "llama-server")
        (lib.escapeShellArgs [
          "--model"
          "${s1Mini}/share/s1-mini/s1-mini-q4_k_m.gguf"
          "--alias"
          cleanup.model
          "--chat-template-file"
          "${s1Mini}/share/s1-mini/chat-template.jinja"
          "--jinja"
          "--host"
          "127.0.0.1"
          "--port"
          (toString cleanup.port)
          "--n-gpu-layers"
          "99"
          "--ctx-size"
          "4096"
          "--parallel"
          "1"
          "--temp"
          "0"
          "--n-predict"
          "1536"
          "--no-webui"
        ])
      ];
      Restart = "on-failure";
      RestartSec = 5;
    };
    Install.WantedBy = [ "default.target" ];
  };

  home.activation.handySettings = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    _handy_store="$HOME/.local/share/com.pais.handy/settings_store.json"
    if [ ! -e "$_handy_store" ]; then
      $DRY_RUN_CMD mkdir -p "$(dirname "$_handy_store")"
      $DRY_RUN_CMD install -m 0644 ${seed} "$_handy_store"
    fi
  '';
}
