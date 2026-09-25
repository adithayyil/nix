{
  hostname,
  ...
}:

{
  networking.hostName = hostname;
  networking.networkmanager.enable = true;

  time.timeZone = "America/Toronto";

  networking.networkmanager.insertNameservers = [
    "1.1.1.1"
    "1.0.0.1"
  ];
}
