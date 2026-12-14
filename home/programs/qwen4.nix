{
  config,
  lib,
  pkgs,
  ...
}:

let
  llamaQwen4 = pkgs.callPackage ../../pkgs/llama-cpp-qwen4 { };
  modelFile = "${config.home.homeDirectory}/mdl/qwen4-35b-a3b/Qwen4-35B-A3B-UD-IQ3_XXS-00001-of-00002.gguf";
  modelId = "qwen4-35b-a3b";
  port = 18947;
  contextWindow = 16384;
in
{
  programs.pi-coding-agent.models.providers.think-local = {
    baseUrl = "http://127.0.0.1:${toString port}/v1";
    api = "openai-completions";
    apiKey = "local";
    models = [
      {
        id = modelId;
        name = "Qwen4 35B A3B (think)";
        reasoning = true;
        input = [ "text" ];
        inherit contextWindow;
        maxTokens = 2048;
        thinkingLevelMap = {
          off = "off";
          minimal = null;
          medium = null;
          xhigh = "xhigh";
        };
        compat = {
          maxTokensField = "max_tokens";
          supportsReasoningEffort = true;
          thinkingFormat = "openai";
          thinkingTokenBudgetField = "thinking_budget_tokens";
        };
      }
    ];
  };

  # Start manually; keep the model on disk when idle.
  systemd.user.services.qwen4 = {
    Unit = {
      Description = "Local Qwen4 inference server";
      ConditionPathExists = modelFile;
    };
    Service.ExecStart = lib.concatStringsSep " " [
      (lib.getExe llamaQwen4)
      (lib.escapeShellArgs [
        "--model"
        modelFile
        "--alias"
        modelId
        "--host"
        "127.0.0.1"
        "--port"
        (toString port)
        "--cors-origins"
        "localhost"
        "--n-gpu-layers"
        "0"
        "--ctx-size"
        (toString contextWindow)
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
}
