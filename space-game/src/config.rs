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

/// Validated window and enemy-spawn settings loaded from JSON.
#[derive(Clone, Debug, Deserialize, Resource)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct GameConfig {
    /// Initial logical window width in pixels.
    pub(crate) window_width: u32,
    /// Initial logical window height in pixels.
    pub(crate) window_height: u32,
    /// Start in borderless fullscreen mode.
    pub(crate) fullscreen: bool,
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
    fn json_configuration_overrides_selected_defaults() {
        let config: GameConfig = serde_json::from_str(
            r#"{"window_width":1600,"enemy_waves":[{"starts_after_seconds":0.0,"spawn_interval_seconds":2.5,"max_enemies":4}]}"#,
        )
        .expect("valid JSON should deserialize using defaults for omitted fields");
        config.validate().expect("configuration should be valid");

        assert_eq!(config.window_width, 1600);
        assert_eq!(config.window_height, 720);
        assert_eq!(config.enemy_waves[0].spawn_interval_seconds, 2.5);
    }

    #[test]
    fn bundled_configuration_loads_from_disk() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("game.json");
        let config = GameConfig::load(&path).expect("bundled configuration should load");

        assert_eq!(config.enemy_waves.len(), 3);
        assert_eq!(config.wave_at(0.0).unwrap().max_enemies, 6);
    }
}
