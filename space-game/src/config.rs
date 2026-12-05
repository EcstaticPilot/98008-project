//! Command-line options, validated JSON configuration, and per-run timing.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

use bevy::prelude::*;
use clap::Parser;
use serde::Deserialize;
use thiserror::Error;

/// Command-line options for launching the game.
#[derive(Debug, Parser)]
#[command(name = "space-game", version, about = "A top-down space combat game")]
pub(crate) struct Cli {
    /// Path to a JSON configuration file.
    #[arg(short, long, value_name = "FILE")]
    pub(crate) config: Option<PathBuf>,
}

/// Validated window, projectile, enemy, and crate-spawn settings loaded from JSON.
#[derive(Clone, Debug, Deserialize, Resource)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct GameConfig {
    /// Initial logical window width in pixels.
    pub(crate) window_width: u32,
    /// Initial logical window height in pixels.
    pub(crate) window_height: u32,
    /// Start in borderless fullscreen mode.
    pub(crate) fullscreen: bool,
    /// Minimum distance from the player for a newly spawned crate.
    pub(crate) crate_spawn_min_distance: f32,
    /// Maximum distance from the player for a newly spawned crate.
    pub(crate) crate_spawn_max_distance: f32,
    /// Maximum distance a projectile may travel from its firing point.
    pub(crate) projectile_max_range: f32,
    /// Player projectile speed in world units per second.
    pub(crate) player_projectile_speed: f32,
    /// Damage dealt by a player projectile.
    pub(crate) player_projectile_damage: f32,
    /// Seconds between player turret shots.
    pub(crate) player_projectile_fire_interval_seconds: f32,
    /// Laser damage per hit.
    pub(crate) laser_projectile_damage: f32,
    /// Laser speed in world units per second.
    pub(crate) laser_projectile_speed: f32,
    /// Seconds between laser shots.
    pub(crate) laser_fire_interval_seconds: f32,
    /// Homing missile damage per hit.
    pub(crate) homing_missile_damage: f32,
    /// Homing missile speed in world units per second.
    pub(crate) homing_missile_speed: f32,
    /// Homing missile steering rate in radians per second.
    pub(crate) homing_missile_turn_rate: f32,
    /// Maximum distance from the player for a missile target lock.
    pub(crate) homing_missile_lock_range: f32,
    /// Seconds between homing missile launches.
    pub(crate) homing_missile_fire_interval_seconds: f32,
    /// Enemy projectile speed in world units per second.
    pub(crate) enemy_projectile_speed: f32,
    /// Damage dealt by an enemy projectile.
    pub(crate) enemy_projectile_damage: f32,
    /// Ordered difficulty stages for enemy spawning.
    pub(crate) enemy_waves: Vec<EnemyWave>,
}

/// Enemy spawn pacing and population limit for one difficulty stage.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EnemyWave {
    /// Gameplay elapsed time at which this stage begins.
    pub(crate) starts_after_seconds: f32,
    /// Seconds between spawn attempts during this stage.
    pub(crate) spawn_interval_seconds: f32,
    /// Maximum number of active enemies during this stage.
    pub(crate) max_enemies: usize,
}

/// Tracks elapsed gameplay time and the next enemy spawn attempt.
#[derive(Default, Resource)]
pub(crate) struct GameSession {
    /// Seconds elapsed since the current run began.
    pub(crate) elapsed_seconds: f32,
    /// Time accumulated toward the next enemy spawn attempt.
    pub(crate) spawn_timer: f32,
}

/// Errors returned when a game configuration cannot be loaded or validated.
#[derive(Debug, Error)]
pub(crate) enum ConfigError {
    /// The configuration file could not be read.
    #[error("could not read configuration `{path}`: {source}")]
    Read {
        /// File that failed to load.
        path: PathBuf,
        /// Underlying filesystem error.
        #[source]
        source: io::Error,
    },
    /// The configuration file contains invalid JSON.
    #[error("could not parse configuration `{path}`: {source}")]
    Parse {
        /// File that failed to parse.
        path: PathBuf,
        /// Underlying JSON error.
        #[source]
        source: serde_json::Error,
    },
    /// A parsed setting is outside the supported range.
    #[error("invalid configuration: {0}")]
    Invalid(String),
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            window_width: 1280,
            window_height: 720,
            fullscreen: false,
            crate_spawn_min_distance: 3000.0,
            crate_spawn_max_distance: 5000.0,
            projectile_max_range: 3000.0,
            player_projectile_speed: 500.0,
            player_projectile_damage: 20.0,
            player_projectile_fire_interval_seconds: 0.5,
            laser_projectile_damage: 4.0,
            laser_projectile_speed: 1000.0,
            laser_fire_interval_seconds: 0.1,
            homing_missile_damage: 45.0,
            homing_missile_speed: 320.0,
            homing_missile_turn_rate: 2.4,
            homing_missile_lock_range: 1500.0,
            homing_missile_fire_interval_seconds: 2.0,
            enemy_projectile_speed: 360.0,
            enemy_projectile_damage: 12.0,
            enemy_waves: vec![
                EnemyWave {
                    starts_after_seconds: 0.0,
                    spawn_interval_seconds: 4.0,
                    max_enemies: 6,
                },
                EnemyWave {
                    starts_after_seconds: 120.0,
                    spawn_interval_seconds: 3.0,
                    max_enemies: 8,
                },
                EnemyWave {
                    starts_after_seconds: 240.0,
                    spawn_interval_seconds: 2.2,
                    max_enemies: 10,
                },
            ],
        }
    }
}

