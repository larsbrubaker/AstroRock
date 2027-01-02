# HD art

Use Configure → Graphics → HD. Legacy keeps the original bitmaps. Models
are for display only. The 30 Hz simulation still uses the old sprite masks.

## Editing the models

The blends contain editable meshes. Animated parts carry a numeric
`motion` property, which the exporter stores in the first UV channel. X is right,
Y is forward, Z is up, and a unit is one original game pixel. To export
an edited model from the AstroRock root with Blender 5.3, run

```sh
blender -b art/fleet/hk.blend --python-exit-code 1 -P art/fleet/build.py -- --export
```

The exporter joins the meshes in memory and writes assets/models/hk.glb.
The filename comes from the blend. The source generators build.py, enemies.py,
objects.py and speaker.py reproduce the meshes from their fitted dimensions. Running
without --export regenerates and **overwrites** the blends and GLBs.
Use --only hk bomber after the -- to regenerate just those two.

| Asset | Model |
| --- | --- |
| hk, bomber, fastdeth | Hunter-killer, bomber and Fast Death |
| spkball, speak | Spikeball and speaker |
| rapid, spred, pows | Rapid, spread and shield pickups |
| gun01, gun02, health | Power, super and Flying V pickups |
| bombg | Razor bomb, also scaled down for fired bombs |
| 1up | The HD player model in a glass sphere |

## Geometry and animation

Enemies and pickups use editable 3D meshes, lighting and materials.
The HD fleet shader uses no projected sprite textures or silhouette masks.
The original frames guide dimensions, motion and camera fits. Hidden
surfaces and paths between poses are estimates. The razor has a single
rigid nine-tooth disc. The shield pickup runs at 22% of its old rate.

The Flying V rolls about the neck with a smaller varying pitch and yaw.
Its 30-frame comparison uses a padded 60 × 60 cell at native pixel scale.
Pass guitar after the output directory to the speaker_sheet example.
The menu and Help monitor share an independent presentation clock in
showcase.rs. Its banking, scale, direction and pace leave gameplay alone.

The speaker's four horns slide along their own axes while the entire
assembly rocks and the mirror ball spins. See speaker.py for the geometry
and speaker.wgsl for the perspective fit and materials. The speaker_sheet
example compares all 30 poses at 84 × 84, grouped in reading order.
Each group shows the original, full color HD, nearest game palette RGB
and absolute RGB difference. Only the comparison uses quantization.
Index zero is transparent. The CSV reports silhouette IoU, exact RGB
agreement and mean absolute channel error over the union of foreground
pixels, plus smoothed CIE76 over shared pixels.

The simulation chooses the spikeball axis and playback direction every
20 beats. Each hemisphere turns 90 degrees opposite its partner. The
eight plates regroup by the selected axis at each closed pose. Frames 60 through 69
open the plates around the core. Charging holds the last pose before the
same frames play backwards. The monitor skips the attack. The review
animation shows all three rolls, a reversal and one charge cycle.

Gloop has no GLB. The fragment shader solves a nine-source Gaussian
isosurface and lights the analytic normal. The 30 fitted poses form a
periodic spline. Per-instance rates and variable lobe motion break up
the cycle. See motion.png for real-time playback of gloop, the shield
and both razor sizes. The same field appears at smaller sizes for the two
Traditional saucers. The shield's silver hoop, red core, satellites and
wakes have their own materials. The cage balls follow separate orbits
from the fitted rotations of the frames.

To refit from the game art, install NumPy, SciPy, Pillow and scikit-image,
then run these commands from the AstroRock root. Both scripts generate WGSL animation data.

```sh
python3 art/fleet/fit_gloop.py
python3 art/fleet/fit_cages.py
```

See [the player](../ship/README.md) and [the asteroid generator](../rocks/build_rocks.py)
for their sources.

## Reviewing the game renders

Run these on a machine with a GPU. The first command updates the small
status icons after editing the ship, guns or razor. The rest write previews
under target/ship. The fleet sheet pairs original on the left with HD on
the right. The animated version slows down the rotation for inspection.
The --measure run compares every original frame at native resolution,
using the ship sheet's black and white backgrounds and 50% coverage
threshold. It reports mean and minimum intersection over union and the
mean smoothed CIE76 difference over shared pixels. Additive light can
affect estimated coverage on the glass and shield.

```sh
mkdir -p target/ship
cargo run -p astrorock-core --example hud_icons -- assets/models
cargo run -p astrorock-core --example speaker_sheet -- target/ship
cargo run -p astrorock-core --example speaker_sheet -- target/ship guitar
cargo run -p astrorock-core --example fleet_sheet -- target/ship
cargo run -p astrorock-core --example fleet_sheet -- --measure
cargo run -p astrorock-core --example rock_sheet -- target/ship
cargo run -p astrorock-core --example shot_sheet -- target/ship
ASTROROCK_HD_REVIEW="$PWD/target/ship" cargo test -p astrorock-core --lib hd_ -- --ignored
```

The metallic surrounds, radar, counters and text are reconstructed from the
live indexed panels at 3×. This retains the original font shapes, coordinates
and remapped keys. Stars, blips, projectiles, glass, warp sparks and the
shield use procedural drawing or shaders. The original textures and sounds
remain available unchanged.

## Explosion contacts

The 15- and 25-beat lifetimes come from the original sprite pool. The GPU
draws a brief ignition pulse and one of three simulated fire plumes
behind the solid models. To rebuild the atlas, run
`python3 art/explosions/pack.py` with clang++, NumPy and Pillow available.
Each simulation covers four rows of 12 frames. A seed varies the angle,
spread and timing independently of the simulation. The visual simulation in
hd_contacts.rs advances 108 particles per destruction or 42 per impact.
One in four particles on asteroid destruction is a tumbling fragment.
The renderer checks visibility for each particle. It keeps their offsets relative to
the blast center so scrolling the playfield moves the whole effect together.
The simulation consumes no gameplay random numbers.

TinyBVH caches triangle trees in model space for all three rock sizes, the
ship, the shield skin and the three rigid enemy ships. Rays use the current
pose in a common play plane and approximate the perspective views with
orthographic projections. Gloop, the spike ball and the speaker use sphere
proxies because their shapes change in shaders. Visibility is tested at each
spark center. The software fallback
keeps the original compositing order.

GFG scene's model_effects vectors carry the four strongest blast lights
and the four newest shield contacts. Contacts are stored in ship space so
ripples follow the shield as it turns. The GPU tests above write contacts.png
for the interaction preview, blasts.png for timing and monitor.png for the
menu and Help presentations. variations.png shows ships above rocks.
