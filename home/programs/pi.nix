{
  config,
  lib,
  pkgs,
  ...
}:

let
  configDir = "${config.home.homeDirectory}/nix/home/pi";
  llamaQwen4 = pkgs.callPackage ../../pkgs/llama-cpp-qwen4 { };
  qwen4Model = "${config.home.homeDirectory}/mdl/qwen4-35b-a3b/Qwen4-35B-A3B-UD-IQ3_XXS-00001-of-00002.gguf";
in
{
  # Start manually; keep the model on disk when idle.
  systemd.user.services.qwen4 = {
    Unit = {
      Description = "Local Qwen4 inference server";
      ConditionPathExists = qwen4Model;
    };
    Service.ExecStart = lib.concatStringsSep " " [
      (lib.getExe llamaQwen4)
      (lib.escapeShellArgs [
        "--model"
        qwen4Model
        "--alias"
        "qwen4-35b-a3b"
        "--host"
        "127.0.0.1"
        "--port"
        "18947"
        "--cors-origins"
        "localhost"
        "--n-gpu-layers"
        "0"
        "--ctx-size"
        "16384"
        "--parallel"
        "1"
        "--threads"
        "8"
        "--threads-batch"
        "8"
        "--batch-size"
        "512"
        "--ubatch-size"
        "128"
        "--ctx-checkpoints"
        "4"
        "--no-mmproj"
        "--load-mode"
        "mmap"
        "--lazy-mode"
        "on"
        "--override-tensor"
        "per_layer_token_embd=CPU"
        "--sleep-idle-seconds"
        "300"
      ])
    ];
  };

  programs.pi-coding-agent = {
    enable = true;

    # nixpkgs ships no npm, which pi shells out to for settings.packages
    extraPackages = [ pkgs.nodejs ];

    configDir = configDir;

    package = pkgs.pi-coding-agent.overrideAttrs (prev: {
      postFixup = (prev.postFixup or "") + ''
        wrapProgram $out/bin/pi --set PI_CODING_AGENT_DIR ${lib.escapeShellArg configDir}
      '';
    });
  };
}
