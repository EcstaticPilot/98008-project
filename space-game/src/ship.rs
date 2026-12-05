//! Player movement, camera behavior, and ship simulation.

use bevy::{math::EulerRot::ZXY, prelude::*};

use crate::components::{Player, PlayerDefeated, Thrust, Velocity};
use crate::upgrades::PlayerUpgradeEffects;

const CAMERA_FOLLOW_RATE: f32 = 6.0;
/// Scale applied to the default 2D camera projection.
pub(crate) const DEFAULT_CAMERA_SCALE: f32 = 2.5;
const MAX_SPEED_ZOOM_OUT: f32 = 0.4;
const SPEED_FOR_MAX_ZOOM_OUT: f32 = 450.0;

/// Applies the player's thrust and turn controls to ship velocity.
pub(crate) fn steer_ship(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut ship_transform: Single<
        (
            &Transform,
            &mut Velocity,
            &mut Thrust,
            Option<&PlayerDefeated>,
        ),
        With<Player>,
    >,
    upgrades: Res<PlayerUpgradeEffects>,
) {
    if ship_transform.3.is_some() {
        return;
    }

    let mut direction_x = 0.0;
    let mut direction_y = 0.0;
    if keyboard_input.pressed(KeyCode::KeyW) {
        direction_x += 5.0;
    }
    if keyboard_input.pressed(KeyCode::KeyS) {
        direction_x -= 2.5;
    }
    if keyboard_input.pressed(KeyCode::KeyA) {
        direction_y += 0.1;
    }
    if keyboard_input.pressed(KeyCode::KeyD) {
        direction_y -= 0.1;
    }
    ship_transform.2.0 = direction_x / 5.0;
    if keyboard_input.pressed(KeyCode::Space) {
        let clamped_velocity = ship_transform
            .1
            .0
            //.clamp(vec3(-5.0, -5.0, -0.1), vec3(5.0, 5.0, 0.1));
            .clamp(vec3(0.0, 0.0, -0.1), vec3(0.0, 0.0, 0.1));
        ship_transform.1.0 -= clamped_velocity;
    }
    let acceleration = direction_x * (1.0 + upgrades.acceleration_bonus);
    ship_transform.1.0.y += acceleration * (ship_transform.0.rotation.to_euler(ZXY).0).cos();
    ship_transform.1.0.x += acceleration * -(ship_transform.0.rotation.to_euler(ZXY).0).sin();
    ship_transform.1.0.z += direction_y;
}

/// Integrates position and rotation for all moving entities.
pub(crate) fn move_ships(mut query: Query<(&mut Transform, &Velocity)>, time: Res<Time>) {
    for (mut transform, velocity) in &mut query {
        transform.translation.x += velocity.0.x * time.delta_secs();
        transform.translation.y += velocity.0.y * time.delta_secs();
        transform.rotate_z(velocity.0.z * time.delta_secs());
    }
}

/// Smoothly follows the player and zooms out slightly at higher speeds.
#[allow(clippy::type_complexity)]
pub(crate) fn follow_camera(
    player: Single<(&Transform, &Velocity), (With<Player>, Without<Camera2d>)>,
    mut camera: Single<(&mut Transform, &mut Projection), (With<Camera2d>, Without<Player>)>,
    time: Res<Time>,
) {
    let blend = 1.0 - (-CAMERA_FOLLOW_RATE * time.delta_secs()).exp();
    camera.0.translation.x += (player.0.translation.x - camera.0.translation.x) * blend;
    camera.0.translation.y += (player.0.translation.y - camera.0.translation.y) * blend;

    let speed = player.1.0.truncate().length();
    let target_scale = camera_scale_for_speed(speed);
    if let Projection::Orthographic(projection) = &mut *camera.1 {
        projection.scale += (target_scale - projection.scale) * blend;
    }
}

/// Maps player speed to a bounded orthographic camera scale.
fn camera_scale_for_speed(speed: f32) -> f32 {
    DEFAULT_CAMERA_SCALE
        + speed.min(SPEED_FOR_MAX_ZOOM_OUT) / SPEED_FOR_MAX_ZOOM_OUT * MAX_SPEED_ZOOM_OUT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_zoom_increases_with_speed_and_is_capped() {
        let scale_at_rest = camera_scale_for_speed(0.0);
        let scale_at_speed = camera_scale_for_speed(SPEED_FOR_MAX_ZOOM_OUT * 0.5);
        let scale_at_max_speed = camera_scale_for_speed(SPEED_FOR_MAX_ZOOM_OUT);
        let scale_above_max_speed = camera_scale_for_speed(SPEED_FOR_MAX_ZOOM_OUT * 2.0);

        assert_eq!(scale_at_rest, 2.5);
        assert_eq!(scale_at_max_speed, 2.9);
        assert!(scale_at_rest < scale_at_speed);
        assert!(scale_at_speed < scale_at_max_speed);
        assert_eq!(scale_at_max_speed, scale_above_max_speed);
    }
}
