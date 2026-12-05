//! Player turret aiming, projectile firing, and projectile cleanup.

use bevy::prelude::*;

use crate::components::{
    EnemyShip, GameEntity, HomingMissile, HomingMissileWeapon, LaserWeapon, Player, PlayerDefeated,
    Projectile, ProjectileAssets, ProjectileFaction, ProjectileWeapon, TurretHardpoint, Velocity,
};
use crate::config::GameConfig;
use crate::upgrades::PlayerUpgradeEffects;

const MISSILE_AIM_TOLERANCE: f32 = 100.0;
const MISSILE_AIM_CONE_MIN_DOT: f32 = 0.985;

/// Restricts each side turret to its half-plane and leaves the top turret free.
fn constrain_turret_angle(angle: f32, hardpoint: TurretHardpoint) -> f32 {
    let angle = angle.rem_euclid(std::f32::consts::TAU);
    match hardpoint {
        TurretHardpoint::Left => angle.clamp(
            std::f32::consts::FRAC_PI_2,
            3.0 * std::f32::consts::FRAC_PI_2,
        ),
        TurretHardpoint::Right
            if angle > std::f32::consts::FRAC_PI_2 && angle < 3.0 * std::f32::consts::FRAC_PI_2 =>
        {
            if angle < std::f32::consts::PI {
                std::f32::consts::FRAC_PI_2
            } else {
                3.0 * std::f32::consts::FRAC_PI_2
            }
        }
        TurretHardpoint::Right | TurretHardpoint::Top => angle,
    }
}

fn cursor_world_target(
    window: &Window,
    camera: &Camera,
    camera_transform: &GlobalTransform,
) -> Option<Vec2> {
    window.cursor_position().and_then(|cursor_position| {
        camera
            .viewport_to_world_2d(camera_transform, cursor_position)
            .ok()
    })
}

fn aim_turret_at_cursor(
    transform: &mut Transform,
    hardpoint: TurretHardpoint,
    ship_transform: &Transform,
    target: Option<Vec2>,
) {
    if let Some(target) = target {
        let target_local =
            ship_transform.rotation.inverse() * (target.extend(0.0) - ship_transform.translation);
        let aim_vector = target_local.truncate() - transform.translation.truncate();
        if aim_vector.length_squared() > 0.001 {
            let angle = constrain_turret_angle(aim_vector.y.atan2(aim_vector.x), hardpoint);
            transform.rotation = Quat::from_rotation_z(angle);
        }
    }
}

fn turret_launch(
    turret_transform: &Transform,
    ship_transform: &Transform,
    ship_velocity: &Velocity,
    speed: f32,
) -> (Vec3, Vec3, Quat) {
    let local_direction = turret_transform.rotation * Vec3::X;
    let direction = ship_transform.rotation * local_direction;
    let muzzle_position = ship_transform.translation
        + ship_transform.rotation * (turret_transform.translation + local_direction * 14.0);
    let inherited_velocity = Vec3::new(ship_velocity.0.x, ship_velocity.0.y, 0.0);
    let velocity = inherited_velocity + direction * speed;
    let rotation =
        Quat::from_rotation_z(direction.y.atan2(direction.x) - std::f32::consts::FRAC_PI_2);
    (muzzle_position, velocity, rotation)
}

