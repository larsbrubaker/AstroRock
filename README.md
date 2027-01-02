# AstroRock

A Rust port of **AstroRock**, the 1995–97 Windows 95 DirectDraw
asteroids game by Lars Brubaker — rebuilt on
[agg-gui](https://github.com/larsbrubaker/agg-gui), running native
(Windows/macOS/Linux) and in the browser via WebAssembly.

[![Play AstroRock in the browser](hero_readme.jpg)](https://larsbrubaker.github.io/AstroRock/)

**▶ Play it:** https://larsbrubaker.github.io/AstroRock/

## Status

Playable port in progress. The single-player loop is live — ship,
weapons, rocks, all five enemy types, goodies, the stat bar HUD,
intermission bonuses, sound and music — with the remaining systems
ported phase by phase from the original C++ (see `todo.md`). The port
is deterministic-faithful: the original's f32 expression shapes, RNG,
and 30 Hz lockstep are reproduced exactly so recorded demos can replay
as the regression suite.

## Building

Requires the [agg-gui](https://github.com/larsbrubaker/agg-gui) repo
checked out as a sibling directory (`../agg-gui`), alongside
`../agg-rust`, `../tess2-rust` and
[GFG-Engine](https://github.com/larsbrubaker/GFG-Engine) as another (`../GFG-Engine`).

Test against the current default branches of those four repositories.
CI checks out their latest commits and refreshes the two Git dependencies.
Before tagging, refresh those dependencies too and commit the resulting
Cargo.lock so the installer and gf.games can reproduce the tested build.
Use the same sibling revisions for the AstroRock entry in site/games.toml.

```powershell
cargo update -p tinybvh-rust -p crash-report
cargo run -p astrorock-native      # desktop
cargo test --workspace             # tests
```

Web build:

```powershell
wasm-pack build astrorock-wasm --target web --out-dir ../demo/public/pkg --no-typescript
cd demo; bun install; bun run dev
```

## Hosting the web build

The web build is a folder of static files with relative URLs, so it
runs from any path. When a run ends (GAME OVER appears) it tells the
page the score:

```js
window.addEventListener('gfg:score', (e) => {
  // e.detail = { board: 'score', score: 12345 }
});
```

Shots still in flight can score under GAME OVER. If the score rose by
the time the game leaves that screen, a second event carries the
higher, final score; otherwise there is just the one. A page that
keeps the highest score it hears per run has the final one. Where
nothing listens the events go nowhere. The game makes no network call
of its own.

## License

Code is MIT licensed. Game art, sounds, and music are
© 1995–2026 Lars Brubaker; included for use with this game.
