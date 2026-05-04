{ ... }:

{
  programs.zed-editor = {
    enable = true;

    extensions = [
      "nix"
      "rose-pine"
    ];

    userSettings = {
      theme = {
        mode = "light";
        light = "Rosé Pine Dawn";
        dark = "Rosé Pine";
      };

      buffer_font_family = "CommitMono";
      buffer_font_size = 16;
      buffer_font_features.calt = true;

      vim_mode = true;
      format_on_save = "on";
      show_whitespaces = "selection";
      ensure_final_newline_on_save = true;
      remove_trailing_whitespace_on_save = true;
    };
  };
}
