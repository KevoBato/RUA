RUA - RetroBat Unofficial Add-ons (portable)

Install
  Unzip RUA-portable into your RetroBat folder, the one with RetroBat.exe.
  RUA.exe ends up in RetroBat\emulators\rua\. Nothing else to install.

Start
  Run RetroBat\emulators\rua\RUA.exe once. RUA finds your RetroBat by itself
  and adds "RUA" to RetroBat's own RetroBat system, so after that you can
  start it from EmulationStation too.

What RUA writes
  RUA keeps its own data in emulators\rua\data. Its one file inside RetroBat's
  system folder is system\es_menu\RUA.menu (the menu entry), which it puts back
  whenever it starts, since RetroBat updates can remove it.

  The Control Center (off unless you turn it on, under Utilities) adds
  emulationstation\.emulationstation\scripts\start\rua-control-center.bat
  and turns RetroBat's own in-game panel off.

  While Stremio or Nuvio is installed, RUA keeps a Media logo in RetroBat's
  Carbon theme: medias.svg and medias-w.svg in
  emulationstation\.emulationstation\themes\es-theme-carbon\art\logos.

Remove
  If the Control Center is on, turn it off in RUA first. Then
  delete RetroBat\emulators\rua and RetroBat\system\es_menu\RUA.menu.

Needs Windows 10 or 11 (64-bit) with the Microsoft Edge WebView2 Runtime,
which Windows 10 and 11 normally already have.

License
  RUA is free software under the GNU General Public License v3.0 (see
  LICENSE.txt). Source code: https://github.com/KevoBato/RUA
