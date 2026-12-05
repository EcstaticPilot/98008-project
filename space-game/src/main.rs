use bevy::{asset::AssetPlugin, prelude::*};

mod components;
mod enemy;
mod screens;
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
        .init_state::<screens::GameState>()
        .add_systems(Startup, setup::setup)
        .add_systems(
            OnEnter(screens::GameState::StartMenu),
            screens::show_start_screen,
        )
        .add_systems(OnExit(screens::GameState::StartMenu), screens::clear_screen)
        .add_systems(
            Update,
            screens::start_screen_input.run_if(in_state(screens::GameState::StartMenu)),
        )
        .add_systems(
            OnEnter(screens::GameState::Playing),
            (setup::clear_game_world, setup::spawn_game_world).chain(),
        )
        .add_systems(
            OnEnter(screens::GameState::GameOver),
            screens::show_end_screen,
        )
        .add_systems(OnExit(screens::GameState::GameOver), screens::clear_screen)
        .add_systems(
            Update,
            screens::end_screen_input.run_if(in_state(screens::GameState::GameOver)),
        )
        .add_systems(
            Update,
            (
                ship::steer_ship,
                enemy::spawn_enemies,
                enemy::update_enemies,
                visuals::emit_flames,
                weapons::aim_and_fire_turrets,
                ship::move_ships,
                enemy::aim_and_fire_enemy_turrets,
                visuals::update_flames,
                enemy::resolve_projectile_hits,
                visuals::update_health_bars,
                visuals::update_damage_flashes,
                enemy::handle_player_defeat,
                ship::follow_camera,
                visuals::update_starfield,
                weapons::remove_distant_projectiles,
            )
                .chain()
                .run_if(in_state(screens::GameState::Playing)),
        )
        .run();
}
