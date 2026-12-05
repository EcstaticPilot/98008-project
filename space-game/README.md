# Space Game

A Rust and Bevy 2D space-combat game. Fly with thrust-based movement, aim the
ship's projectile turrets with the mouse, and fight enemy ships. Enemies spawn
in deterministic formations near crates, outside the minimap radius, and pursue
the player after detecting them. A bottom-right minimap marks nearby enemies and
supply crates, points toward the nearest crate, adjusts its range over time, and
removes enemies that travel beyond twice its current range. Hold position inside
a crate's green capture circle to open it; enemies arrive while it is being
captured, and progress slowly decays after leaving the circle. Upgrade rewards
are reserved for a future implementation.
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

- `Enter`: start a run; return to the title screen from game over
- `W` / `S`: forward / reverse thrust
- `A` / `D`: turn
- `Space`: reduce rotational velocity
- Mouse: aim the turrets
- Hold `F`: fire projectiles
- `R`: restart after game over
- Stay inside a green crate circle to build its capture percentage and open it

## Configuration

The JSON configuration controls the initial window dimensions, fullscreen
mode, crate spawn distances, projectile range and combat tuning, and enemy
difficulty stages. Projectile range is shared by both teams; projectile speed
and damage are configurable for each team, and the player's firing interval is
configurable. Crate spawn distances define the annulus around the player where
new crates can appear; crates are placed at least 3,000 world units apart. Each
enemy stage specifies the elapsed run time, enemy spawn interval, and maximum
active enemies. Stages must be ordered and the first stage must start at zero.
Invalid files are reported before the game window opens.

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
camera zoom limits, and turret aiming restrictions.

## Screenshot

Add a gameplay screenshot or short gameplay video here before the final
submission.

## AI disclosure

AI assistance was used heavily to write code, but all ideas for gameplay were human generated and all code was reviewed by me. I handled and learned most of the initial set-up, and used AI for the more advanced parts.
