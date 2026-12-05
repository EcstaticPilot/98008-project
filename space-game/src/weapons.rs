//! Player turret aiming, projectile firing, and projectile cleanup.

use bevy::prelude::*;

use crate::components::{
    GameEntity, Player, PlayerDefeated, Projectile, ProjectileAssets, ProjectileFaction,
    ProjectileWeapon, TurretHardpoint, Velocity,
};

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
) {
    let cursor_target = window.cursor_position().and_then(|cursor_position| {
        camera
            .0
            .viewport_to_world_2d(camera.1, cursor_position)
            .ok()
    });

    for (mut transform, hardpoint, mut weapon) in &mut turrets {
        if player.2.is_some() {
            weapon.cooldown = 0.0;
            continue;
        }

        if let Some(target) = cursor_target {
            let target_local =
                player.0.rotation.inverse() * (target.extend(0.0) - player.0.translation);
            let aim_vector = target_local.truncate() - transform.translation.truncate();
            if aim_vector.length_squared() > 0.001 {
                let angle = constrain_turret_angle(aim_vector.y.atan2(aim_vector.x), *hardpoint);
                transform.rotation = Quat::from_rotation_z(angle);
            }
        }

        if !keyboard_input.pressed(KeyCode::KeyF) {
            weapon.cooldown = 0.0;
            continue;
        }
        weapon.cooldown -= time.delta_secs();
        if weapon.cooldown > 0.0 {
            continue;
        }
        weapon.cooldown = 0.5;

        let local_direction = transform.rotation * Vec3::X;
        let direction = player.0.rotation * local_direction;
        let muzzle_position = player.0.translation
            + player.0.rotation * (transform.translation + local_direction * 14.0);
        let inherited_velocity = Vec3::new(player.1.0.x, player.1.0.y, 0.0);
        let projectile_rotation =
            Quat::from_rotation_z(direction.y.atan2(direction.x) - std::f32::consts::FRAC_PI_2);

        commands.spawn((
            Mesh2d(projectile_assets.mesh.clone()),
            MeshMaterial2d(projectile_assets.material.clone()),
            Projectile {
                faction: ProjectileFaction::Player,
                damage: 20.0,
            },
            GameEntity,
            Velocity(inherited_velocity + direction * 500.0),
            Transform::from_translation(muzzle_position).with_rotation(projectile_rotation),
        ));
    }
}

/// Removes projectiles that travel too far from the player.
pub(crate) fn remove_distant_projectiles(
    mut commands: Commands,
    projectiles: Query<(Entity, &Transform), With<Projectile>>,
    player: Single<&Transform, With<Player>>,
) {
    for (entity, transform) in &projectiles {
        let relative_position = transform.translation - player.translation;
        if relative_position.x.abs() > 1000.0 || relative_position.y.abs() > 1000.0 {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
