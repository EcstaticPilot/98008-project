use bevy::{math::EulerRot::ZXY, prelude::*};

use crate::components::{Player, PlayerDefeated, Thrust, Velocity};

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
    ship_transform.1.0.y += direction_x * (ship_transform.0.rotation.to_euler(ZXY).0).cos();
    ship_transform.1.0.x += direction_x * -(ship_transform.0.rotation.to_euler(ZXY).0).sin();
    ship_transform.1.0.z += direction_y;
}

pub(crate) fn move_ships(mut query: Query<(&mut Transform, &Velocity)>, time: Res<Time>) {
    for (mut transform, velocity) in &mut query {
        transform.translation.x += velocity.0.x * time.delta_secs();
        transform.translation.y += velocity.0.y * time.delta_secs();
        transform.rotate_z(velocity.0.z * time.delta_secs());
    }
}

pub(crate) fn follow_camera(
    player: Single<&Transform, (With<Player>, Without<Camera2d>)>,
    mut camera: Single<&mut Transform, (With<Camera2d>, Without<Player>)>,
) {
    camera.translation.x = player.translation.x;
    camera.translation.y = player.translation.y;
}
