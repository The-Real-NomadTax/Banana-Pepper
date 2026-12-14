# Big Buck on Windows

The Windows plan uses `helpers/bifrost-linux-x86.exe` with `games/big-buck/windows-x86/arcade_big_buck.dll`. The DLL builds the same game patch as the Linux preload against Bifröst's ELF32 preload ABI. Both versions share the virtual cabinet controls and aiming (`guest/src/jamma.rs`) and the GLUT window, callbacks, and crosshairs (`guest/src/glut.rs`). The Windows frontend reads XInput, DirectInput, and Raw Input in `guest/src/water.rs`. The session host serves the source, reconstructed executable, and writable overlay over private pipes.

Build with `just build`. Select the source in the desktop, or use:

```text
arcade-desktop --action big-buck launch SOURCE
arcade-desktop --action big-buck probe SOURCE
```

The recognized cabinet build is guarded by SHA-256 before reconstruction and patching. Cabinet addresses, switch/gun behavior and the measured diagnostic sequence belong to the compatibility adapter. Bifröst provides the loader and generic Win32 graphics and audio services.

Saves and every other game write remain in the entry's per-user overlay. Diagnostic captures/logs use its state directory. Use `--runtime-info` and `--entries` to locate them. Legacy Big Buck save directories are imported when available; their original files remain intact.

Physical cabinet serial protocols remain unimplemented. The new mounting path requires gameplay validation on Windows; historical desktop results do not establish this refactor's support level.