/// Aims the player's turrets at the cursor and fires while F is held.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn aim_and_fire_turrets(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    time: Res<Time>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    player: Single<
        (&Transform, &Velocity, Option<&PlayerDefeated>),
        (With<Player>, Without<TurretHardpoint>),
    >,
    mut turrets: Query<(&mut Transform, &TurretHardpoint, &mut ProjectileWeapon), Without<Player>>,
    projectile_assets: Res<ProjectileAssets>,
    config: Res<GameConfig>,
    upgrades: Res<PlayerUpgradeEffects>,
) {
    let cursor_target = cursor_world_target(&window, camera.0, camera.1);

    for (mut transform, hardpoint, mut weapon) in &mut turrets {
        if player.2.is_some() {
            weapon.cooldown = 0.0;
            continue;
        }

        aim_turret_at_cursor(&mut transform, *hardpoint, player.0, cursor_target);

        if !keyboard_input.pressed(KeyCode::KeyF) {
            weapon.cooldown = 0.0;
            continue;
        }
        weapon.cooldown -= time.delta_secs();
        if weapon.cooldown > 0.0 {
            continue;
        }
        let upgrade_multiplier = 1.0 + upgrades.fire_rate_bonus;
        weapon.cooldown = config.player_projectile_fire_interval_seconds / upgrade_multiplier;

        let (muzzle_position, velocity, projectile_rotation) = turret_launch(
            &transform,
            player.0,
            player.1,
            config.player_projectile_speed * (1.0 + upgrades.projectile_speed_bonus),
        );

        commands.spawn((
            Mesh2d(projectile_assets.mesh.clone()),
            MeshMaterial2d(projectile_assets.material.clone()),
            Projectile {
                faction: ProjectileFaction::Player,
                damage: config.player_projectile_damage,
                origin: muzzle_position.truncate(),
            },
            GameEntity,
            Velocity(velocity),
            Transform::from_translation(muzzle_position).with_rotation(projectile_rotation),
        ));
    }
}

/// Fires fast, low-damage laser shots from any turret explicitly given a laser.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn aim_and_fire_laser_turrets(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    time: Res<Time>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    player: Single<
        (&Transform, &Velocity, Option<&PlayerDefeated>),
        (With<Player>, Without<TurretHardpoint>),
    >,
    mut turrets: Query<(&mut Transform, &TurretHardpoint, &mut LaserWeapon), Without<Player>>,
    projectile_assets: Res<ProjectileAssets>,
    config: Res<GameConfig>,
    upgrades: Res<PlayerUpgradeEffects>,
) {
    let cursor_target = cursor_world_target(&window, camera.0, camera.1);

    for (mut transform, hardpoint, mut weapon) in &mut turrets {
        if player.2.is_some() {
            weapon.cooldown = 0.0;
            continue;
        }
        aim_turret_at_cursor(&mut transform, *hardpoint, player.0, cursor_target);
        if !keyboard_input.pressed(KeyCode::KeyF) {
            weapon.cooldown = 0.0;
            continue;
        }
        weapon.cooldown -= time.delta_secs();
        if weapon.cooldown > 0.0 {
            continue;
        }
        let upgrade_multiplier = 1.0 + upgrades.fire_rate_bonus;
        weapon.cooldown = config.laser_fire_interval_seconds / upgrade_multiplier;

        let (muzzle_position, velocity, rotation) = turret_launch(
            &transform,
            player.0,
            player.1,
            config.laser_projectile_speed * (1.0 + upgrades.projectile_speed_bonus),
        );
        commands.spawn((
            Mesh2d(projectile_assets.laser_mesh.clone()),
            MeshMaterial2d(projectile_assets.laser_material.clone()),
            Projectile {
                faction: ProjectileFaction::Player,
                damage: config.laser_projectile_damage,
                origin: muzzle_position.truncate(),
            },
            GameEntity,
            Velocity(velocity),
            Transform::from_translation(muzzle_position).with_rotation(rotation),
        ));
    }
}

