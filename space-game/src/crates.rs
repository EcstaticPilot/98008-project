//! Supply crate spawning, capture progress, and crate-triggered enemy pressure.

use bevy::prelude::*;

use crate::components::{
    CaptureCrate, CrateAssets, CrateCaptureHud, CrateCaptureHudText, CrateDefender,
    CrateProgressLabel, CrateRewardPending, EnemyAssets, GameEntity, MinimapState, Player,
};
use crate::config::GameConfig;
use crate::enemy;

pub(crate) const CAPTURE_RADIUS: f32 = 880.0;

const INITIAL_CRATE_COUNT: usize = 3;
const MIN_CRATE_SEPARATION: f32 = 3000.0;
const CRATE_POSITION_ATTEMPTS: usize = 128;
const CAPTURE_DURATION_SECONDS: f32 = 18.0;
const PROGRESS_DECAY_DURATION_SECONDS: f32 = 90.0;
const DEFENDER_SPAWN_INTERVAL_SECONDS: f32 = 3.0;
const MAX_ACTIVE_CRATE_DEFENDERS: usize = 3;
const OPENED_CRATE_LIFETIME_SECONDS: f32 = 2.0;

/// Produces a deterministic pseudo-random value in the half-open interval [0, 1).
fn random_unit(state: &mut u64) -> f32 {
    if *state == 0 {
        *state = 0xA076_1D64_78BD_642F;
    }
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / 16_777_216.0
}

/// Produces a deterministic pseudo-random value within the requested range.
fn random_range(state: &mut u64, min: f32, max: f32) -> f32 {
    min + (max - min) * random_unit(state)
}

/// Spawns the initial set of supply crates around the player.
pub(crate) fn spawn_initial_crates(
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    assets: Res<CrateAssets>,
    config: Res<GameConfig>,
    mut random_state: Local<u64>,
) {
    let mut existing_positions = Vec::with_capacity(INITIAL_CRATE_COUNT);
    for _ in 0..INITIAL_CRATE_COUNT {
        let position = spawn_crate(
            &mut commands,
            &assets,
            player.translation,
            &existing_positions,
            &config,
            &mut random_state,
        );
        existing_positions.push(position);
    }
}

/// Replenishes collected crates so the map always has capture objectives.
pub(crate) fn maintain_crates(
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    crates: Query<&Transform, With<CaptureCrate>>,
    assets: Res<CrateAssets>,
    config: Res<GameConfig>,
    mut random_state: Local<u64>,
) {
    let mut existing_positions: Vec<_> = crates
        .iter()
        .map(|transform| transform.translation)
        .collect();
    let missing = INITIAL_CRATE_COUNT.saturating_sub(existing_positions.len());
    for _ in 0..missing {
        let position = spawn_crate(
            &mut commands,
            &assets,
            player.translation,
            &existing_positions,
            &config,
            &mut random_state,
        );
        existing_positions.push(position);
    }
}

