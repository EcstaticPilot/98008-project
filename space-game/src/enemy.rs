//! Enemy spawning, thrust-driven movement, turret fire, and combat resolution.

use bevy::prelude::*;

use crate::components::{
    DamageFlash, Damageable, EnemyAssets, EnemyAttackStyle, EnemyHealthBar, EnemyShip, EnemyTurret,
    FlameEmitter, GameEntity, Health, Player, PlayerDefeated, Projectile, ProjectileFaction,
    Thrust, Velocity,
};
use crate::config::{GameConfig, GameSession};
use crate::screens::GameState;

const ENEMY_SPAWN_MIN_DISTANCE: f32 = 700.0;
const ENEMY_SPAWN_MAX_DISTANCE: f32 = 950.0;
const ENEMY_HEALTH: f32 = 60.0;
const ENEMY_THRUST_ACCELERATION: f32 = 180.0;
const ENEMY_TURN_ACCELERATION: f32 = 7.0;
const ENEMY_MAX_TURN_RATE: f32 = 2.8;
const ENEMY_HOLD_RANGE: f32 = 460.0;
const ENEMY_FLYBY_START_DISTANCE: f32 = 360.0;
const ENEMY_FLYBY_END_DISTANCE: f32 = 760.0;
const ENEMY_PROJECTILE_SPEED: f32 = 360.0;
const ENEMY_PROJECTILE_DAMAGE: f32 = 12.0;
const DAMAGE_FLASH_DURATION: f32 = 0.18;
const PLAYER_HIT_RADIUS: f32 = 30.0;
const ENEMY_HIT_RADIUS: f32 = 30.0;

