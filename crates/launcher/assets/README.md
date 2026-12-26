# Application icons

`codexhost.png` is the 1024px application icon used by macOS packaging to
create the ICNS sizes. Windows launchers, the desktop shell, and the Inno Setup
installers use `codexhost.ico`, which carries 16, 24, 32, 48, 64, 128, and 256
pixel PNG frames.

Both files are inherited from the upstream BytePioneer-AI/codex-host project
and are used unchanged (see NOTICE). The upstream icon generator scripts are
not part of this repository, so replace these assets directly if the artwork
changes.
