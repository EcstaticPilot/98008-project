# Space Game

A Rust and Bevy 2D space-combat game. Fly with thrust-based movement, aim the
ship's projectile turrets with the mouse, and fight enemy ships. Enemies spawn
in deterministic formations near crates, outside the minimap radius, and pursue
the player after detecting them. A bottom-right minimap marks nearby enemies and
supply crates, points toward the nearest crate, adjusts its range over time, and
removes enemies that travel beyond twice its current range. Hold position inside
a crate's green capture circle to open it; enemies arrive while it is being
captured, and progress slowly decays after leaving the circle. Upgrade rewards
grant two stackable bonuses per crate: fire rate, projectile speed, health, or
acceleration. Rarity ranges from Common (60%) through Uncommon (25%), Epic
(12%), and Legendary (3%). Bonuses range from 5% to 35%, and collected stacks
are shown on the left side of the HUD.

Choose a laser or homing-missile loadout from the title screen before each run.
All three player turrets use the selected weapon. Missiles only lock onto an
enemy within the 3,000-unit default lock range when the cursor is aimed within
about 10 degrees of it (or within 100 world units). Missiles still launch in the
aimed direction without a lock, and track their specific target when locked.
## Run

Install a stable Rust toolchain and the graphics drivers required by Bevy, then
run from the repository root:

```sh
cargo run --manifest-path space-game/Cargo.toml
```

By default, the game loads `space-game/game.json`. To use another configuration:

```sh
cargo run --manifest-path space-game/Cargo.toml -- --config /path/to/game.json
```

Use `cargo run --manifest-path space-game/Cargo.toml -- --help` to see the
available command-line options.

## Controls

- Click `Laser` or `Missile` (or press `1` / `2`) on the title screen to choose
  the player weapon; press `Enter` to start
- `Enter`: return to the title screen from game over
- `W` / `S`: forward / reverse thrust
- `A` / `D`: turn
- `Space`: reduce rotational velocity
- Mouse: aim the turrets
- Hold `F`: fire the selected weapon
- `R`: restart after game over
- Stay inside a green crate circle to build its capture percentage and open it

## Configuration

The JSON configuration controls the initial window dimensions, fullscreen
mode, crate spawn distances, projectile range and combat tuning, and enemy
difficulty stages. Projectile range is shared by both teams; projectile speed
and damage are configurable for each team, and the player's firing interval is
configurable. Laser cadence and damage/speed, along with missile cadence,
damage, speed, and turning rate, can also be tuned. Crate spawn distances
define the annulus around the player where new crates can appear; crates are
placed at least 3,000 world units apart. Each enemy stage specifies the elapsed
run time, enemy spawn interval, and maximum active enemies. Stages must be
ordered and the first stage must start at zero. Invalid files are reported
before the game window opens. Homing missile lock range is separately
configurable through `homing_missile_lock_range`.

## Development

```sh
cargo fmt --manifest-path space-game/Cargo.toml --check
cargo test --manifest-path space-game/Cargo.toml
cargo clippy --manifest-path space-game/Cargo.toml --all-targets -- -D warnings
cargo doc --manifest-path space-game/Cargo.toml --document-private-items --no-deps
```

The source is organized by game systems: shared components, configuration,
enemy AI and combat, setup, player movement, visuals, weapons, and screens.
The tests cover configuration loading and validation, damage and collision
handling, health-bar behavior, enemy tactics, crate capture and progress decay,
camera zoom limits, turret aiming restrictions, and crate upgrade rewards.

## Screenshot
<img width="2830" height="1806" alt="image" src="https://github.com/user-attachments/assets/f8b9a949-75d5-4b92-890a-83009d7ac319" />
<img width="2848" height="1828" alt="image" src="https://github.com/user-attachments/assets/fc63116c-de3d-4317-82c6-97af695c1787" />


## AI disclosure

AI assistance was used heavily to write code, but all ideas for gameplay were human generated and all code was reviewed by me. I handled and learned most of the initial set-up, and used AI for the more advanced parts.
