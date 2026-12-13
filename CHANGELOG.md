# Changelog

## Unreleased

- A page that hosts the web build can keep a scoreboard: when a run
  ends (the last ship lost, or the player quits) and GAME OVER
  appears, the page gets a DOM event with the run's score, `window`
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
- Builds on agg-gui 0.9.0, agg-gui-shell 0.11.0 and agg-gui-web-shell
  0.10.0 (were agg-gui 0.6.0 and agg-gui-shell 0.8.0, which the sibling
  checkout no longer matched, so its `[patch]` had stopped applying).
  The web shell is now `agg-gui-web-shell` itself rather than the
  deprecated `demo_wgpu::web_shell` wrapper: WebGL2 as before, painting
  every frame. What a player may notice from the library (agg-gui
  0.7.0): a touchscreen Windows, Linux or ChromeOS desktop now plays
  with the desktop controls instead of the touch plates. The
  workspace's minimum Rust is 1.88, as the libraries require.
- Phase 0 scaffold: three-crate workspace (core / native / wasm),
  agg-gui rendering shells, title-screen placeholder, CI (fmt, clippy,
  tests, wasm check), GitHub Pages deploy pipeline.
