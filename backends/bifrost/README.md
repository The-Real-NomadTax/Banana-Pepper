# Linux workers for Windows

`bifrost-linux-x64` runs the supported static x86-64 ELF profile using the Bifröst interpreter and Linux system-call provider. Its file adapter connects the runner to the session view and overlay. The worker builds for Windows x86-64 and ARM64.

`bifrost-linux-x86` uses Bifröst's native i386 adapter. It runs ELF32 guest code directly in a 32-bit Windows worker and provides the dynamic linker and builtin Linux libraries. Both workers use the Banana-Pepper session view.

## Structure

| Piece | Linux counterpart |
| --- | --- |
| Bifröst i386 linker | `ld.so`: maps the program and the ELF32 shared libraries the game ships, binds symbols (preload adapter, program, libraries in load order, then builtins), runs initializers, and provides `dlopen`/`dlsym`/`dlerror` |
| Bifröst i386 libc | libc, libpthread, librt: start-up, files (served from the session view), time, threads, `setjmp` |
| Bifröst Win32 display | GLUT and OpenGL on a Win32 window and WGL, with the program's own keyboard, mouse, timer, idle, reshape and display callbacks |
| Bifröst Win32 audio | OSS audio on Windows audio |
| `bifrost.rs` | Bifröst static ELF64 runner with the Banana-Pepper session view |
| Bifröst preload ABI | Optional ELF32 preload overrides through `AdapterV2` |

Libraries Bifröst's i386 adapter implements itself are its *builtins* (`libc.so.6`, `libm.so.6`, `libpthread.so.0`, `libdl.so.2`, `librt.so.1`, `libGL.so.1`, `libGLU.so.1`, `libglut.so.3`). Any other library a program needs is loaded from the game's own files if the game ships it. A function Bifröst's i386 adapter lacks is reported by name before the program runs, never skipped.

## Adapters are optional

A program can run by itself. A game patch can also build as a preload DLL and override imported functions, using `HostServicesV2::next` to reach Bifröst's builtin implementation. Adapters can prepare guest code after loading and observe window messages for Raw Input. Big Buck's patch (`game-compat/big-buck-hunter/guest`) overrides the same three GLUT functions on Linux and in Bifröst's i386 worker.

## Extending Linux compatibility

Bifröst's i386 adapter grows by adding guest libraries and checking each one against real programs. The next steps, roughly in the order games need them:

1. **Thread-local storage.** i386 code reads TLS through `%gs`, which 32-bit Windows cannot point anywhere useful, so `gs:`-prefixed accesses have to be rewritten at load time. Shipped libraries using TLS relocations are rejected with a clear error until then.
2. **SDL 1.2 as a builtin** (window, OpenGL context, events, joystick, audio) on the same Win32 layer as GLUT. Jurassic Park needs this.
3. **X11 and XCB subsets** for programs that talk to the display directly (Aliens Armageddon's statically linked SDL).
4. **ELF64 dynamic programs**: shared-library loading, x86-64 TLS, and glibc startup in Bifröst. Minecraft Dungeons needs these capabilities plus loading its shipped libstdc++ and FMOD libraries.

Build through `just build`. Cargo fetches Bifröst from GitHub at the revision pinned in the backend manifest. On Windows, `cargo test -p banana-bifrost --test elf64` runs static guest programs through Bifröst and the served view. `cargo test -p banana-bifrost --test elf32` runs a 32-bit Linux fixture with a library it ships and a plugin it loads through `dlopen`.

Big Buck World declares a separate `arcade_big_buck_world` adapter using Pro's JAMMA/GLUT implementation with World-specific addresses and response handling. Its Windows adapter is compile-checked; World gameplay under Bifröst's i386 adapter has not been verified. Missing generic ELF libraries/functions must still be implemented in Bifröst's i386 adapter.
