# Entropy Turbine

A forward-scrolling 3D shooter prototype built with Rust and Bevy 0.19. The player uses an included animated glTF character; the rocky terrain and steampunk enemy gunners are assembled from simple 3D meshes.

Design notes are in [docs/game_design.md](docs/game_design.md).

## Run

Install a current stable Rust toolchain, then run:

```sh
cargo run
```

The first build may take several minutes while Bevy compiles. On Linux, Bevy also needs the usual windowing, graphics, and audio development libraries installed.

## Controls

- **WASD:** move in world space
- **Mouse:** aim on the ground plane. Play captures the pointer and shows a brass aim mark; Escape releases the pointer with the pause menu
- **Left mouse button:** fire continuously (movement and run animation slow to two thirds speed while held)
- **Escape:** pause or continue; the pause menu also offers Exit Game
- **R:** restart after death

Move along a 26 meter wide dirt route bounded by boulders. The camera scrolls forward only, slides sideways as the road bends, and yaws to look along the bend. The pointer slides with that move. Play captures the pointer for that slide. Pause, the checkpoint shop, and the death screen release it. You can retreat within the current view, but cannot leave through its rear edge. Each phase has ten barricade waves, followed by a brass checkpoint line. Cross it to spend collected points on maximum health, chamber capacity, or fire rate, then continue to a harder phase with full health and charge. Each upgrade type has its own price ladder of 10, 12, 14, 18, 24, 32, 42, then 50 points. The Gunslinger fires alternating paired plasma rounds from two continuously charging revolvers. Blue, gold, red, and black chambers hold three, two, one, or zero charge; a projectile deals 100 damage per charge level and its glowing trail carries the same color. Firing consumes one level. The drums turn clockwise only when shooting. Charging moves counterclockwise through the chambers without turning the display, and a cyan glow marks the chamber receiving the next charge. An empty current chamber must gain its first charge before that revolver can fire and advance. Charging is always 50% slower than firing, and fire-rate upgrades accelerate both while preserving that ratio. Slow tracked zap-bots cross from the front of the view and leave off the bottom. The charge whine starts when you step into the jolt's reach, then it fires a short jolt toward you. Groups enter in rows or single file, duck behind cover, then flank and attack with guns. They fire three-shot bursts and move evasively while reloading. Some engagements draw a second squad that enters in a row and attacks without cover. Small solid rubble pieces provide extra cover between barricades. Scouts fall to one high-charge paired round when both projectiles hit; troopers and heavies take more. Their shots deal 150, 200, or 300 damage against the player's 1000 starting health. Enemies that reach the rear of the view stop firing and retreat toward the side rocks before disappearing. Defeated enemies leave point orbs worth 1, 2, or 4 points by type, plus one if they damaged you. The HUD shows phase, wave, weapon charge, five green health blocks, kills, points, and survival time. Each health block covers 20% of maximum health and turns black after that range is spent.

Short synthetic effects mark shots, impacts, damage, death, and menu actions. Gunshots randomly choose among three lower-pitched WAV variants per side. A low machinery drone and wind loop sit underneath combat. Gameplay audio pauses with the Escape menu.

## Share a Windows build

The current game loads its models, fonts, and sounds from `assets/` beside the executable. Send a ZIP containing both; your son can extract the folder and double-click `entropy-turbine.exe` without installing Rust.

On a Windows build machine with Rust and the Visual Studio C++ build tools installed:

```sh
cargo build --profile share
cargo run --bin package_windows --features package -- target/share/entropy-turbine.exe
```

On Linux, install the `x86_64-pc-windows-gnu` Rust target and the MinGW-w64 cross compiler first, then build and package:

```sh
rustup target add x86_64-pc-windows-gnu
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc cargo build --profile share --target x86_64-pc-windows-gnu
cargo run --bin package_windows --features package -- target/x86_64-pc-windows-gnu/share/entropy-turbine.exe
```

The resulting `dist/entropy-turbine-windows.zip` is the file to send. The `share` profile removes symbols and optimizes for size; on this Pop!_OS machine it reduced the ZIP from about 47 MB to about 13 MB. Extract it on Windows before launching the game.

## Code

`src/main.rs` is the frame schedule. The rest of `src/` is grouped by what it owns:

- `src/session.rs` stores the phase and the shared counters.
- Character blueprints live in `src/character.rs`. Health, damage, and counts stay integers. Distances and speeds are metres and metres per second. Waits are `Duration`s. Factors stay plain decimals. Spawn copies a blueprint onto the entity, and runtime state stays there.
- `src/startup.rs` builds the world and restarts after death.
- `src/world/` draws the dirt route, follows the player with a forward-only camera, and keeps the shared meshes.
- `src/player/` holds intent, movement, and firing. `input` writes `PlayerIntent` for the keyboard-controlled player; gameplay reads intent without reading devices. `animation` loads the model and turns the torso toward the mouse while firing. `ammo_hud` draws the two chamber rings.
- `src/enemy/` places cover and spawns waves from `encounter`, then moves, spaces, and shoots from `behavior`.
- `src/combat.rs` handles projectiles, health, cover hits, friendly shot interception, and point pickups.
- `src/ui/` draws the HUD and health blocks, the pause menu, and the checkpoint shop.
- `src/audio.rs` loads and plays the bundled effects and pauses gameplay audio with the menu.

The player model is at `assets/models/toon_soldier.gltf`. It comes from the [Quaternius Toon Shooter Game Kit](https://quaternius.com/packs/toonshootergamekit.html), released under [CC0](https://creativecommons.org/publicdomain/zero/1.0/). Its palette was changed to charcoal, leather, and brass, and only the revolver mesh is shown. The glTF keeps its original animations. Future custom characters can replace this visual scene without changing player movement or collision. Input is already represented separately from movement, which leaves room for network supplied player intent later.

Menu headings use [Cinzel](https://github.com/google/fonts/tree/main/ofl/cinzel), and controls use [Oxanium](https://github.com/google/fonts/tree/main/ofl/oxanium). Both are bundled under the SIL Open Font License; their license texts are in `assets/fonts/`.

The sounds in `assets/audio/` are original synthesized WAV files, authored in the `entropy-synth` crate in this repo. `cargo run -p entropy-synth -- play player_shot` hears a sound without exporting, and `cargo run -p entropy-synth -- export` writes any WAV whose definition changed.
