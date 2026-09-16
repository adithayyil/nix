{
  pkgs,
  ...
}:

# Two source patches, both needing a rebuild:
#
# 1. Recolour Handy to Rosé Pine Dawn (light) / Rosé Pine (dark) so the overlay
#    and settings window match the desktop. The palette is CSS compiled into the
#    binary, so it can't be themed from settings.
# 2. Map KEY_FN to the Fn modifier in the vendored handy-keys crate. Upstream
#    only ever produces Modifiers::FN on macOS, so the Fn key can't be bound on
#    Linux; the ThinkPad's "Extra Buttons" device does emit KEY_FN.
pkgs.handy.overrideAttrs (old: {
  postPatch = (old.postPatch or "") + ''
    substituteInPlace src/styles/theme.css \
      --replace-fail '--light-color-text: #0f0f0f;' '--light-color-text: #575279;' \
      --replace-fail '--light-color-background: #fbfbfb;' '--light-color-background: #faf4ed;' \
      --replace-fail '--light-color-logo-primary: #faa2ca;' '--light-color-logo-primary: #907aa9;' \
      --replace-fail '--light-color-logo-stroke: #382731;' '--light-color-logo-stroke: #575279;' \
      --replace-fail '--light-color-warning: #d97706;' '--light-color-warning: #ea9d34;' \
      --replace-fail '--light-color-error: #dc2626;' '--light-color-error: #b4637a;' \
      --replace-fail '--dark-color-text: #fbfbfb;' '--dark-color-text: #e0def4;' \
      --replace-fail '--dark-color-background: #2c2b29;' '--dark-color-background: #191724;' \
      --replace-fail '--dark-color-logo-primary: #f28cbb;' '--dark-color-logo-primary: #c4a7e7;' \
      --replace-fail '--dark-color-logo-stroke: #fad1ed;' '--dark-color-logo-stroke: #e0def4;' \
      --replace-fail '--dark-color-warning: #fbbf24;' '--dark-color-warning: #f6c177;' \
      --replace-fail '--dark-color-error: #f87171;' '--dark-color-error: #eb6f92;' \
      --replace-fail '--color-background-ui: #da5893;' '--color-background-ui: #907aa9;' \
      --replace-fail '--color-mid-gray: #808080;' '--color-mid-gray: #9893a5;'

    substituteInPlace src/overlay/RecordingOverlay.css \
      --replace-fail '--light-s-muted: #6e6e6e;' '--light-s-muted: #797593;' \
      --replace-fail '--light-s-faint: #9a9a9a;' '--light-s-faint: #9893a5;' \
      --replace-fail '--dark-s-muted: #a3a09a;' '--dark-s-muted: #908caa;' \
      --replace-fail '--dark-s-faint: #6f6c66;' '--dark-s-faint: #6e6a86;'

    find "$cargoDepsCopy" -path '*/handy-keys-*/src/platform/linux/keycode.rs' \
      -exec sed -i 's#KeyCode::KEY_LEFTMETA => Some(Modifiers::CMD_LEFT),#&\n        KeyCode::KEY_FN => Some(Modifiers::FN),#' {} +
  '';
})