/// Fires missiles toward the cursor, homing only when an aimed target is in lock range.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn aim_and_fire_homing_missiles(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    time: Res<Time>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    player: Single<
        (&Transform, &Velocity, Option<&PlayerDefeated>),
        (With<Player>, Without<TurretHardpoint>),
    >,
    mut turrets: Query<
        (&mut Transform, &TurretHardpoint, &mut HomingMissileWeapon),
        (Without<Player>, Without<EnemyShip>),
    >,
    enemies: Query<(Entity, &Transform), With<EnemyShip>>,
    projectile_assets: Res<ProjectileAssets>,
    config: Res<GameConfig>,
    upgrades: Res<PlayerUpgradeEffects>,
) {
    let cursor_target = cursor_world_target(&window, camera.0, camera.1);
    let locked_target = missile_target_under_cursor(
        player.0.translation.truncate(),
        cursor_target,
        enemies
            .iter()
            .map(|(entity, transform)| (entity, transform.translation.truncate())),
        config.homing_missile_lock_range,
    );

    for (mut transform, hardpoint, mut weapon) in &mut turrets {
        if player.2.is_some() {
            weapon.cooldown = 0.0;
            continue;
        }
        aim_turret_at_cursor(&mut transform, *hardpoint, player.0, cursor_target);
        if !keyboard_input.pressed(KeyCode::KeyF) {
            weapon.cooldown = 0.0;
            continue;
        }
        weapon.cooldown = (weapon.cooldown - time.delta_secs()).max(0.0);
        if weapon.cooldown > 0.0 {
            continue;
        }
        let upgrade_multiplier = 1.0 + upgrades.fire_rate_bonus;
        weapon.cooldown = config.homing_missile_fire_interval_seconds / upgrade_multiplier;

        let (muzzle_position, velocity, rotation) = turret_launch(
            &transform,
            player.0,
            player.1,
            config.homing_missile_speed * (1.0 + upgrades.projectile_speed_bonus),
        );
        commands.spawn((
            Mesh2d(projectile_assets.missile_mesh.clone()),
            MeshMaterial2d(projectile_assets.missile_material.clone()),
            Projectile {
                faction: ProjectileFaction::Player,
                damage: config.homing_missile_damage,
                origin: muzzle_position.truncate(),
            },
            HomingMissile {
                target: locked_target,
                speed: velocity.length(),
                turn_rate: config.homing_missile_turn_rate,
            },
            GameEntity,
            Velocity(velocity),
            Transform::from_translation(muzzle_position).with_rotation(rotation),
        ));
    }
}

/// Guides each missile toward its acquired target without exceeding its turn rate.
#[allow(clippy::type_complexity)]
pub(crate) fn guide_homing_missiles(
    time: Res<Time>,
    mut missiles: Query<
        (&mut Transform, &mut Velocity, &HomingMissile),
        (With<HomingMissile>, Without<EnemyShip>),
    >,
    enemies: Query<&Transform, (With<EnemyShip>, Without<HomingMissile>)>,
) {
    let delta = time.delta_secs();
    for (mut transform, mut velocity, missile) in &mut missiles {
        let Some(target_entity) = missile.target else {
            continue;
        };
        let Ok(target) = enemies.get(target_entity) else {
            continue;
        };
        let new_velocity = homing_velocity(
            velocity.0.truncate(),
            (target.translation - transform.translation).truncate(),
            missile.speed,
            missile.turn_rate * delta,
        );
        velocity.0 = new_velocity.extend(0.0);
        let angle = new_velocity.y.atan2(new_velocity.x) - std::f32::consts::FRAC_PI_2;
        transform.rotation = Quat::from_rotation_z(angle);
    }
}

fn missile_target_under_cursor(
    player_position: Vec2,
    cursor_target: Option<Vec2>,
    enemies: impl Iterator<Item = (Entity, Vec2)>,
    max_lock_range: f32,
) -> Option<Entity> {
    let cursor_target = cursor_target?;
    let cursor_direction = (cursor_target - player_position).normalize_or_zero();
    let max_range_squared = max_lock_range * max_lock_range;
    let aim_tolerance_squared = MISSILE_AIM_TOLERANCE * MISSILE_AIM_TOLERANCE;

    enemies
        .filter(|(_, position)| {
            let target_direction = (*position - player_position).normalize_or_zero();
            let is_aimed_at = position.distance_squared(cursor_target) <= aim_tolerance_squared
                || (cursor_direction.length_squared() > 0.0
                    && cursor_direction.dot(target_direction) >= MISSILE_AIM_CONE_MIN_DOT);
            position.distance_squared(player_position) <= max_range_squared && is_aimed_at
        })
        .min_by(|(_, left), (_, right)| {
            left.distance_squared(cursor_target)
                .total_cmp(&right.distance_squared(cursor_target))
        })
        .map(|(entity, _)| entity)
}