impl GameConfig {
    /// Loads, parses, and validates a JSON configuration file.
    pub(crate) fn load(path: &Path) -> Result<Self, ConfigError> {
        let contents = fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_owned(),
            source,
        })?;
        let config: Self =
            serde_json::from_str(&contents).map_err(|source| ConfigError::Parse {
                path: path.to_owned(),
                source,
            })?;
        config.validate()?;
        Ok(config)
    }

    /// Returns the active enemy stage for the given run time, if one applies.
    pub(crate) fn wave_at(&self, elapsed_seconds: f32) -> Option<&EnemyWave> {
        self.enemy_waves
            .iter()
            .rev()
            .find(|wave| wave.starts_after_seconds <= elapsed_seconds)
    }

    /// Rejects invalid window values and unordered or unusable enemy stages.
    fn validate(&self) -> Result<(), ConfigError> {
        if !(640..=7680).contains(&self.window_width) || !(360..=4320).contains(&self.window_height)
        {
            return Err(ConfigError::Invalid(format!(
                "window size {}x{} is outside supported bounds",
                self.window_width, self.window_height
            )));
        }

        if !self.crate_spawn_min_distance.is_finite()
            || !self.crate_spawn_max_distance.is_finite()
            || self.crate_spawn_min_distance <= 0.0
            || self.crate_spawn_max_distance <= self.crate_spawn_min_distance
        {
            return Err(ConfigError::Invalid(
                "crate spawn distances must be finite, positive, and increasing".to_owned(),
            ));
        }

        let projectile_settings = [
            self.projectile_max_range,
            self.player_projectile_speed,
            self.player_projectile_damage,
            self.player_projectile_fire_interval_seconds,
            self.laser_projectile_damage,
            self.laser_projectile_speed,
            self.laser_fire_interval_seconds,
            self.homing_missile_damage,
            self.homing_missile_speed,
            self.homing_missile_turn_rate,
            self.homing_missile_fire_interval_seconds,
            self.enemy_projectile_speed,
            self.enemy_projectile_damage,
        ];
        if projectile_settings
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0)
        {
            return Err(ConfigError::Invalid(
                "projectile range, speed, damage, and firing interval must be finite and positive"
                    .to_owned(),
            ));
        }

        if !self.homing_missile_lock_range.is_finite() || self.homing_missile_lock_range <= 0.0 {
            return Err(ConfigError::Invalid(
                "homing missile lock range must be finite and positive".to_owned(),
            ));
        }

        let Some(first_wave) = self.enemy_waves.first() else {
            return Err(ConfigError::Invalid(
                "enemy_waves must contain a stage starting at time zero".to_owned(),
            ));
        };
        if first_wave.starts_after_seconds != 0.0 {
            return Err(ConfigError::Invalid(
                "the first enemy wave must start at time zero".to_owned(),
            ));
        }

        let mut previous_start = -1.0;
        for (index, wave) in self.enemy_waves.iter().enumerate() {
            if !wave.starts_after_seconds.is_finite()
                || wave.starts_after_seconds < 0.0
                || wave.starts_after_seconds <= previous_start
            {
                return Err(ConfigError::Invalid(format!(
                    "enemy wave {index} start times must be finite and strictly increasing"
                )));
            }
            if !wave.spawn_interval_seconds.is_finite() || wave.spawn_interval_seconds <= 0.0 {
                return Err(ConfigError::Invalid(format!(
                    "enemy wave {index} spawn interval must be finite and positive"
                )));
            }
            if wave.max_enemies == 0 {
                return Err(ConfigError::Invalid(format!(
                    "enemy wave {index} must allow at least one enemy"
                )));
            }
            previous_start = wave.starts_after_seconds;
        }
        Ok(())
    }
}

