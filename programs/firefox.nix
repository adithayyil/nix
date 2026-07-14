{
  config,
  lib,
  pkgs,
  ...
}:

{
  programs.firefox = {
    enable = true;

    preferences = {
      "privacy.resistFingerprinting" = true;
      "privacy.fingerprintingProtection" = true;

      "privacy.trackingprotection.enabled" = true;
      "privacy.trackingprotection.fingerprinting.enabled" = true;
      "privacy.trackingprotection.cryptomining.enabled" = true;
      "privacy.trackingprotection.socialtracking.enabled" = true;
      "privacy.trackingprotection.emailtracking.enabled" = true;

      "privacy.donottrackheader.enabled" = true;

      "media.peerconnection.enabled" = true;

      "geo.enabled" = false;

      "media.navigator.enabled" = false;

      "toolkit.telemetry.enabled" = false;
      "toolkit.telemetry.unified" = false;
      "toolkit.telemetry.archive.enabled" = false;
      "datareporting.healthreport.uploadEnabled" = false;
      "datareporting.policy.dataSubmissionEnabled" = false;

      "network.dns.disablePrefetch" = true;
      "network.prefetch-next" = false;
      "network.http.speculative-parallel-limit" = 0;

      "extensions.formautofill.addresses.enabled" = false;
      "extensions.formautofill.creditCards.enabled" = false;

      "browser.newtabpage.activity-stream.showWeather" = false;
      "browser.newtabpage.activity-stream.feeds.topsites" = false;
      "browser.newtabpage.activity-stream.feeds.section.topstories" = false;
      "browser.newtabpage.activity-stream.section.highlights.includeVisited" = false;
      "browser.newtabpage.activity-stream.section.highlights.includeBookmarks" = false;
      "browser.newtabpage.activity-stream.section.highlights.includeDownloads" = false;
      "browser.newtabpage.activity-stream.section.highlights.includePocket" = false;

      "browser.ctrlTab.sortByRecentlyUsed" = true;

      "media.eme.enabled" = true;
    };

    policies = {
      DisableTelemetry = true;
      DisableFirefoxStudies = true;
      DisableFeedbackCommands = true;

      DisableFirefoxAccounts = true;
      DisablePocket = true;
      DisableFirefoxScreenshots = true;

      EnableTrackingProtection = {
        Value = true;
        Locked = true;
      };

      DisableFormHistory = true;
      DisablePasswordReveal = true;
      OfferToSaveLogins = false;
      PasswordManagerEnabled = false;

      DefaultDownloadDirectory = "\${home}/dls";
      PromptForDownloadLocation = true;

      ExtensionSettings = {
        "*".installation_mode = "blocked";

        # uBlock Origin
        "uBlock0@raymondhill.net" = {
          install_url = "https://addons.mozilla.org/firefox/downloads/latest/ublock-origin/latest.xpi";
          installation_mode = "force_installed";
          private_browsing = true;
        };

        # Bitwarden
        "{446900e4-71c2-419f-a6a7-df9c091e268b}" = {
          install_url = "https://addons.mozilla.org/firefox/downloads/file/4567044/bitwarden_password_manager-2025.8.2.xpi";
          installation_mode = "force_installed";
          private_browsing = true;
        };

        # SponsorBlock
        "sponsorBlocker@ajay.app" = {
          install_url = "https://addons.mozilla.org/firefox/downloads/file/4608179/sponsorblock-6.1.0.xpi";
          installation_mode = "force_installed";
          private_browsing = true;
        };

        # Watch2Gether
        "{6ea0a676-b3ef-48aa-b23d-24c8876945fb}" = {
          install_url = "https://addons.mozilla.org/firefox/downloads/file/4491885/w2g-10.8.xpi";
          installation_mode = "force_installed";
          private_browsing = true;
        };

        # Vimium
        "{d7742d87-e61d-4b78-b8a1-b469842139fa}" = {
          install_url = "https://addons.mozilla.org/firefox/downloads/file/4717567/vimium_ff-2.4.2.xpi";
          installation_mode = "force_installed";
          private_browsing = true;
        };

        # Are.na
        "{4245110a-2f3e-4f78-8303-10cae12384cc}" = {
          install_url = "https://addons.mozilla.org/firefox/downloads/file/4876135/are_na-2.13.4.xpi";
          installation_mode = "force_installed";
          private_browsing = true;
        };
      };
    };
  };
}
