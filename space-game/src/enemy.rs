//! Spawns hostile ships, steers them toward the player, and resolves combat.

use bevy::prelude::*;

use crate::components::{
    EnemyAssets, EnemyShip, GameEntity, Health, Player, PlayerDefeated, Projectile,
    ProjectileFaction, Thrust, Velocity,
};
use crate::screens::GameState;

const ENEMY_SPAWN_INTERVAL: f32 = 4.0;
const MAX_ACTIVE_ENEMIES: usize = 6;
const ENEMY_SPAWN_MIN_DISTANCE: f32 = 700.0;
const ENEMY_SPAWN_MAX_DISTANCE: f32 = 950.0;
const ENEMY_ENGAGE_DISTANCE: f32 = 320.0;
const ENEMY_RETREAT_DISTANCE: f32 = 190.0;
const ENEMY_ATTACK_RANGE: f32 = 700.0;
const ENEMY_SHOT_INTERVAL: f32 = 1.4;
const ENEMY_PROJECTILE_SPEED: f32 = 300.0;
const ENEMY_PROJECTILE_DAMAGE: f32 = 12.0;
const ENEMY_HEALTH: f32 = 60.0;
const PLAYER_HIT_RADIUS: f32 = 30.0;
const ENEMY_HIT_RADIUS: f32 = 24.0;

fn random_unit(state: &mut u64) -> f32 {
    if *state == 0 {
        *state = 0xD1B5_4A32_D192_ED03;
    }
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / 16_777_216.0
}

fn random_range(state: &mut u64, min: f32, max: f32) -> f32 {
    min + (max - min) * random_unit(state)
}

/// Adds enemies around the camera's view at a steady, capped rate.
pub(crate) fn spawn_enemies(
    mut commands: Commands,
    time: Res<Time>,
    player: Single<(&Transform, &Health), With<Player>>,
    enemies: Query<(), With<EnemyShip>>,
    assets: Res<EnemyAssets>,
    mut spawn_timer: Local<f32>,
    mut random_state: Local<u64>,
) {
    if player.1.0 <= 0.0 {
        return;
    }

    *spawn_timer += time.delta_secs();
    if *spawn_timer < ENEMY_SPAWN_INTERVAL {
        return;
    }
    *spawn_timer -= ENEMY_SPAWN_INTERVAL;

    if enemies.iter().count() >= MAX_ACTIVE_ENEMIES {
        return;
    }

    let angle = random_range(&mut random_state, 0.0, std::f32::consts::TAU);
    let distance = random_range(
        &mut random_state,
        ENEMY_SPAWN_MIN_DISTANCE,
        ENEMY_SPAWN_MAX_DISTANCE,
    );
    let position = player.0.translation + Vec3::new(angle.cos(), angle.sin(), 0.0) * distance;

    commands.spawn((
        Mesh2d(assets.ship_mesh.clone()),
        MeshMaterial2d(assets.ship_material.clone()),
        Transform::from_translation(position),
        EnemyShip {
            fire_cooldown: random_range(&mut random_state, 0.3, ENEMY_SHOT_INTERVAL),
        },
        Health(ENEMY_HEALTH),
        Velocity(Vec3::ZERO),
        GameEntity,
    ));
}

/// Enemies close to the player hold range and fire aimed projectiles.
pub(crate) fn update_enemies(
    mut commands: Commands,
    time: Res<Time>,
    player: Single<(&Transform, &Health), (With<Player>, Without<EnemyShip>)>,
    mut enemies: Query<
        (&mut Transform, &mut Velocity, &mut EnemyShip),
        (With<EnemyShip>, Without<Player>),
    >,
    assets: Res<EnemyAssets>,
) {
    for (mut transform, mut velocity, mut enemy) in &mut enemies {
        if player.1.0 <= 0.0 {
            velocity.0 = Vec3::ZERO;
            continue;
        }

        let to_player = player.0.translation - transform.translation;
        let distance = to_player.length();
        let direction = to_player.normalize_or_zero();
        if distance > 0.0 {
            transform.rotation =
                Quat::from_rotation_z(direction.y.atan2(direction.x) - std::f32::consts::FRAC_PI_2);
        }

        if distance > ENEMY_ENGAGE_DISTANCE {
            velocity.0 = direction * 105.0;
        } else if distance < ENEMY_RETREAT_DISTANCE {
            velocity.0 = -direction * 70.0;
        } else {
            velocity.0 = Vec3::ZERO;
        }

        enemy.fire_cooldown -= time.delta_secs();
        if distance > ENEMY_ATTACK_RANGE || enemy.fire_cooldown > 0.0 || distance == 0.0 {
            continue;
        }
        enemy.fire_cooldown = ENEMY_SHOT_INTERVAL;

        let projectile_rotation =
            Quat::from_rotation_z(direction.y.atan2(direction.x) - std::f32::consts::FRAC_PI_2);
        commands.spawn((
            Mesh2d(assets.projectile_mesh.clone()),
            MeshMaterial2d(assets.projectile_material.clone()),
            Transform::from_translation(transform.translation + direction * 30.0)
                .with_rotation(projectile_rotation),
            Projectile {
                faction: ProjectileFaction::Enemy,
                damage: ENEMY_PROJECTILE_DAMAGE,
            },
            Velocity(direction * ENEMY_PROJECTILE_SPEED),
            GameEntity,
        ));
    }
}

/// Applies projectile damage to the opposing side and removes struck shots.
pub(crate) fn resolve_projectile_hits(
    mut commands: Commands,
    projectiles: Query<(Entity, &Transform, &Projectile)>,
    mut enemies: Query<(Entity, &Transform, &mut Health), (With<EnemyShip>, Without<Player>)>,
    mut player: Single<(&Transform, &mut Health), (With<Player>, Without<EnemyShip>)>,
) {
    for (projectile_entity, projectile_transform, projectile) in &projectiles {
        match projectile.faction {
            ProjectileFaction::Player => {
                let hit = enemies
                    .iter_mut()
                    .find_map(|(entity, transform, mut health)| {
                        if transform
                            .translation
                            .distance_squared(projectile_transform.translation)
                            <= ENEMY_HIT_RADIUS * ENEMY_HIT_RADIUS
                        {
                            health.0 = (health.0 - projectile.damage).max(0.0);
                            Some((entity, health.0 == 0.0))
                        } else {
                            None
                        }
                    });

                if let Some((enemy_entity, defeated)) = hit {
                    commands.entity(projectile_entity).despawn();
                    if defeated {
                        commands.entity(enemy_entity).despawn();
                    }
                }
            }
            ProjectileFaction::Enemy => {
                if player
                    .0
                    .translation
                    .distance_squared(projectile_transform.translation)
                    <= PLAYER_HIT_RADIUS * PLAYER_HIT_RADIUS
                {
                    player.1.0 = (player.1.0 - projectile.damage).max(0.0);
                    commands.entity(projectile_entity).despawn();
                }
            }
        }
    }
}

/// Stops the player ship after its health reaches zero.
pub(crate) fn handle_player_defeat(
    mut commands: Commands,
    mut next_state: ResMut<NextState<GameState>>,
    mut player: Single<
        (
            Entity,
            &Health,
            &mut Velocity,
            &mut Thrust,
            Option<&PlayerDefeated>,
        ),
        With<Player>,
    >,
) {
    if player.1.0 > 0.0 || player.4.is_some() {
        return;
    }

    player.2.0 = Vec3::ZERO;
    player.3.0 = 0.0;
    commands.entity(player.0).insert(PlayerDefeated);
    next_state.set(GameState::GameOver);
    warn!("Player ship destroyed");
}