impl fmt::Display for GameConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}x{} window, {} enemy stages",
            self.window_width,
            self.window_height,
            self.enemy_waves.len()
        )
    }
}

/// Advances the run clock while the gameplay systems are active.
pub(crate) fn update_game_clock(mut session: ResMut<GameSession>, time: Res<Time>) {
    session.elapsed_seconds += time.delta_secs();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_waves_progress_and_stop_at_the_last_stage() {
        let config = GameConfig::default();

        assert_eq!(config.wave_at(0.0).map(|wave| wave.max_enemies), Some(6));
        assert_eq!(config.wave_at(180.0).map(|wave| wave.max_enemies), Some(8));
        assert_eq!(config.wave_at(300.0).map(|wave| wave.max_enemies), Some(10));
    }

    #[test]
    fn invalid_enemy_wave_order_is_rejected() {
        let mut config = GameConfig::default();
        config.enemy_waves.swap(1, 2);

        assert!(config.validate().is_err());
    }

    #[test]
    fn invalid_crate_spawn_distances_are_rejected() {
        let mut config = GameConfig::default();
        config.crate_spawn_max_distance = config.crate_spawn_min_distance;

        assert!(config.validate().is_err());
    }

    #[test]
    fn invalid_projectile_settings_are_rejected() {
        let config = GameConfig {
            projectile_max_range: 0.0,
            ..GameConfig::default()
        };

        assert!(config.validate().is_err());
    }

    #[test]
    fn invalid_homing_missile_lock_range_is_rejected() {
        let config = GameConfig {
            homing_missile_lock_range: 0.0,
            ..GameConfig::default()
        };

        assert!(config.validate().is_err());
    }

    #[test]
    fn new_weapon_profiles_have_distinct_firing_styles() {
        let config = GameConfig::default();

        assert!(config.laser_projectile_speed > config.player_projectile_speed);
        assert!(config.laser_projectile_damage < config.player_projectile_damage);
        assert!(
            config.laser_fire_interval_seconds < config.player_projectile_fire_interval_seconds
        );
        assert!(config.homing_missile_speed < config.player_projectile_speed);
        assert!(config.homing_missile_damage > config.player_projectile_damage);
        assert!(
            config.homing_missile_fire_interval_seconds
                > config.player_projectile_fire_interval_seconds
        );
    }

    #[test]
    fn json_configuration_overrides_selected_defaults() {
        let config: GameConfig = serde_json::from_str(
            r#"{"window_width":1600,"projectile_max_range":3600.0,"player_projectile_speed":650.0,"laser_fire_interval_seconds":0.08,"homing_missile_turn_rate":3.0,"homing_missile_lock_range":1200.0,"enemy_waves":[{"starts_after_seconds":0.0,"spawn_interval_seconds":2.5,"max_enemies":4}]}"#,
        )
        .expect("valid JSON should deserialize using defaults for omitted fields");
        config.validate().expect("configuration should be valid");

        assert_eq!(config.window_width, 1600);
        assert_eq!(config.window_height, 720);
        assert_eq!(config.crate_spawn_min_distance, 3000.0);
        assert_eq!(config.crate_spawn_max_distance, 5000.0);
        assert_eq!(config.projectile_max_range, 3600.0);
        assert_eq!(config.player_projectile_speed, 650.0);
        assert_eq!(config.laser_fire_interval_seconds, 0.08);
        assert_eq!(config.homing_missile_turn_rate, 3.0);
        assert_eq!(config.homing_missile_lock_range, 1200.0);
        assert_eq!(config.enemy_waves[0].spawn_interval_seconds, 2.5);
    }

    #[test]
    fn bundled_configuration_loads_from_disk() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("game.json");
        let config = GameConfig::load(&path).expect("bundled configuration should load");

        assert_eq!(config.enemy_waves.len(), 3);
        assert_eq!(config.wave_at(0.0).unwrap().max_enemies, 6);
        assert_eq!(config.crate_spawn_min_distance, 3000.0);
        assert_eq!(config.crate_spawn_max_distance, 5000.0);
        assert_eq!(config.projectile_max_range, 3000.0);
        assert_eq!(config.laser_projectile_speed, 1000.0);
        assert_eq!(config.homing_missile_fire_interval_seconds, 2.0);
        assert_eq!(config.homing_missile_lock_range, 1500.0);
    }
}
