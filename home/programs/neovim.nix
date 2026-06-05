{ pkgs, lib, ... }:

{
  programs.nvf = {
    enable = true;

    settings.vim = {
      viAlias = false;
      vimAlias = true;

      theme = {
        enable = true;
        name = "rose-pine";
        style = "dawn";
      };

      lsp = {
        enable = true;
        formatOnSave = true;
        lspSignature.enable = true;
        servers.clangd = {
          enable = true;
          cmd = lib.mkForce [
            "${pkgs.clang-tools}/bin/clangd"
            "--query-driver=**/arm-none-eabi-*"
            "--background-index"
            "--clang-tidy"
          ];
        };
      };

      languages = {
        nix.enable = true;
        rust = {
          enable = true;
          extensions.crates-nvim.enable = true;
        };
        clang.enable = true;
        python.enable = true;
        bash.enable = true;
        markdown.enable = true;
        typescript.enable = true;
        html.enable = true;
        css.enable = true;
        typst.enable = true;
      };

      treesitter.enable = true;

      telescope.enable = true;

      autocomplete.nvim-cmp.enable = true;

      filetree.neo-tree.enable = true;

      visuals = {
        nvim-web-devicons.enable = true;
        indent-blankline.enable = true;
        nvim-cursorline.enable = true;
      };

      terminal.toggleterm = {
        enable = true;
        lazygit.enable = true;
      };

      git = {
        enable = true;
        gitsigns.enable = true;
      };

      autopairs.nvim-autopairs.enable = true;

      comments.comment-nvim.enable = true;

      binds.whichKey.enable = true;

      options = {
        number = true;
        relativenumber = true;
        tabstop = 2;
        shiftwidth = 2;
        expandtab = true;
        clipboard = "unnamedplus";
        mouse = "a";
        ignorecase = true;
        smartcase = true;
        termguicolors = true;
        signcolumn = "yes";
        splitright = true;
        splitbelow = true;
      };

      autocmds = [
        {
          event = [ "BufWritePost" ];
          pattern = [ "*.typ" ];
          command = "silent !typst compile % %:r.pdf";
        }
      ];
    };
  };
}
