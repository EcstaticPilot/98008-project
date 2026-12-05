use bevy::{asset::AssetPlugin, prelude::*};

mod components;
mod enemy;
mod setup;
mod ship;
mod visuals;
mod weapons;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
            ..default()
        }))
        .add_systems(Startup, setup::setup)
        .add_systems(
            Update,
            (
                ship::steer_ship,
                visuals::emit_flames,
                weapons::aim_and_fire_turrets,
                enemy::spawn_enemies,
                enemy::update_enemies,
                ship::move_ships,
                visuals::update_flames,
                enemy::resolve_projectile_hits,
                enemy::handle_player_defeat,
                ship::follow_camera,
                visuals::update_starfield,
                weapons::remove_distant_projectiles,
            )
                .chain(),
        )
        .run();
}
