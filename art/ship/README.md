# Editing the HD ship

Open **ship.blend** in Blender. This is the editable reconstruction generated
from the 32 headings and box art. It keeps the hull, canopy, eleven grille
ribs and other parts separate. The game's moving reflections come from
`astrorock-core/src/hd_ship.wgsl`. The flame paint is part of the hull
material. Thrust uses the separate additive shader entry `fs_thrust`.

The shield mesh is generated in `astrorock-core/src/hd_shield.rs`. Adjust
the cross sections there if edits change the silhouette. The shell and
its reflections share the same phase in `hd_ship.wgsl`.

Save the blend after editing, then run from the AstroRock root with Blender
5.3 on the path. Baking joins the meshes in memory and replaces the game
asset at `assets/models/ship.glb`, the four nozzle centers in
`assets/models/exhaust.json` and the two muzzle centers in
`assets/models/muzzles.json`. Keep the exhaust custom property on each of
the four engine meshes. Their aft rings locate the jets along local −Y.
Keep the guns named `gun` and `gun.001`. Their forward tips locate the
flashes along local +Y. All four shield layers meet at these six openings.
Keep the hull object named `hull` and the material connections to the Principled BSDF intact.

```sh
blender -b art/ship/ship.blend --python-exit-code 1 -P art/ship/build_ship.py -- --from-scene
mkdir -p target/ship
cargo run -p astrorock-core --example ship_sheet -- target/ship
cargo test -p astrorock-core --example ship_sheet -- --ignored --nocapture
cargo run -p astrorock-core --example thrust_sheet -- target/ship
cargo test -p astrorock-core --example thrust_sheet -- --ignored
cargo run -p astrorock-core --example shield_sheet -- target/ship
cargo run -p astrorock-core --example shot_sheet -- target/ship
cargo test -p astrorock-core --example shield_sheet -- --ignored
```

Inspect `target/ship/close.png` for the reflections and grille, and
`target/ship/sheet.png` for all 32 headings. The GPU check measures how
closely the amount of pink paint highlight tracks the original turn and
how much blue-white light survives at game resolution.

The thrust example renders a slow turn in `thrust.png` (animated PNG), all
32 headings in `turn.png` and six close-ups in `engines.png`.

The shield example renders `shield.png` (animated PNG) and
`shield-comparison.png`. From left to right, the comparison shows the
original, HD at the original resolution, and HD at four times that size.

To regenerate from the procedural model instead, run
`blender -b --factory-startup -P art/ship/build_ship.py`. Add
`-- --save-source` only when you want to **replace ship.blend**, including
any manual edits, with the generated parts.
