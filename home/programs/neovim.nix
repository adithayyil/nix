{ pkgs, lib, ... }:

let
  p = import ../palette.nix;
in
{
  programs.nvf = {
    enable = true;

    settings.vim = {
      viAlias = false;
      vimAlias = true;

      # ─── Theme ──────────────────────────────────────────────
      theme = {
        enable = true;
        name = "rose-pine";
        style = "dawn";
      };

      # ─── Editor options ─────────────────────────────────────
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
        conceallevel = 2;
        guicursor = "n-v-c-i-ci-ve:block,r-cr:hor20,o:hor50";
      };

      # ─── LSP & languages ────────────────────────────────────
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

      # ─── Completion & syntax ────────────────────────────────
      autocomplete.nvim-cmp.enable = true;
      autopairs.nvim-autopairs.enable = true;
      treesitter.enable = true;

      # ─── UI ─────────────────────────────────────────────────
      statusline.lualine = {
        enable = true;
        setupOpts = {
          options = {
            icons_enabled = false;
            section_separators = {
              left = "";
              right = "";
            };
            component_separators = {
              left = "";
              right = "";
            };
            theme = {
              normal = {
                a = {
                  fg = "#${p.base}";
                  bg = "#${p.iris}";
                  gui = "bold";
                };
                b = {
                  fg = "#${p.text}";
                  bg = "#${p.overlay}";
                };
                c = {
                  fg = "#${p.text}";
                  bg = "#${p.surface}";
                };
              };
              insert = {
                a = {
                  fg = "#${p.base}";
                  bg = "#${p.iris}";
                  gui = "bold";
                };
              };
              visual = {
                a = {
                  fg = "#${p.base}";
                  bg = "#${p.iris}";
                  gui = "bold";
                };
              };
              replace = {
                a = {
                  fg = "#${p.base}";
                  bg = "#${p.iris}";
                  gui = "bold";
                };
              };
              command = {
                a = {
                  fg = "#${p.base}";
                  bg = "#${p.iris}";
                  gui = "bold";
                };
              };
              inactive = {
                a = {
                  fg = "#${p.subtle}";
                  bg = "#${p.surface}";
                };
                b = {
                  fg = "#${p.subtle}";
                  bg = "#${p.surface}";
                };
                c = {
                  fg = "#${p.subtle}";
                  bg = "#${p.surface}";
                };
              };
            };
          };
          sections = {
            lualine_a = [ "mode" ];
            lualine_b = [ "filename" ];
            lualine_c = [ ];
            lualine_x = [ ];
            lualine_y = [ "branch" ];
            lualine_z = [ "location" ];
          };
        };
      };
      ui = {
        colorizer.enable = true;
        borders = {
          enable = true;
          globalStyle = "single";
        };
      };
      visuals = {
        nvim-web-devicons.enable = true;
        indent-blankline.enable = true;
        nvim-cursorline.enable = true;
      };

      # ─── Navigation & finders ───────────────────────────────
      telescope.enable = true;
      filetree.neo-tree = {
        enable = true;
        setupOpts.filesystem.filtered_items.hide_gitignored = false;
      };
      binds.whichKey.enable = true;

      # ─── Editing helpers ────────────────────────────────────
      comments.comment-nvim.enable = true;
      notes.todo-comments.enable = true;
      utility.motion.flash-nvim.enable = true;
      utility.surround.enable = true;
      utility.undotree.enable = true;

      # ─── Notes ──────────────────────────────────────────────
      notes.obsidian = {
        enable = true;
        setupOpts = {
          workspaces = [
            {
              name = "pen";
              path = "~/pen";
            }
          ];
          legacy_commands = false;
        };
      };

      # ─── Git ────────────────────────────────────────────────
      git = {
        enable = true;
        gitsigns.enable = true;
      };

      # ─── Terminal ───────────────────────────────────────────
      terminal.toggleterm = {
        enable = true;
        lazygit.enable = true;
      };

      # ─── Keymaps ────────────────────────────────────────────
      keymaps = [
        {
          key = "<leader>e";
          mode = "n";
          action = ":Neotree toggle<CR>";
          silent = true;
          desc = "Toggle file explorer";
        }
        {
          key = "<leader>u";
          mode = "n";
          action = ":UndotreeToggle<CR>";
          silent = true;
          desc = "Toggle undotree";
        }
        {
          key = "<leader>ff";
          mode = "n";
          action = "<cmd>Telescope find_files<CR>";
          silent = true;
          desc = "Find files";
        }
        {
          key = "<leader>fg";
          mode = "n";
          action = "<cmd>Telescope live_grep<CR>";
          silent = true;
          desc = "Live grep";
        }
        {
          key = "<leader>fb";
          mode = "n";
          action = "<cmd>Telescope buffers<CR>";
          silent = true;
          desc = "Find buffers";
        }
        {
          key = "<leader>fh";
          mode = "n";
          action = "<cmd>Telescope help_tags<CR>";
          silent = true;
          desc = "Help tags";
        }
        {
          key = "[d";
          mode = "n";
          action = "<cmd>lua vim.diagnostic.goto_prev()<CR>";
          silent = true;
          desc = "Previous diagnostic";
        }
        {
          key = "]d";
          mode = "n";
          action = "<cmd>lua vim.diagnostic.goto_next()<CR>";
          silent = true;
          desc = "Next diagnostic";
        }
        {
          key = "<leader>d";
          mode = "n";
          action = "<cmd>lua vim.diagnostic.open_float()<CR>";
          silent = true;
          desc = "Show diagnostic";
        }
      ];

      # ─── Autocmds ───────────────────────────────────────────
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
