Banana Pepper desktop distribution

Start arcade-desktop[.exe] and select your own game folder or ZArchive.
Its ZAR compressor (or `arcade-desktop --pack FOLDER OUTPUT.zar`) converts
folders to archives. Keep the complete package together.

Package layout:
  arcade-desktop[.exe]   Desktop frontend
  helpers/              Generic compiled execution workers and setup helpers
  games/<id>/<abi>/     Declared title adapter DLL/SO files
  docs/                 Architecture, setup and compatibility notes
  settings.cfg          Fresh default settings (from each game's declarations)
  controls.cfg          Fresh default bindings (from each game's declarations)
  artifacts.json        Artifact name to packaged path
  manifest.json         Package artifact inventory
  THIRD-PARTY-NOTICES.txt

Windows needs only suitable graphics drivers: game content is served to the
game process directly, without a mount. Linux needs /dev/fuse,
unprivileged user namespaces and desktop graphics (helpers/banana-sandbox
mounts the game view inside each session); PE games use Wine. On Ubuntu
23.10+, allow user namespaces for helpers/banana-sandbox in AppArmor.
Use Tools > Linux downloads for legacy 32-bit libraries and, on Arch-based
hosts with multilib enabled, compatible 32-bit graphics and audio libraries.
Downloads go to per-user dependency storage. Native 32-bit games still need
the host's 32-bit glibc loader and graphics driver.
Missing mounting components produce an error. Archives are never extracted as
a fallback. Generic Water workers support only their declared capabilities.

Original game content remains read-only. Patched executables are virtual files
backed by memory. All writes to the game view persist in a per-user dirty-block
overlay. No game trees, executables or untouched assets are copied for launch.

Configuration uses Windows APPDATA or Linux XDG_CONFIG_HOME. Durable data,
logs/captured records and caches use separate LOCALAPPDATA or XDG directories.
The installation can be read-only. --runtime-info prints the exact locations.
Legacy state imports preserve old files and report conflicts.

Generic CLI:
  arcade-desktop --scan SOURCE
  arcade-desktop --action GAME ACTION SOURCE [JSON]
  arcade-desktop --entries
  arcade-desktop --session-action ENTRY ACTION JSON

This package contains compiled Rust components and no runtime scripts, games,
cabinet records, saved preferences, captured seeds or cached game libraries.
No compiler or source checkout is required on the recipient's machine.

just build regenerates target/dist. Persistent user data is stored elsewhere.

Use `arcade-desktop --reset-overlay ENTRY [PATH]` to explicitly reset a file/subtree or, when PATH is omitted, all writes for that entry. Active sessions must close first. Original content and captured records remain intact.
