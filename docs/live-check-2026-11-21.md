# Phase 1 live check, 2026-11-21 (00:02 to 00:14)

The installed `lutris-console` (release, branch `phase1` at be28d31) ran on the real desktop.
- **Setup:** it was started with plasmashell's environment, as a menu launch would be. The temporary KWin rule moved it from DP-1 (below) to DP-2 (normal) and was removed at the end.
- **Logging:** `RUST_LOG=…debug`, plus `SLINT_DEBUG_PERFORMANCE=refresh_lazy,console`.
- **CPU and memory:** sampled from `/proc` every second.
- **Raw files:** `~/Dev/sandbox/lco-livecheck/`.

## Results

| Check | Result |
|---|---|
| Look on DP-2 (2560x1440@240, HDR on, VRR Automatic) | **OK** (user: colours right, not washed out) |
| Smoothness | **OK** (user: smooth). Up to 240 frames per second measured while animating. |
| CPU | Navigating 6.7 % of one core; idle on screen 0.8 %; in the background while Tekken 7 ran 0.7 % |
| Memory | 224 MB at start, 284 MB after 12 minutes (image cache filling) |
| Renderer | Skia through wgpu/Vulkan. wgpu warns "MAPPABLE_PRIMARY_BUFFERS enabled on a discrete gpu … performance footgun" |
| Pad, HID mode (3537:1022) | **OK**: every press responded (D-pad, stick, A, B, LB/RB); Guide logged |
| Pad, Xbox/GIP mode (3537:1004) | **OK** once the console was the active window again |
| Launch with the Lutris window open (hand-off) | **OK**: PES 2021 started, our child process exited after 1 s, RUNNING showed |
| Steam game (Tekken 7) | **OK**: "Starting Tekken 7 in Steam", no false failure (fixed in be28d31 just before) |
| Launch with Lutris closed (cold) | Not tested live (user skipped); covered by the hidden tests with a fixture game |
| VRR active state | Not observable without root; policy Automatic and the window was fullscreen |

## Problems found

1. **PES 2021 doesn't exit.** After "quit" from the game menu, PES2021.exe stays alive with no window (1.5 GB, idle). The Lutris wrapper and the console kept showing it as running, which was correct, and the user killed it by hand. The console needs a **Stop** for such games (phase 2). Possibly also a hint when a running game has had no window for a while.
2. **The pad seems dead after a game closes.** Focus goes to the desktop and the console ignores the pad while it isn't the active window. That gate is on purpose, so in-game presses can't drive it. Needed (phase 2):
   - take focus back when the running game ends (KDE: xdg-activation token or a KWin script);
   - Guide brings the console to the front.
3. **The pad switched modes by itself.** It went from Xbox/GIP to HID mode 15 s after the console started (USB disconnect and re-enumeration at 00:02:52). It didn't happen again while the console held the pad in GIP mode for another 4.8 minutes, so the cause is unknown. xpad logs "unable to receive magic message: -32" on every GIP connect. The user is fine with HID mode, so this is parked.
4. **Idle CPU is about 0.8 %, not 0.** The likely causes are the SDL wait loop, the tracker poll and the clock tick. Minor; check later.
5. **wgpu warning.** Compare skia-vulkan or skia-GL against skia-wgpu on DP-2 later.
