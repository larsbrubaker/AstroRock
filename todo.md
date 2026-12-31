# AstroRock port — remaining work

This document tracks ONLY work that remains. Nothing listed here is done.
As items complete, delete them — in the same commit that finishes the
work. If this file ever describes finished work, that's a bug. Use
`git log` for history.

## Phase 3 — Indexed compositor (remaining)

- Screen fades between states (gamma ramp / `ScreenFadePalette`) and
  the runtime translucency LUT build (`MakeTranslucentLookup`) —
  land with the first consumers (state transitions; COMBINE_64K users
  like shields/explosions).

## Phase 5 — Playable core (remaining)

- `players.cpp` remainder: `PlayersCollidePlayers` (deferred with
  net).
- Pause (`STATE_PAUSE`, Pause key + pause.png overlay, FastDeaths
  freeze while paused) — lands with the Phase 8 pause overlay.
  Ctrl+S/Ctrl+M mute keys covered by the chrome toggles until then.
- Known replay nuance: the original's level-end check
  reads `NumBadGuys` from the previous DRAW (render-paced); our
  live per-beat count is equivalent whenever rendering kept up with
  30 Hz (true on the dev machines that recorded the demos).

## Phase 7 — Audio (remaining)

- Mixer policy from `SoundWin95.cpp` where it's audible: pan by screen
  x (`GetPosRelCenter`) on one-shots.

## Phase 8 — Faithful bitmap UI (IN PROGRESS)

Landed (menu.rs): boot into the shipped start screen (start.png with
its own palette), 2-state bitmap buttons at the 1997 coordinates
firing on release with the click sound, Enter-starts, the config
page's start-level picker, credits, really-quit confirm, the Demo
button, the bad-guy showcase monitor
(subjects cycling behind TV static with the FadeBlit fade-in and
static sound), and (modern, by request) Esc in-game pausing into the
config page — which grows a Quit button routing through the
`STATE_REALLYENDGAME` confirm to GAME OVER and back to the menu.

Also landed: Config Controls (`STATE_CONFIG_KEYS`/`STATE_GETAKEY`
with CheckAndSwap), Config Sound (DragButton volume sliders), the
JSON settings store (file native / localStorage wasm), and the
mobile virtual gamepad (touch holds + tilt steering, touch_input.rs,
backed by agg-gui touch/tilt plumbing).

- Help pages (`ppHelpText` from text.hpp) behind the Help button —
  including the showcase's manual subject picker (`SwitchBadGuy` gate
  during `STATE_HELP`, HelpLeft/HelpRight buttons).
- High scores: `HighScore.cpp` list + entry + View High button;
  HighestLevelReached gating the start-level picker (store fields
  exist).
- Gamepad button REMAPPING (the 1997 joy half of Config Controls) —
  fixed-mapping gamepad support itself landed (stick steers, South
  fires, East/shoulders shield, West bombs, Start/Select = Enter/
  Esc, native gilrs + Web Gamepad API).
- Pause overlay (`STATE_PAUSE`, pause.png, Pause key, FastDeaths
  freeze) — Esc-options covers most of the need already.
- Attract: auto-play a demo after idle time on the main screen
  (original `STATE_MAIN` timeout).
- Verify mobile touch/tilt on a real device: iOS sensor-permission
  prompt (first tap), landscape/portrait zone layout, tilt axis
  mapping (screen.orientation fold-in), orientation lock while
  fullscreen, joystick rest-plane recalibration on pad release,
  thumb-override steering, FA glyphs f132/f05b/f135/f0c9 present in
  the embedded fa.ttf.

## Simulation fidelity (optional)

- The C++/Rust sync drift against the headless reference (collision
  timing, first divergence demo00 beat 353).

## Phase 10 — Polish + ship

- Gamma/fade options, windowed/fullscreen toggle.
- Pages deploy verified on desktop + phone; README hero screenshot.

## Tuning

- Early-level rock speed: feels fast vs memory; velocity math is
  verified faithful, so any change is a modernization knob.

## Deferred (not scheduled)

- Multiplayer: DirectPlay replaced by a modern transport. The
  determinism substrate (checksums, state serializers ported as part of
  demo support) is the prerequisite and is kept healthy by
  `tests/demo_replay.rs`.