/// Produces a deterministic pseudo-random value in the half-open interval [0, 1).
fn random_unit(state: &mut u64) -> f32 {
    if *state == 0 {
        *state = 0xD1B5_4A32_D192_ED03;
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

/// Selects one of the three enemy attack styles from a normalized random value.
fn random_attack_style(value: f32) -> EnemyAttackStyle {
    match (value * 3.0) as u32 {
        0 => EnemyAttackStyle::HoldDistance,
        1 => EnemyAttackStyle::Charge,
        _ => EnemyAttackStyle::FlyBy,
    }
}

/// Spawns a fully equipped enemy at the supplied world position.
pub(crate) fn spawn_enemy_at(
    commands: &mut Commands<'_, '_>,
    assets: &EnemyAssets,
    position: Vec3,
    random_state: &mut u64,
) -> Entity {
    let attack_style = random_attack_style(random_unit(random_state));
    let flyby_side = if random_unit(random_state) < 0.5 {
        -1.0
    } else {
        1.0
    };
    let mut sprite = Sprite::from_image(assets.ship_image.clone());
    sprite.custom_size = Some(Vec2::new(72.0, 108.0));

    commands
        .spawn((
            sprite,
            Transform::from_translation(position),
            EnemyShip {
                attack_style,
                flyby_side,
                flyby_passing: false,
            },
            Health(ENEMY_HEALTH),
            Velocity(Vec3::ZERO),
            Thrust(0.0),
            FlameEmitter {
                exhaust_offset: 49.0,
                spawn_accumulator: 0.0,
            },
            GameEntity,
        ))
        .with_children(|parent| {
            for side in [-1.0, 1.0] {
                parent
                    .spawn((
                        Mesh2d(assets.turret_mesh.clone()),
                        MeshMaterial2d(assets.turret_material.clone()),
                        Transform::from_xyz(side * 17.0, 10.0, 1.0),
                        EnemyTurret {
                            side,
                            fire_cooldown: random_range(random_state, 0.2, 0.8),
                        },
                    ))
                    .with_children(|turret| {
                        turret.spawn((
                            Mesh2d(assets.turret_barrel_mesh.clone()),
                            MeshMaterial2d(assets.turret_barrel_material.clone()),
                            Transform::from_xyz(7.0, 0.0, 0.1),
                        ));
                    });
            }

            for is_fill in [false, true] {
                parent.spawn((
                    Mesh2d(assets.health_bar_mesh.clone()),
                    MeshMaterial2d(if is_fill {
                        assets.health_bar_fill.clone()
                    } else {
                        assets.health_bar_background.clone()
                    }),
                    Transform::from_xyz(0.0, 66.0, 2.0),
                    Visibility::Hidden,
                    EnemyHealthBar {
                        max_health: ENEMY_HEALTH,
                        is_fill,
                    },
                ));
            }
        })
        .id()
}

/// Adds enemies around the camera's view using the active difficulty stage.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_enemies(
    mut commands: Commands,
    time: Res<Time>,
    config: Res<GameConfig>,
    mut session: ResMut<GameSession>,
    player: Single<(&Transform, &Health), With<Player>>,
    enemies: Query<(), With<EnemyShip>>,
    assets: Res<EnemyAssets>,
    mut random_state: Local<u64>,
) {
    if player.1.0 <= 0.0 {
        return;
    }

    let Some(wave) = config.wave_at(session.elapsed_seconds) else {
        error!("game configuration has no enemy wave for the current run time");
        return;
    };

    session.spawn_timer += time.delta_secs();
    if session.spawn_timer < wave.spawn_interval_seconds {
        return;
    }
    session.spawn_timer -= wave.spawn_interval_seconds;

    if enemies.iter().count() >= wave.max_enemies {
        return;
    }

    let angle = random_range(&mut random_state, 0.0, std::f32::consts::TAU);
    let distance = random_range(
        &mut random_state,
        ENEMY_SPAWN_MIN_DISTANCE,
        ENEMY_SPAWN_MAX_DISTANCE,
    );
    let position = player.0.translation + Vec3::new(angle.cos(), angle.sin(), 0.0) * distance;
    spawn_enemy_at(&mut commands, &assets, position, &mut random_state);
}

/// Computes the desired movement direction for an enemy's current strategy.
fn navigation_heading(
    style: EnemyAttackStyle,
    flyby_passing: bool,
    toward_player: Vec2,
    away_from_player: Vec2,
    flyby_side: f32,
) -> Vec2 {
    match style {
        EnemyAttackStyle::FlyBy if flyby_passing => {
            let tangent = Vec2::new(-away_from_player.y, away_from_player.x) * flyby_side;
            (away_from_player * 0.55 + tangent).normalize_or_zero()
        }
        _ => toward_player,
    }
}

/// Applies angular and linear acceleration based on each enemy's attack style.
#[allow(clippy::type_complexity)]
pub(crate) fn update_enemies(
    player: Single<(&Transform, &Health), (With<Player>, Without<EnemyShip>)>,
    mut enemies: Query<
        (&Transform, &mut Velocity, &mut Thrust, &mut EnemyShip),
        (With<EnemyShip>, Without<Player>),
    >,
    time: Res<Time>,
) {
    let delta = time.delta_secs();
    if player.1.0 <= 0.0 {
        for (_, mut velocity, mut thrust, _) in &mut enemies {
            velocity.0 = Vec3::ZERO;
            thrust.0 = 0.0;
        }
        return;
    }

    for (transform, mut velocity, mut thrust, mut enemy) in &mut enemies {
        let to_player = (player.0.translation - transform.translation).truncate();
        let distance = to_player.length();
        let toward_player = to_player.normalize_or_zero();
        if distance <= f32::EPSILON {
            thrust.0 = 0.0;
            continue;
        }

        if enemy.attack_style == EnemyAttackStyle::FlyBy {
            if enemy.flyby_passing && distance > ENEMY_FLYBY_END_DISTANCE {
                enemy.flyby_passing = false;
            } else if !enemy.flyby_passing && distance < ENEMY_FLYBY_START_DISTANCE {
                enemy.flyby_passing = true;
            }
        }

        let away_from_player = -toward_player;
        let desired_heading = navigation_heading(
            enemy.attack_style,
            enemy.flyby_passing,
            toward_player,
            away_from_player,
            enemy.flyby_side,
        );
        let desired_angle =
            desired_heading.y.atan2(desired_heading.x) - std::f32::consts::FRAC_PI_2;
        let current_angle = transform.rotation.to_euler(EulerRot::ZYX).0;
        let angle_error = (desired_angle - current_angle + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let angular_acceleration = angle_error.clamp(-1.0, 1.0) * ENEMY_TURN_ACCELERATION;
        velocity.0.z = (velocity.0.z + angular_acceleration * delta)
            .clamp(-ENEMY_MAX_TURN_RATE, ENEMY_MAX_TURN_RATE);

        let alignment = angle_error.cos().max(0.0);
        let throttle = match enemy.attack_style {
            EnemyAttackStyle::HoldDistance => {
                let radial_speed = velocity.0.truncate().dot(toward_player);
                let desired_radial_speed =
                    ((distance - ENEMY_HOLD_RANGE) * 0.55).clamp(-90.0, 110.0);
                ((desired_radial_speed - radial_speed) / 135.0).clamp(-0.9, 1.0)
            }
            EnemyAttackStyle::Charge => 1.0,
            EnemyAttackStyle::FlyBy => 0.9,
        };
        thrust.0 = if alignment > 0.25 {
            throttle * alignment
        } else {
            0.0
        };

        let forward = transform.rotation * Vec3::Y;
        velocity.0 += forward * (thrust.0 * ENEMY_THRUST_ACCELERATION * delta);
        velocity.0.x *= 1.0 - 0.06 * delta;
        velocity.0.y *= 1.0 - 0.06 * delta;

        let max_speed = match enemy.attack_style {
            EnemyAttackStyle::HoldDistance => 210.0,
            EnemyAttackStyle::Charge => 330.0,
            EnemyAttackStyle::FlyBy => 260.0,
        };
        let new_speed = velocity.0.truncate().length();
        if new_speed > max_speed {
            velocity.0.x *= max_speed / new_speed;
            velocity.0.y *= max_speed / new_speed;
        }
    }
}

/// Independently aims the enemy's twin turrets and fires style-specific shots.
#[allow(clippy::type_complexity)]
pub(crate) fn aim_and_fire_enemy_turrets(
    mut commands: Commands,
    time: Res<Time>,
    player: Single<&Transform, (With<Player>, Without<EnemyTurret>)>,
    enemies: Query<(&Transform, &EnemyShip, &Velocity), (With<EnemyShip>, Without<EnemyTurret>)>,
    mut turrets: Query<
        (&ChildOf, &mut Transform, &mut EnemyTurret),
        (With<EnemyTurret>, Without<EnemyShip>),
    >,
    assets: Res<EnemyAssets>,
) {
    for (parent, mut turret_transform, mut turret) in &mut turrets {
        let Ok((ship_transform, enemy, ship_velocity)) = enemies.get(parent.0) else {
            continue;
        };
        let target_local =
            ship_transform.rotation.inverse() * (player.translation - ship_transform.translation);
        let aim_vector = target_local.truncate() - turret_transform.translation.truncate();
        if aim_vector.length_squared() <= 0.001 {
            continue;
        }

        let aim_angle = aim_vector.y.atan2(aim_vector.x);
        turret_transform.rotation = Quat::from_rotation_z(aim_angle);
        turret.fire_cooldown -= time.delta_secs();

        let distance = ship_transform.translation.distance(player.translation);
        let (attack_range, shot_interval, spread) = match enemy.attack_style {
            EnemyAttackStyle::HoldDistance => (720.0, 1.15, 0.0),
            EnemyAttackStyle::Charge => (620.0, 0.62, 0.0),
            EnemyAttackStyle::FlyBy => (470.0, 0.82, turret.side * 0.08),
        };
        if distance > attack_range || turret.fire_cooldown > 0.0 {
            continue;
        }
        turret.fire_cooldown = shot_interval;

        let local_direction = Vec3::new(aim_angle.cos(), aim_angle.sin(), 0.0);
        let direction =
            (Quat::from_rotation_z(spread) * ship_transform.rotation * local_direction).normalize();
        let muzzle_position = ship_transform.translation
            + ship_transform.rotation * (turret_transform.translation + local_direction * 12.0);
        let projectile_rotation =
            Quat::from_rotation_z(direction.y.atan2(direction.x) - std::f32::consts::FRAC_PI_2);
        let inherited_velocity = ship_velocity.0.truncate().extend(0.0);

        commands.spawn((
            Mesh2d(assets.projectile_mesh.clone()),
            MeshMaterial2d(assets.projectile_material.clone()),
            Transform::from_translation(muzzle_position).with_rotation(projectile_rotation),
            Projectile {
                faction: ProjectileFaction::Enemy,
                damage: ENEMY_PROJECTILE_DAMAGE,
            },
            Velocity(inherited_velocity + direction * ENEMY_PROJECTILE_SPEED),
            GameEntity,
        ));
    }
}

/// Applies projectile damage to the opposing side and removes struck shots.
#[allow(clippy::type_complexity)]
pub(crate) fn resolve_projectile_hits(
    mut commands: Commands,
    projectiles: Query<(Entity, &Transform, &Projectile)>,
    mut enemies: Query<(Entity, &Transform, &mut Health), (With<EnemyShip>, Without<Player>)>,
    mut player: Single<(Entity, &Transform, &mut Health), (With<Player>, Without<EnemyShip>)>,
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
                            Some((entity, health.apply_damage(projectile.damage)))
                        } else {
                            None
                        }
                    });

                if let Some((enemy_entity, defeated)) = hit {
                    commands.entity(projectile_entity).despawn();
                    if defeated {
                        commands.entity(enemy_entity).despawn();
                    } else {
                        commands.entity(enemy_entity).insert(DamageFlash {
                            remaining: DAMAGE_FLASH_DURATION,
                        });
                    }
                }
            }
            ProjectileFaction::Enemy => {
                if player
                    .1
                    .translation
                    .distance_squared(projectile_transform.translation)
                    <= PLAYER_HIT_RADIUS * PLAYER_HIT_RADIUS
                {
                    player.2.apply_damage(projectile.damage);
                    commands.entity(player.0).insert(DamageFlash {
                        remaining: DAMAGE_FLASH_DURATION,
                    });
                    commands.entity(projectile_entity).despawn();
                }
            }
        }
    }
}

