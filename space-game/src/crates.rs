//! Supply crate spawning, capture progress, and crate-triggered enemy pressure.

use bevy::prelude::*;

use crate::components::{
    CaptureCrate, CrateAssets, CrateDefender, CrateProgressLabel, EnemyAssets, GameEntity, Player,
};
use crate::enemy;

pub(crate) const CAPTURE_RADIUS: f32 = 220.0;

const INITIAL_CRATE_COUNT: usize = 3;
const CRATE_SPAWN_MIN_DISTANCE: f32 = 850.0;
const CRATE_SPAWN_MAX_DISTANCE: f32 = 1450.0;
const CAPTURE_DURATION_SECONDS: f32 = 18.0;
const PROGRESS_DECAY_DURATION_SECONDS: f32 = 90.0;
const DEFENDER_SPAWN_INTERVAL_SECONDS: f32 = 3.0;
const DEFENDER_SPAWN_MIN_DISTANCE: f32 = 420.0;
const DEFENDER_SPAWN_MAX_DISTANCE: f32 = 600.0;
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
    mut random_state: Local<u64>,
) {
    for _ in 0..INITIAL_CRATE_COUNT {
        spawn_crate(
            &mut commands,
            &assets,
            player.translation,
            &mut random_state,
        );
    }
}

/// Replenishes collected crates so the map always has capture objectives.
pub(crate) fn maintain_crates(
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    crates: Query<(), With<CaptureCrate>>,
    assets: Res<CrateAssets>,
    mut random_state: Local<u64>,
) {
    let missing = INITIAL_CRATE_COUNT.saturating_sub(crates.iter().count());
    for _ in 0..missing {
        spawn_crate(
            &mut commands,
            &assets,
            player.translation,
            &mut random_state,
        );
    }
}

fn spawn_crate(
    commands: &mut Commands<'_, '_>,
    assets: &CrateAssets,
    player_position: Vec3,
    random_state: &mut u64,
) {
    let angle = random_range(random_state, 0.0, std::f32::consts::TAU);
    let distance = random_range(
        random_state,
        CRATE_SPAWN_MIN_DISTANCE,
        CRATE_SPAWN_MAX_DISTANCE,
    );
    let position = player_position + Vec3::new(angle.cos(), angle.sin(), 0.0) * distance;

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
}

/// Updates capture percentages and opens a crate after sustained presence.
pub(crate) fn update_crate_progress(
    mut commands: Commands,
    player: Single<&Transform, With<Player>>,
    time: Res<Time>,
    mut crates: Query<(Entity, &Transform, &mut CaptureCrate)>,
    mut labels: Query<(&ChildOf, &mut Text2d), With<CrateProgressLabel>>,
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
            progress_by_crate.push((entity, capture.progress));
            continue;
        }

        capture.is_capturing =
            player_inside_capture(player_position, transform.translation.truncate());
        capture.progress = advance_progress(capture.progress, capture.is_capturing, delta);

        if capture.progress >= 1.0 {
            capture.opened = true;
            capture.cleanup_timer = OPENED_CRATE_LIFETIME_SECONDS;
            info!("Supply crate opened");

            // TODO: Have the future upgrade system award an upgrade here.
            // Keep upgrade selection and application out of this capture system.
        }

        progress_by_crate.push((entity, capture.progress));
    }

    for (parent, mut label) in &mut labels {
        let Some((_, progress)) = progress_by_crate
            .iter()
            .find(|(entity, _)| *entity == parent.0)
        else {
            continue;
        };
        let percentage = format!("{:.0}%", progress * 100.0);
        if label.0 != percentage {
            label.0 = percentage;
        }
    }
}

/// Spawns defenders at intervals while the player is actively capturing a crate.
pub(crate) fn spawn_crate_defenders(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    mut crates: Query<(&Transform, &mut CaptureCrate)>,
    defenders: Query<(), With<CrateDefender>>,
    mut random_state: Local<u64>,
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

        let angle = random_range(&mut random_state, 0.0, std::f32::consts::TAU);
        let distance = random_range(
            &mut random_state,
            DEFENDER_SPAWN_MIN_DISTANCE,
            DEFENDER_SPAWN_MAX_DISTANCE,
        );
        let position = transform.translation + Vec3::new(angle.cos(), angle.sin(), 0.0) * distance;
        let defender = enemy::spawn_enemy_at(&mut commands, &assets, position, &mut random_state);
        commands.entity(defender).insert(CrateDefender);
        capture.enemy_spawn_timer = DEFENDER_SPAWN_INTERVAL_SECONDS;
        active_defenders += 1;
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
        assert!(player_inside_capture(Vec2::new(220.0, 0.0), Vec2::ZERO));
        assert!(!player_inside_capture(Vec2::new(220.1, 0.0), Vec2::ZERO));
    }

    #[test]
    fn progress_system_advances_inside_and_decays_after_leaving() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.add_systems(Update, update_crate_progress);
        app.world_mut()
            .spawn((Player, Transform::from_xyz(0.0, 0.0, 0.0)));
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
    }

    #[test]
    fn crate_capture_spawns_enemy_defenders() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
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
        let mut defenders = world.query_filtered::<Entity, With<CrateDefender>>();
        assert_eq!(defenders.iter(world).count(), 1);
    }
}
