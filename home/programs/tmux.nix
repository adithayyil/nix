{
  config,
  pkgs,
  lib,
  ...
}:

{
  programs.tmux = {
    enable = true;
    terminal = "tmux-256color";
    historyLimit = 10000;
    baseIndex = 1;
    keyMode = "vi";
    mouse = true;

    prefix = "C-a";

    plugins = with pkgs.tmuxPlugins; [
      {
        plugin = resurrect;
        extraConfig = ''
          set -g @resurrect-capture-pane-contents 'on'
          set -g @resurrect-strategy-nvim 'session'
        '';
      }
      {
        plugin = continuum;
        extraConfig = ''
          set -g @continuum-restore 'on'
          set -g @continuum-save-interval '15'
        '';
      }
    ];

    extraConfig = ''
      set-option -sa terminal-overrides ",xterm*:Tc"

      set-option -g focus-events on

      set-option -sg escape-time 10

      set-option -g renumber-windows on

      set-window-option -g pane-base-index 1

      bind h select-pane -L
      bind j select-pane -D
      bind k select-pane -U
      bind l select-pane -R

      bind -r H resize-pane -L 5
      bind -r J resize-pane -D 5
      bind -r K resize-pane -U 5
      bind -r L resize-pane -R 5

      bind | split-window -h -c "#{pane_current_path}"
      bind - split-window -v -c "#{pane_current_path}"
      unbind '"'
      unbind %

      bind r source-file ~/.config/tmux/tmux.conf \; display "Config reloaded!"

      set-option -g status-position top
      set-option -g status-justify centre

      set-option -g status-style "bg=#faf4ed,fg=#575279"

      set-window-option -g window-status-style "fg=#575279,bg=#faf4ed"
      set-window-option -g window-status-current-style "fg=#faf4ed,bg=#907aa9,bold"

      set-option -g pane-border-style "fg=#9893a5"
      set-option -g pane-active-border-style "fg=#9893a5"
      set-option -g pane-border-lines heavy

      set-option -g message-style "bg=#907aa9,fg=#faf4ed"
      set-option -g message-command-style "bg=#907aa9,fg=#faf4ed"

      set-option -g status-left "#[fg=#faf4ed,bg=#907aa9,bold] #S #[fg=#907aa9,bg=#faf4ed]"
      set-option -g status-right "#[fg=#907aa9,bg=#faf4ed]#[fg=#faf4ed,bg=#907aa9] #H "
      set-option -g status-left-length 20
      set-option -g status-right-length 50

      set-window-option -g window-status-format " #I:#W "
      set-window-option -g window-status-current-format " #I:#W "

      set-window-option -g mode-style "bg=#907aa9,fg=#faf4ed"
    '';
  };
}