/// Stops the player and transitions to the game-over state at zero health.
#[allow(clippy::type_complexity)]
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

#[cfg(test)]
mod tests {
    use super::*;

    fn combat_app(faction: ProjectileFaction, damage: f32) -> (App, Entity, Entity, Entity) {
        let mut app = App::new();
        app.add_systems(Update, resolve_projectile_hits);
        let player = app
            .world_mut()
            .spawn((Player, Health(100.0), Transform::default()))
            .id();
        let enemy = app
            .world_mut()
            .spawn((
                EnemyShip {
                    attack_style: EnemyAttackStyle::Charge,
                    flyby_side: 1.0,
                    flyby_passing: false,
                },
                Health(ENEMY_HEALTH),
                Transform::default(),
            ))
            .id();
        let projectile = app
            .world_mut()
            .spawn((Projectile { faction, damage }, Transform::default()))
            .id();
        (app, player, enemy, projectile)
    }

    #[test]
    fn attack_style_selection_covers_all_three_styles() {
        assert_eq!(random_attack_style(0.0), EnemyAttackStyle::HoldDistance);
        assert_eq!(random_attack_style(0.34), EnemyAttackStyle::Charge);
        assert_eq!(random_attack_style(0.67), EnemyAttackStyle::FlyBy);
    }

