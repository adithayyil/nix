{ pkgs, ... }:

let
  inherit (pkgs) lib;

  version = "2.1.1";

  src = pkgs.requireFile {
    name = "st-stm32cubeide_2.1.1_28236_20260312_0043_amd64.sh.zip";
    sha256 = "sha256-Pqns+1IJ/aZI4EW+oTIMhzZY8qTnlZk4GnG85ddnNfs=";
    message = ''
      Download the generic Linux installer (.sh.zip) from
        https://www.st.com/en/development-tools/stm32cubeide.html
      then run:
        nix-store --add-fixed sha256 <path-to-zip>
    '';
  };

  unwrapped = pkgs.stdenv.mkDerivation {
    pname = "stm32cubeide-unwrapped";
    inherit version src;

    nativeBuildInputs = [ pkgs.unzip ];
    dontUnpack = true;
    dontFixup = true;
    dontStrip = true;
    dontPatchELF = true;

    installPhase = ''
      runHook preInstall
      mkdir -p $out $out/bin unzipped payload stlink
      unzip -q $src -d unzipped
      sh unzipped/*.sh --noexec --target payload --nox11 --noprogress >/dev/null
      tar -xzf payload/st-stm32cubeide_*.tar.gz -C $out

      chmod +x payload/st-stlink-server.*.install.sh
      payload/st-stlink-server.*.install.sh --noexec --target stlink --nox11 --noprogress >/dev/null
      install -Dm755 stlink/stlink-server $out/bin/stlink-server
      runHook postInstall
    '';
  };

  fhs = pkgs.buildFHSEnv {
    pname = "stm32cubeide";
    inherit version;

    targetPkgs =
      p: with p; [
        unwrapped
        glibc
        zlib
        gtk3
        glib
        gsettings-desktop-schemas
        libsecret
        webkitgtk_4_1
        libusb1
        libxcrypt-legacy
        ncurses5
        freetype
        fontconfig
        dbus
        libGL
        libxkbcommon
        nspr
        nss
        at-spi2-atk
        at-spi2-core
        cairo
        pango
        gdk-pixbuf
        xorg.libX11
        xorg.libXrender
        xorg.libXtst
        xorg.libXi
        xorg.libXext
        xorg.libXrandr
        xorg.libXcursor
        xorg.libXfixes
        xorg.libXcomposite
        xorg.libXdamage
        xorg.libXxf86vm
        xorg.libxcb
        stdenv.cc.cc.lib
      ];

    runScript = "${unwrapped}/stm32cubeide";

    extraInstallCommands = ''
      mkdir -p $out/share/applications $out/share/icons/hicolor/256x256/apps
      if [ -f ${unwrapped}/icon.xpm ]; then
        cp ${unwrapped}/icon.xpm $out/share/icons/hicolor/256x256/apps/stm32cubeide.xpm
      fi
      cat > $out/share/applications/stm32cubeide.desktop <<EOF
      [Desktop Entry]
      Type=Application
      Name=STM32CubeIDE
      Comment=STM32 development IDE (Eclipse-based)
      Exec=$out/bin/stm32cubeide %F
      Icon=stm32cubeide
      Categories=Development;IDE;
      Terminal=false
      EOF
    '';

    meta = {
      description = "STM32CubeIDE — Eclipse-based IDE for STM32 development";
      homepage = "https://www.st.com/en/development-tools/stm32cubeide.html";
      license = lib.licenses.unfree;
      platforms = [ "x86_64-linux" ];
    };
  };
in
fhs
