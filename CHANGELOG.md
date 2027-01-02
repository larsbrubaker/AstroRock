# Changelog

## 0.3.2

- Use the current TinyBVH 0.2 code for spark contacts and the current
  crash reporter for desktop builds. Require agg-gui 0.11.3 for input.

## 0.3.1

- The pause menu now offers Resume and End Game. End Game asks before
  returning to the main menu. Quit App on desktop closes AstroRock
  after confirmation.

## 0.3.0

- Configure → Graphics switches between the original Legacy pictures and
  HD. Both use the same simulation, collision masks and replay inputs.
  In HD the player, asteroids, enemies, speaker, bombs and pickups are
  3D models. The menu monitor and Traditional mode use the models too.
  The ship has flame paint, an oval grille, moving reflections, four
  blue jets and a four-layer shield. Paired bolts light the hull and
  shield in the weapon's color before converging on the original path.
  Ships explode in rolling fire. Rocks scatter tumbling fragments.
  Sparks bounce off nearby objects and ripple the shield. The instruments
  keep the old layout with higher resolution lettering and model icons.
- A fast shot hits what it crosses, in both games. It was only tried where
  it was at each beat, 14 or more pixels apart, and could jump right over
  Traditional's small saucer. What it meets first is what it hits.
- Traditional: a new game on the start screen that plays like the 1979
  arcade original. One fixed screen that wraps at the edges, one hit
  loses the ship, three ships and another every 10,000 points, four
  shots at a time, rocks worth 20, 50 and 100, and a big and a small
  saucer. The shield key is hyperspace. It keeps its own high scores,
  next to the others on the High Scores page, and does not report to a
  hosting page's scoreboard. AstroRock itself plays as before.
  Its saucers are gloops, the big one about as long as the ship and the
  small one half that, and everything that moves is drawn at its exact
  position on every frame of the display, not at whole pixels 30 times a
  second.
- The ship points anywhere, in both games, not only at the 32 angles its
  pictures were drawn at. The nearest picture is turned the rest of the
  way, with its flame and shield. A turn key turns the ship as fast as
  before, for just as long as it is down; the stick points it exactly.
  Shots and thrust go where it points. So does the pilot in the demos.
- Attract mode: left alone for a minute, the start screen plays a demo, and
  another every 30 seconds after that until someone touches it. The config
  page turns it off.
- The start screen's buttons sit lower and closer together, and the ship and
  the enemies that turn on its monitor turn smoothly.
- How to play: a button under PRESS ENTER that starts the game and gives
  hints while you play, one at a time, in the look of the game. Each shows
  the keys that do it, lit while they are down, and goes once you have done
  it. The shield and the blades are mentioned when you have one to use, and
  every hint can change its own key on the spot, with the game waiting.
- The quit question is dark red like the other plates, not bright green,
  it says REALLY, and Y and N answer it.
- The hunter-killers, bombers and kamikazes turn smoothly too. What they do
  and where they are hit is as before.
- Explosions are light, in both games. They add up where they meet, and
  they are behind the rocks, the enemies and the shots, so nothing you have
  to dodge is hidden by one.
- The ship's hull is around the picture: the start screen's riveted metal on
  both sides, with the picture in the middle, and round metal buttons that
  light up red when they are on or held. Narrow windows have it below.
- On a phone no button covers the picture any more. The thumb buttons are
  staggered on the metal beside it, and a press next to one still counts.
  Music, sound and full screen are behind the gear with the button sizes,
  and the game waits while that is open.
- Built on agg-gui 0.11.
- A key no longer stays down by itself, and turning no longer stops by
  itself while shooting. The game goes by the physical key and not by what
  it types, which Shift (it fires) and Option change while it is down. It
  lets go of every key when the window loses the keyboard, and when a demo
  gives way to a game. When both turn keys are down, the newer one turns
  the ship; they used to cancel out.
  Letting go of two Shift keys no longer leaves the gun jammed on a Mac, and
  a key whose release never arrives is let go when it stops repeating.
- Keys do the same with Shift down on every keyboard layout. The game used to
  fall back on what a US keyboard has on that key: on Dvorak, `;` pressed
  while Shift was firing counted as Z, so a turn could become a thrust.
- A quick press counts even between two beats of the game, and so does
  letting go of the trigger and pressing it again in that time. So does a tap
  on a phone's buttons, however short, with any finger.
- The game hears the keys as soon as the desktop build's crash prompt is
  answered, by key or by mouse. It took a click on the game first.
- Quitting a game goes straight to the start screen (or to the name page,
  for a high score) instead of showing GAME OVER for up to 20 seconds.
- When a rock splits, the pieces keep the velocity of the rock they came
  from and each adds a push of its own. They used to start over in a
  random direction, so a piece could fly straight back at the ship.
- Demos are played live by a computer pilot. Each of the 31 starts on
  the level its 1996 original did, in a new world, so no two are alike.
  The pilot plays like a person at the keys. It has something in mind and
  sees it through: finish off that enemy, break up a rock and fetch the
  power-up that falls out, get clear of a crowd and come back. It holds a
  turn until it is done and fires in bursts. A demo runs
  half a minute, then fades to black and back to the start screen.
  The old recordings were made before the game's physics were finished
  and lost the ship within seconds; they remain as test input.
- A page that hosts the web build can keep a scoreboard: when a run
  ends (the last ship lost and GAME OVER appears, or the player
  quits), the page gets a DOM event with the run's score, `window`
  `gfg:score` with `detail: { board: 'score', score }`. A score of 0
  is reported too, and closing the page on the GAME OVER screen loses
  nothing. Shots still in flight can score under GAME OVER: if the
  score rose by the time the game leaves that screen, the page gets a
  second event with the higher, final score. So one event per finished
  run, or two with the second one higher; a page that keeps the
  highest has the final score. A run in progress, a paused game and a
  demo send nothing. Nothing else changes: where no page listens
  (GitHub Pages) the event goes nowhere, the game makes no network
  call, and native reports nowhere. In the core this is the new
  `run_report::RunReporter` seam, handed over at startup like the
  audio sink and the settings store
  (`build_astrorock_app_with_run_reporter`).
- Builds on agg-gui 0.11.3, agg-gui-shell 0.13.0 and agg-gui-web-shell
  0.12.0 (were agg-gui 0.6.0 and agg-gui-shell 0.8.0, which the sibling
  checkout no longer matched, so its `[patch]` had stopped applying).
  The web shell is now `agg-gui-web-shell` itself rather than the
  deprecated `demo_wgpu::web_shell` wrapper: WebGL2 as before, painting
  every frame. What a player may notice from the library (agg-gui
  0.7.0): a touchscreen Windows, Linux or ChromeOS desktop now plays
  with the desktop controls instead of the touch plates. The
  workspace's minimum Rust is 1.88, as the libraries require.
  The desktop builds no longer need the old `rsa`, `crypto-bigint`,
  `curve25519-dalek`, `rustls-webpki`, `zbus` and `zvariant`, which have
  known holes.
- Phase 0 scaffold: three-crate workspace (core / native / wasm),
  agg-gui rendering shells, title-screen placeholder, CI (fmt, clippy,
  tests, wasm check), GitHub Pages deploy pipeline.