    #[test]
    fn flyby_changes_course_after_its_approach() {
        let toward = Vec2::Y;
        let away = -toward;
        let approach = navigation_heading(EnemyAttackStyle::FlyBy, false, toward, away, 1.0);
        let pass = navigation_heading(EnemyAttackStyle::FlyBy, true, toward, away, 1.0);

        assert_eq!(approach, toward);
        assert_ne!(pass, toward);
        assert!((pass.length() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn player_projectile_damages_enemy_and_triggers_flash() {
        let (mut app, _, enemy, _) = combat_app(ProjectileFaction::Player, 20.0);

        app.update();

        assert_eq!(app.world().get::<Health>(enemy).unwrap().0, 40.0);
        assert!(app.world().get::<DamageFlash>(enemy).is_some());
    }

    #[test]
    fn enemy_projectile_damages_player_and_triggers_flash() {
        let (mut app, player, _, _) = combat_app(ProjectileFaction::Enemy, 12.0);

        app.update();

        assert_eq!(app.world().get::<Health>(player).unwrap().0, 88.0);
        assert!(app.world().get::<DamageFlash>(player).is_some());
    }

    #[test]
    fn lethal_player_projectile_removes_enemy() {
        let (mut app, _, enemy, _) = combat_app(ProjectileFaction::Player, ENEMY_HEALTH);

        app.update();

        assert!(app.world().get::<Health>(enemy).is_none());
    }
}
