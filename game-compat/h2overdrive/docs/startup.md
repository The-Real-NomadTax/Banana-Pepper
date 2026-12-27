# H2Overdrive

The supplied Windows cabinet executable identifies as the Apr-20-2010_06:51pm
build (program 15AF-FEBC, data 01FC-766E). SHA-256:
`00c4c81455ff8c44ee50352a04565cfae125acff38911af1fdada4d3469257e3`.

Place the complete cabinet folder under `games/H2Overdrive`, or select that
folder/a ZAR in the library. Keep `triton.lux`, Movies and the supplied runtime
DLLs together. Do not install the bundled porttalk driver or run other loaders.
Only Linux/Wine is currently advertised; Windows and Android are unverified.

```text
arcade-desktop --action h2overdrive launch games/H2Overdrive
arcade-desktop --action h2overdrive probe games/H2Overdrive
```

Default resolution is 1360x768, windowed. Left/Right steer, Up applies forward
throttle, Down applies reverse, Enter/Space start and boost, V changes view,
and Escape exits. Controllers use the steering stick, right/left triggers,
Start/A for start/boost and Y for view. Number keys supply the cabinet keypad; Backspace is * (back up), E is # (done).
The supplied operator settings use free play. Networking, physical force
feedback and motion hardware are outside the desktop adapter's scope.

The prepared executable enables the cabinet's desktop policies, windowed D3D9
without multisampling, and the selected presentation size. Bink opens its own
DirectSound device: casting FMOD's desktop output handle to IDirectSound causes
stack/register corruption with the supplied libraries on current Wine. Every
executable transform verifies the complete SHA-256 and original instructions.

`arcade_h2overdrive.dll` replaces the imported `cbw32.dll`. It supplies the three
used board exports, virtualizes board initialization and returns a desktop
controller from the engine's device lookup (also used by inlined factories).
Its vtable retains engine defaults and overrides driving, boost, view and keypad
methods. The engine's keypad update consumes the virtual controller's keys.
All hook sites and vtable anchors are checked before installation.

The D: mapping and C:/H2Overdrive point at the served view. Original executables,
archives, settings and scores remain untouched; settings, audits, scores and
adapter logs written by the game belong in the per-entry overlay. No game files
are extracted, and no board driver is installed.

## Verification

Linux, Wine 11 WoW64, supplied folder, private Xvfb/llvmpipe: startup, attract
movies, track/boat selection, a Frozen Tundra race, acceleration, steering,
boost and camera changes were exercised. Native 1360x768 shows complete menus
and HUD. Repeated launches read persisted settings from the overlay. A one-second capture
from the game’s PipeWire stream contained nonzero stereo audio (peak 0.497,
RMS 0.155); listening and channel balance were not assessed.

Physical controllers, force feedback, linked cabinets, Windows and Android have
not been exercised. Completing every track and verifying long-term saved
progress remain separate checks.