fn homing_velocity(current_velocity: Vec2, target_offset: Vec2, speed: f32, max_turn: f32) -> Vec2 {
    if target_offset.length_squared() <= f32::EPSILON || speed <= 0.0 {
        return current_velocity;
    }
    let current_direction = if current_velocity.length_squared() > f32::EPSILON {
        current_velocity.normalize()
    } else {
        Vec2::Y
    };
    let current_angle = current_direction.y.atan2(current_direction.x);
    let desired_angle = target_offset.y.atan2(target_offset.x);
    let angle_delta = (desired_angle - current_angle + std::f32::consts::PI)
        .rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    let angle = current_angle + angle_delta.clamp(-max_turn.max(0.0), max_turn.max(0.0));
    Vec2::from_angle(angle) * speed
}

/// Removes projectiles that travel too far from the player.
pub(crate) fn remove_distant_projectiles(
    mut commands: Commands,
    projectiles: Query<(Entity, &Transform, &Projectile)>,
    config: Res<GameConfig>,
) {
    for (entity, transform, projectile) in &projectiles {
        if projectile_exceeded_range(
            transform.translation.truncate(),
            projectile.origin,
            config.projectile_max_range,
        ) {
            commands.entity(entity).despawn();
        }
    }
}

fn projectile_exceeded_range(position: Vec2, origin: Vec2, max_range: f32) -> bool {
    position.distance_squared(origin) > max_range * max_range
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{EnemyAttackStyle, ProjectileAssets, TurretHardpoint};
    use crate::upgrades::PlayerUpgradeEffects;
    use std::time::Duration;

    #[test]
    fn projectiles_are_removed_only_after_the_configured_range() {
        let mut app = App::new();
        app.insert_resource(GameConfig::default());
        app.add_systems(Update, remove_distant_projectiles);
        let in_range = app
            .world_mut()
            .spawn((
                Projectile {
                    faction: ProjectileFaction::Player,
                    damage: 20.0,
                    origin: Vec2::ZERO,
                },
                Transform::from_xyz(3000.0, 0.0, 0.0),
            ))
            .id();
        let out_of_range = app
            .world_mut()
            .spawn((
                Projectile {
                    faction: ProjectileFaction::Enemy,
                    damage: 12.0,
                    origin: Vec2::ZERO,
                },
                Transform::from_xyz(3000.1, 0.0, 0.0),
            ))
            .id();

        app.update();

        assert!(app.world().get::<Projectile>(in_range).is_some());
        assert!(app.world().get::<Projectile>(out_of_range).is_none());
    }

    #[test]
    fn homing_missile_turns_toward_enemy_at_its_configured_rate() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.add_systems(Update, guide_homing_missiles);
        let target = app
            .world_mut()
            .spawn((
                EnemyShip {
                    attack_style: EnemyAttackStyle::Charge,
                    flyby_side: 1.0,
                    flyby_passing: false,
                    has_seen_player: false,
                },
                Transform::from_xyz(1000.0, 0.0, 0.0),
            ))
            .id();
        app.world_mut().spawn((
            EnemyShip {
                attack_style: EnemyAttackStyle::HoldDistance,
                flyby_side: 1.0,
                flyby_passing: false,
                has_seen_player: false,
            },
            Transform::from_xyz(0.0, 100.0, 0.0),
        ));
        let missile = app
            .world_mut()
            .spawn((
                HomingMissile {
                    target: Some(target),
                    speed: 320.0,
                    turn_rate: 1.0,
                },
                Transform::default(),
                Velocity(Vec3::Y * 320.0),
            ))
            .id();

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(1));
        app.update();

        let velocity = app.world().get::<Velocity>(missile).unwrap().0.truncate();
        assert!(velocity.x > 0.0);
        assert!(velocity.y > 0.0);
        assert!((velocity.length() - 320.0).abs() < 1e-4);
        assert!((velocity.y.atan2(velocity.x) - (std::f32::consts::FRAC_PI_2 - 1.0)).abs() < 1e-4);
    }

    #[test]
    fn missile_lock_requires_aim_and_respects_maximum_range() {
        let mut world = World::new();
        let aimed_target = world.spawn_empty().id();
        let out_of_range_target = world.spawn_empty().id();
        let outside_aim_tolerance = world.spawn_empty().id();

        assert_eq!(
            missile_target_under_cursor(
                Vec2::ZERO,
                Some(Vec2::new(1000.0, 0.0)),
                [
                    (aimed_target, Vec2::new(2000.0, 0.0)),
                    (out_of_range_target, Vec2::new(3100.0, 0.0)),
                    (outside_aim_tolerance, Vec2::new(1500.0, 400.0)),
                ]
                .into_iter(),
                3000.0,
            ),
            Some(aimed_target)
        );
        assert_eq!(
            missile_target_under_cursor(
                Vec2::ZERO,
                None,
                [(aimed_target, Vec2::new(2000.0, 0.0))].into_iter(),
                3000.0,
            ),
            None
        );
        assert_eq!(
            missile_target_under_cursor(
                Vec2::ZERO,
                Some(Vec2::new(3100.0, 0.0)),
                [(out_of_range_target, Vec2::new(3100.0, 0.0))].into_iter(),
                3000.0,
            ),
            None
        );
    }

    #[test]
    fn missile_launcher_fires_unguided_when_no_target_is_locked() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.insert_resource(GameConfig::default());
        app.insert_resource(PlayerUpgradeEffects::default());
        app.insert_resource(ProjectileAssets {
            mesh: Handle::default(),
            material: Handle::default(),
            laser_mesh: Handle::default(),
            laser_material: Handle::default(),
            missile_mesh: Handle::default(),
            missile_material: Handle::default(),
        });
        app.add_systems(Update, aim_and_fire_homing_missiles);

        app.world_mut().spawn(Window::default());
        app.world_mut().spawn(Camera2d);
        app.world_mut()
            .spawn((Player, Transform::default(), Velocity(Vec3::ZERO)));
        app.world_mut().spawn((
            Transform::default(),
            TurretHardpoint::Top,
            HomingMissileWeapon { cooldown: 0.0 },
        ));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyF);

        app.update();

        let missile_entities: Vec<_> = app
            .world_mut()
            .query_filtered::<Entity, With<HomingMissile>>()
            .iter(app.world())
            .collect();
        assert_eq!(missile_entities.len(), 1);
        assert!(
            app.world()
                .get::<HomingMissile>(missile_entities[0])
                .unwrap()
                .target
                .is_none()
        );
    }

    #[test]
    fn unguided_missile_keeps_its_launch_direction() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.add_systems(Update, guide_homing_missiles);
        let missile = app
            .world_mut()
            .spawn((
                HomingMissile {
                    target: None,
                    speed: 320.0,
                    turn_rate: 1.0,
                },
                Transform::default(),
                Velocity(Vec3::X * 320.0),
            ))
            .id();

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(1));
        app.update();

        assert_eq!(
            app.world().get::<Velocity>(missile).unwrap().0,
            Vec3::X * 320.0
        );
    }

    #[test]
    fn side_turrets_cannot_aim_across_the_ship() {
        let angles = [
            0.0,
            std::f32::consts::FRAC_PI_4,
            std::f32::consts::PI,
            5.0 * std::f32::consts::PI / 4.0,
            3.0 * std::f32::consts::FRAC_PI_2,
            2.0 * std::f32::consts::PI - 0.1,
        ];

        for angle in angles {
            assert!(
                constrain_turret_angle(angle, TurretHardpoint::Left).cos() <= 1e-5,
                "left turret aimed across the ship at angle {angle}"
            );
            assert!(
                constrain_turret_angle(angle, TurretHardpoint::Right).cos() >= -1e-5,
                "right turret aimed across the ship at angle {angle}"
            );
        }
    }
}
