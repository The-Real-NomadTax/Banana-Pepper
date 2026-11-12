# Verification

Run `cargo test --workspace --locked` on Windows and on 64-bit Linux; both build without warnings. Then build and test the 32-bit targets: `--target i686-pc-windows-msvc` for Water and the Windows hooks and adapters (64-bit hooks such as Maximum Tune 6R's use `x86_64-pc-windows-msvc`; `cargo xtask dist` builds MSVC guest DLLs off Windows with lld-link and `panic=abort`), and `--target i686-unknown-linux-gnu` for the Linux game guests, which are empty crates on other targets.

Coverage checks provider parity and fingerprints; path containment; archive corruption and conversion; dirty-block persistence; metadata and case rules; stable identity and single writers; controls, controller frames and gun aiming modes; worker timeouts; static ELF64 execution; portable CLI archive inspection; and artifact metadata validation.

`cargo test -p banana-water --test elf32` (Windows) builds `water-x86` and runs a real 32-bit Linux program (`backends/water/tests/elf32`, rebuilt with `cargo xtask water-fixtures` on Linux) through Water's dynamic linker: it loads a library the game ships through `RUNPATH`, runs its constructor, copies its data into the program, and dlopens a plugin that binds back into it.

`cargo test -p banana-native --test namespace` (Linux) serves a real view into `banana-sandbox` in both modes: an isolated guest reads the view and a read-only sub-bind, writes into the overlay, runs as PID 2 with its own `/proc` and cannot write `/usr`; a held namespace serves processes that enter it, nothing is visible outside it, and the connection ends with it. Windows has no mount: Big Buck Hunter Pro (Water, from a ZAR) and Ford Racing (native, from a folder and a ZAR) run through the served view with no extra software installed.

Synthetic fixtures verify mechanisms. Gameplay, graphics, audio, save behavior and cabinet protocols must be checked separately for each real title/build/backend combination. Current mounted compatibility profiles remain experimental until those checks are completed. Water reports every capability it lacks (TLS, ELF64 dynamic linking, missing library functions) by name; see `backends/water/README.md`.

`just build` must create a host-specific package containing only declared compiled components, defaults, documentation and dependency notices. Validate it from a relocated, read-only installation with per-user state directories. No game content, extracted caches, local preferences, captured records or development tools belong in that package.


Android validation:

```text
cargo check -p banana-android -p banana-runtime --target aarch64-linux-android --locked
cargo build -p banana-ffi --release --target aarch64-linux-android --locked
```

The C parts of these builds need the NDK's compilers (`CC_aarch64_linux_android`, `CXX_aarch64_linux_android`, `AR_aarch64_linux_android`); `cargo xtask android apk` sets them.
`cargo test -p banana-android --test bridge` (Linux with Xvfb) checks the display
and audio bridges against a real X server, and `cargo test -p xtask` checks package
resolution, merged-/usr layout, trimming and APK assembly. `cargo xtask android all`
builds the complete APK (the rootfs, Box64, banana-tracer and the optional Wine inputs
described in `android.md`). Successful host tests do not establish phone gameplay
support.

AYN Thor Android startup (2026-11-09): a game-free ELF32 allocator probe reproduced exit 139 with the original Box64 and passed with the aligned-allocation patch. `cargo test -p banana-tracer --locked` passes 12 tests, including fake-root Unix credentials with descriptor passing; `cargo test -p banana-android --locked` and the APK packaging/stamp tests pass with local socket access. On-device Big Buck Hunter Pro startup, calibration/tracking/attract rendering, touch cabinet switches, non-silent PCM submission and an active AudioTrack were checked. Full hunts, physical controls, saves and long sessions remain unverified. See `android.md` for the runtime fixes.

Android UI parity: `cargo test -p banana-ffi --locked --lib` covers catalog availability, settings persistence, invalid edits, binding validation and preserving other titles. `cargo xtask android apk` compiles the Kotlin UI and ARM64 JNI library and packages the signed APK. On the connected ARM64 phone, an APK update preserved app data; library/detail navigation, settings pages, import-to-collection migration, theme switching and theme/collection persistence across restart were exercised. Phone settings tabs wrap into two rows. Tablet layouts, document-picker writes, newly edited bindings during gameplay, graphics, audio and saves remain unverified.

Big Buck World 1.20: Linux mounted startup, resource verification, menus, Safari hunting scenes and overlay writes/restart were exercised with the user-supplied build and response corpus. See `game-compat/big-buck-world/docs/startup.md` for current gameplay/save evidence. Its guest tests run on `i686-unknown-linux-gnu`; OSS tests cover a muted device and cancellation of a playback thread.

Android input follow-up (2026-11-10): `cargo test -p banana-input -p banana-android --locked` passes (one live evdev test ignored), including real Xvfb/socket controller delivery and disconnect release, snapshot validation and stale input release. Linux guest libraries and Windows hooks build through `cargo xtask android resources`; the updated APK builds and installs on AYN Thor. On-device hidden side controls, Android Back menu access, persisted visibility on a new launch and an injected Android Select event reaching the Pad snapshot were checked. The user confirmed that Start, Select, both sticks and triggers respond correctly; live stick snapshots were also captured. The first interactive session stopped with exit 255 after a calibration shot; a second run and a repeat target shot stayed running. That intermittent exit remains unexplained. Full hunts, saves, long sessions and Windows games on Android remain unverified.

Android press-to-bind (2026-11-10): `cargo test -p banana-ffi --locked --lib` passes and `cargo xtask android apk` compiles/packages the capture dialog. The updated APK was installed on AYN Thor. The user selected Test, pressed D-pad Up and confirmed the remap worked; the saved binding retained keyboard T alongside PadUp. Controller-only Fire/Pump rows are exposed. Keyboard capture, trigger-only capture, timeout and cancellation paths compile but were not separately exercised on-device in this follow-up.

Thor crash investigation (2026-11-10): an instrumented run crashed before window creation without input. Its native stack enters libc realloc through Box64's allocator interposer during LLVM MCJIT/Mesa glFlush. The corrupt allocation source remains unknown; input is not necessary for this observed crash. Both Android renderer selections currently force llvmpipe. Temporary runtime logging was restored byte-for-byte before device disconnection. See Big Buck Hunter's startup notes for the diagnostic run and limits; no fix is claimed.

Thor allocator alignment follow-up (2026-11-12): the extended game-free probe returned an unaligned pointer at deterministic resize step 636 under the previously installed Box32. The corrected runtime and a native 32-bit Linux reference complete 30,000 resizes with preserved data and 16-byte alignment. `cargo xtask android box64`, `cargo xtask android allocator-probe`, `cargo xtask android apk` and the two `apk::tests` pass. The updated APK was installed and its Box64 SHA-256 checked against the build. Diagnostic session `678c926263e11e8f` reached rendered 3D attract screens and logged repeated physical-controller shots/switches without a new fault during observation. The user also confirmed repeated shoot, reload and aim input during freezes no longer stopped the game; it continued afterward. Temporary diagnostic binaries were removed and the runtime rc file restored byte-for-byte. Full scored hunts, saves and long sessions remain unverified; the allocator regression alone does not prove every prior crash is resolved.

Android stick aim selector (2026-11-12): the shared FFI settings test covers centered-mode persistence, guest environment propagation, invalid modes, unsupported games and reset to cursor without changing other titles. The APK builds and installs on AYN Thor. Controls → Stick aim displayed both desktop mode labels; selecting Return to center saved `big_buck.p1_aim = centered`. The selector and saved value were checked on-device; a new centered-mode gameplay session was not separately exercised in this UI follow-up.
