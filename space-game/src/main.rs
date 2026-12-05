use std::path::PathBuf;

use bevy::{asset::AssetPlugin, prelude::*, window::WindowMode};
use clap::Parser;

mod components;
mod config;
mod crates;
mod enemy;
mod screens;
mod setup;
mod ship;
mod upgrades;
mod visuals;
mod weapons;

/// Loads configuration and starts the Bevy application.
fn main() -> Result<(), config::ConfigError> {
    let cli = config::Cli::parse();
    let config_path = cli
        .config
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("game.json"));
    let game_config = config::GameConfig::load(&config_path)?;
    println!("Loaded game configuration: {game_config}");

    let window_mode = if game_config.fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
    } else {
        WindowMode::Windowed
    };
    let window = Window {
        title: "space game".to_owned(),
        resolution: (game_config.window_width, game_config.window_height).into(),
        mode: window_mode,
        ..default()
    };

    App::new()
        .insert_resource(game_config)
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                }),
        )
        .init_state::<screens::GameState>()
        .init_resource::<components::PlayerWeaponSelection>()
        .init_resource::<upgrades::UpgradeInventory>()
        .init_resource::<upgrades::PlayerUpgradeEffects>()
        .add_systems(Startup, setup::setup)
        .add_systems(
            OnEnter(screens::GameState::StartMenu),
            screens::show_start_screen,
        )
        .add_systems(OnExit(screens::GameState::StartMenu), screens::clear_screen)
        .add_systems(
            Update,
            (screens::weapon_selection_input, screens::start_screen_input)
                .chain()
                .run_if(in_state(screens::GameState::StartMenu)),
        )
        .add_systems(
            OnEnter(screens::GameState::Playing),
            (
                setup::clear_game_world,
                upgrades::reset_upgrades,
                setup::spawn_game_world,
                crates::spawn_initial_crates,
            )
                .chain(),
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
                config::update_game_clock,
                (
                    crates::maintain_crates,
                    crates::update_crate_progress,
                    upgrades::award_crate_upgrades,
                    upgrades::update_upgrade_hud,
                    crates::spawn_crate_defenders,
                )
                    .chain(),
                enemy::spawn_enemies,
                enemy::update_enemies,
                visuals::emit_flames,
                (
                    weapons::aim_and_fire_turrets,
                    weapons::aim_and_fire_laser_turrets,
                    weapons::aim_and_fire_homing_missiles,
                    weapons::guide_homing_missiles,
                )
                    .chain(),
                ship::move_ships,
                enemy::aim_and_fire_enemy_turrets,
                visuals::update_flames,
                enemy::resolve_projectile_hits,
                visuals::update_health_bars,
                visuals::update_minimap,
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
    Ok(())
}