fn spawn_crate(
    commands: &mut Commands<'_, '_>,
    assets: &CrateAssets,
    player_position: Vec3,
    existing_positions: &[Vec3],
    config: &GameConfig,
    random_state: &mut u64,
) -> Vec3 {
    let position = crate_spawn_position(
        player_position,
        existing_positions,
        config.crate_spawn_min_distance,
        config.crate_spawn_max_distance,
        random_state,
    );

    commands
        .spawn((
            Transform::from_translation(position),
            CaptureCrate {
                progress: 0.0,
                enemy_spawn_timer: 2.5,
                is_capturing: false,
                opened: false,
                cleanup_timer: OPENED_CRATE_LIFETIME_SECONDS,
            },
            GameEntity,
        ))
        .with_children(|crate_entity| {
            crate_entity.spawn((
                Mesh2d(assets.capture_area_mesh.clone()),
                MeshMaterial2d(assets.capture_area_material.clone()),
                Transform::from_xyz(0.0, 0.0, -0.75),
            ));
            crate_entity.spawn((
                Mesh2d(assets.epicenter_mesh.clone()),
                MeshMaterial2d(assets.epicenter_material.clone()),
                Transform::from_xyz(0.0, 0.0, 0.1)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            ));
            crate_entity.spawn((
                Mesh2d(assets.core_mesh.clone()),
                MeshMaterial2d(assets.core_material.clone()),
                Transform::from_xyz(0.0, 0.0, 0.2),
            ));
            crate_entity.spawn((
                Text2d::new("0%"),
                TextFont {
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(Color::srgb(0.65, 1.0, 0.7)),
                Transform::from_xyz(0.0, CAPTURE_RADIUS + 28.0, 0.3),
                CrateProgressLabel,
            ));
        });
    position
}

fn crate_spawn_position(
    player_position: Vec3,
    existing_positions: &[Vec3],
    min_player_distance: f32,
    max_player_distance: f32,
    random_state: &mut u64,
) -> Vec3 {
    let mut best_position = player_position;
    let mut best_separation = f32::NEG_INFINITY;

    for _ in 0..CRATE_POSITION_ATTEMPTS {
        let angle = random_range(random_state, 0.0, std::f32::consts::TAU);
        let distance = random_range(random_state, min_player_distance, max_player_distance);
        let candidate = player_position + Vec3::new(angle.cos(), angle.sin(), 0.0) * distance;
        let separation = existing_positions
            .iter()
            .map(|position| candidate.distance(*position))
            .fold(f32::INFINITY, f32::min);

        if separation >= MIN_CRATE_SEPARATION {
            return candidate;
        }
        if separation > best_separation {
            best_position = candidate;
            best_separation = separation;
        }
    }

    warn!(
        "could not place crate at least {MIN_CRATE_SEPARATION:.0} units from existing crates; \
         best available separation is {best_separation:.0}"
    );
    best_position
}

/// Updates capture percentages and opens a crate after sustained presence.
pub(crate) fn update_crate_progress(
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    time: Res<Time>,
    mut crates: Query<(Entity, &Transform, &mut CaptureCrate)>,
    mut labels: Query<(&ChildOf, &mut Text2d), With<CrateProgressLabel>>,
    mut capture_hud: Query<&mut Node, With<CrateCaptureHud>>,
    mut capture_hud_text: Query<&mut Text, With<CrateCaptureHudText>>,
) {
    let delta = time.delta_secs();
    let player_position = player.translation.truncate();
    let mut progress_by_crate = Vec::new();

    for (entity, transform, mut capture) in &mut crates {
        if capture.opened {
            capture.cleanup_timer -= delta;
            if capture.cleanup_timer <= 0.0 {
                commands.entity(entity).despawn();
            }
            capture.is_capturing =
                player_inside_capture(player_position, transform.translation.truncate());
            progress_by_crate.push((entity, capture.progress, capture.is_capturing));
            continue;
        }

        capture.is_capturing =
            player_inside_capture(player_position, transform.translation.truncate());
        capture.progress = advance_progress(capture.progress, capture.is_capturing, delta);

        if capture.progress >= 1.0 {
            capture.opened = true;
            capture.cleanup_timer = OPENED_CRATE_LIFETIME_SECONDS;
            commands.entity(entity).insert(CrateRewardPending);
            info!("Supply crate opened");
        }

        progress_by_crate.push((entity, capture.progress, capture.is_capturing));
    }

    for (parent, mut label) in &mut labels {
        let Some((_, progress, _)) = progress_by_crate
            .iter()
            .find(|(entity, _, _)| *entity == parent.0)
        else {
            continue;
        };
        let percentage = format!("{:.0}%", progress * 100.0);
        if label.0 != percentage {
            label.0 = percentage;
        }
    }

    let active_capture = progress_by_crate
        .iter()
        .find(|(_, _, is_capturing)| *is_capturing);
    for mut node in &mut capture_hud {
        node.display = if active_capture.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Some((_, progress, _)) = active_capture {
        let percentage = format!("Crate capture: {:.0}%", progress * 100.0);
        for mut text in &mut capture_hud_text {
            if text.0 != percentage {
                text.0 = percentage.clone();
            }
        }
    }
}

/// Spawns defenders at intervals while the player is actively capturing a crate.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_crate_defenders(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    player: Single<&Transform, With<Player>>,
    minimap: Res<MinimapState>,
    mut crates: Query<(&Transform, &mut CaptureCrate)>,
    defenders: Query<(), With<CrateDefender>>,
    mut random_state: Local<u64>,
    mut spawn_sequence: Local<usize>,
) {
    let mut active_defenders = defenders.iter().count();
    for (transform, mut capture) in &mut crates {
        if !capture.is_capturing || capture.opened {
            continue;
        }

        capture.enemy_spawn_timer -= time.delta_secs();
        if capture.enemy_spawn_timer > 0.0 || active_defenders >= MAX_ACTIVE_CRATE_DEFENDERS {
            continue;
        }

        let position = enemy::enemy_spawn_position_around_crate(
            player.translation,
            transform.translation,
            minimap.range,
            *spawn_sequence,
        );
        let defender = enemy::spawn_enemy_at(&mut commands, &assets, position, &mut random_state);
        commands.entity(defender).insert(CrateDefender);
        capture.enemy_spawn_timer = DEFENDER_SPAWN_INTERVAL_SECONDS;
        active_defenders += 1;
        *spawn_sequence = spawn_sequence.wrapping_add(1);
    }
}

fn player_inside_capture(player_position: Vec2, crate_position: Vec2) -> bool {
    player_position.distance_squared(crate_position) <= CAPTURE_RADIUS * CAPTURE_RADIUS
}

fn advance_progress(progress: f32, capturing: bool, delta_seconds: f32) -> f32 {
    let delta_seconds = delta_seconds.max(0.0);
    let next = if capturing {
        progress + delta_seconds / CAPTURE_DURATION_SECONDS
    } else {
        progress - delta_seconds / PROGRESS_DECAY_DURATION_SECONDS
    };
    next.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::EnemyAssets;
    use std::time::Duration;

    #[test]
    fn capture_progress_builds_inside_and_decays_slowly_outside() {
        assert_eq!(advance_progress(0.0, true, 9.0), 0.5);
        assert!((advance_progress(0.5, false, 10.0) - (0.5 - 10.0 / 90.0)).abs() < 1e-6);
        assert_eq!(advance_progress(0.99, true, 10.0), 1.0);
        assert_eq!(advance_progress(0.01, false, 10.0), 0.0);
    }

    #[test]
    fn capture_requires_the_player_to_be_inside_the_radius() {
        assert!(player_inside_capture(Vec2::new(880.0, 0.0), Vec2::ZERO));
        assert!(!player_inside_capture(Vec2::new(880.1, 0.0), Vec2::ZERO));
    }

    #[test]
    fn spawned_crates_are_at_least_three_thousand_units_apart() {
        let mut random_state = 1;
        let mut positions = Vec::new();
        for _ in 0..INITIAL_CRATE_COUNT {
            let position =
                crate_spawn_position(Vec3::ZERO, &positions, 3000.0, 5000.0, &mut random_state);
            assert!(position.length() >= 3000.0);
            assert!(position.length() <= 5000.0);
            assert!(
                positions
                    .iter()
                    .all(|existing: &Vec3| position.distance(*existing) >= MIN_CRATE_SEPARATION)
            );
            positions.push(position);
        }
    }

    #[test]
    fn progress_system_advances_inside_and_decays_after_leaving() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.add_systems(Update, update_crate_progress);
        app.world_mut()
            .spawn((Player, Transform::from_xyz(0.0, 0.0, 0.0)));
        let hud = app
            .world_mut()
            .spawn((Node::default(), CrateCaptureHud))
            .id();
        let hud_text = app
            .world_mut()
            .spawn((Text::new("Crate capture: 0%"), CrateCaptureHudText))
            .id();
        let crate_entity = app
            .world_mut()
            .spawn((
                Transform::from_xyz(100.0, 0.0, 0.0),
                CaptureCrate {
                    progress: 0.0,
                    enemy_spawn_timer: 2.5,
                    is_capturing: false,
                    opened: false,
                    cleanup_timer: OPENED_CRATE_LIFETIME_SECONDS,
                },
            ))
            .id();

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(9));
        app.update();
        assert!(
            (app.world()
                .get::<CaptureCrate>(crate_entity)
                .unwrap()
                .progress
                - 0.5)
                .abs()
                < 1e-6
        );
        assert_eq!(app.world().get::<Node>(hud).unwrap().display, Display::Flex);
        assert_eq!(
            app.world().get::<Text>(hud_text).unwrap().0,
            "Crate capture: 50%"
        );

        app.world_mut()
            .get_mut::<Transform>(crate_entity)
            .unwrap()
            .translation = Vec3::new(CAPTURE_RADIUS + 1.0, 0.0, 0.0);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(9));
        app.update();
        assert!(
            (app.world()
                .get::<CaptureCrate>(crate_entity)
                .unwrap()
                .progress
                - (0.5 - 9.0 / PROGRESS_DECAY_DURATION_SECONDS))
                .abs()
                < 1e-6
        );
        assert_eq!(app.world().get::<Node>(hud).unwrap().display, Display::None);
    }

    #[test]
    fn crate_opens_when_capture_progress_is_complete() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.add_systems(Update, update_crate_progress);
        app.world_mut()
            .spawn((Player, Transform::from_xyz(0.0, 0.0, 0.0)));
        let crate_entity = app
            .world_mut()
            .spawn((
                Transform::default(),
                CaptureCrate {
                    progress: 0.0,
                    enemy_spawn_timer: 2.5,
                    is_capturing: false,
                    opened: false,
                    cleanup_timer: OPENED_CRATE_LIFETIME_SECONDS,
                },
            ))
            .id();

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(18));
        app.update();

        let capture = app.world().get::<CaptureCrate>(crate_entity).unwrap();
        assert_eq!(capture.progress, 1.0);
        assert!(capture.opened);
        assert!(
            app.world()
                .get::<CrateRewardPending>(crate_entity)
                .is_some()
        );
    }

    #[test]
    fn crate_capture_spawns_enemy_defenders() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(MinimapState::default());
        app.insert_resource(EnemyAssets {
            ship_image: Handle::default(),
            turret_mesh: Handle::default(),
            turret_barrel_mesh: Handle::default(),
            turret_material: Handle::default(),
            turret_barrel_material: Handle::default(),
            health_bar_mesh: Handle::default(),
            health_bar_background: Handle::default(),
            health_bar_fill: Handle::default(),
            projectile_mesh: Handle::default(),
            projectile_material: Handle::default(),
        });
        app.add_systems(Update, spawn_crate_defenders);
        app.world_mut()
            .spawn((Player, Transform::from_xyz(0.0, 0.0, 0.0)));
        app.world_mut().spawn((
            Transform::default(),
            CaptureCrate {
                progress: 0.2,
                enemy_spawn_timer: 0.0,
                is_capturing: true,
                opened: false,
                cleanup_timer: OPENED_CRATE_LIFETIME_SECONDS,
            },
        ));

        app.update();

        let world = app.world_mut();
        let mut defenders = world.query_filtered::<&Transform, With<CrateDefender>>();
        let defender_position = defenders.single(world).unwrap().translation;
        assert!(defender_position.distance(Vec3::ZERO) > crate::components::MINIMAP_MAX_RANGE);
    }
}
