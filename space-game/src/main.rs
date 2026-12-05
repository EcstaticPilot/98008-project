use bevy::{math::EulerRot::ZXY, prelude::*};
/// space rougelite shooter with modular turret based weapons and accurate physics

#[derive(Component)]
struct Player;

#[derive(Component, Clone, Copy)]
enum TurretHardpoint {
    Left,
    Right,
    Top,
}

#[derive(Component)]
struct Ship;

#[derive(Component)]
struct Velocity(Vec3);

#[derive(Component)]
struct Thrust(f32);

#[derive(Component)]
struct FlameParticle {
    age: f32,
    lifetime: f32,
    size: Vec2,
}

#[derive(Resource)]
struct FlameAssets {
    mesh: Handle<Mesh>,
    materials: [Handle<ColorMaterial>; 3],
}

#[derive(Component)]
struct Laser;

#[derive(Component)]
struct Star;

const STAR_COUNT: u32 = 400;
const STAR_FIELD_HALF_SIZE: f32 = 2000.0;
const SHIP_EXHAUST_OFFSET: f32 = 54.0;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    asset_server: Res<AssetServer>,
) {
    commands.spawn(Camera2d);

    let star_mesh = meshes.add(Circle::new(1.0));
    let star_material = materials.add(Color::srgb(0.8, 0.9, 1.0));
    for index in 0..STAR_COUNT {
        let mut seed = index + 1;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let x = (seed % 4001) as f32 - STAR_FIELD_HALF_SIZE;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let y = (seed % 4001) as f32 - STAR_FIELD_HALF_SIZE;
        let size = 0.6 + (seed % 140) as f32 / 100.0;

        commands.spawn((
            Mesh2d(star_mesh.clone()),
            MeshMaterial2d(star_material.clone()),
            Transform::from_xyz(x, y, -1.0).with_scale(Vec3::splat(size)),
            Star,
        ));
    }

    commands.insert_resource(FlameAssets {
        mesh: meshes.add(Rectangle::new(1.0, 1.0)),
        materials: [
            materials.add(Color::srgb(1.0, 0.95, 0.65)),
            materials.add(Color::srgb(1.0, 0.55, 0.08)),
            materials.add(Color::srgb(1.0, 0.18, 0.04)),
        ],
    });

    let mut ship_sprite = Sprite::from_image(asset_server.load("ship.png"));
    ship_sprite.custom_size = Some(Vec2::new(64.0, 108.0));
    let ship_entity = commands
        .spawn((ship_sprite, Ship, Player, Velocity(Vec3::ZERO), Thrust(0.0)))
        .id();

    let mount_mesh = meshes.add(Circle::new(7.0));
    let mount_core_mesh = meshes.add(Circle::new(3.0));
    let mount_material = materials.add(Color::srgb(0.08, 0.16, 0.24));
    let mount_core_material = materials.add(Color::srgb(1.0, 0.66, 0.25));
    commands.entity(ship_entity).with_children(|parent| {
        for (position, translation) in [
            (TurretHardpoint::Left, Vec3::new(-22.38, 0.0, 1.0)),
            (TurretHardpoint::Right, Vec3::new(24.07, 0.0, 1.0)),
            (TurretHardpoint::Top, Vec3::new(0.84, 13.0, 1.0)),
        ] {
            parent
                .spawn((
                    Mesh2d(mount_mesh.clone()),
                    MeshMaterial2d(mount_material.clone()),
                    Transform::from_translation(translation),
                    position,
                ))
                .with_children(|mount| {
                    mount.spawn((
                        Mesh2d(mount_core_mesh.clone()),
                        MeshMaterial2d(mount_core_material.clone()),
                        Transform::from_xyz(0.0, 0.0, 0.1),
                    ));
                });
        }
    });
}
fn steer_ship(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut ship_transform: Single<(&Transform, &mut Velocity, &mut Thrust), With<Player>>,
) {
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

fn random_unit(state: &mut u64) -> f32 {
    if *state == 0 {
        *state = 0x9E37_79B9_7F4A_7C15;
    }
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / 16_777_216.0
}

fn emit_flames(
    mut commands: Commands,
    flame_assets: Res<FlameAssets>,
    player: Single<(&Transform, &Velocity, &Thrust), With<Player>>,
    time: Res<Time>,
    mut spawn_accumulator: Local<f32>,
    mut random_state: Local<u64>,
) {
    let thrust = player.2.0;
    *spawn_accumulator += thrust.abs() * 36.0 * time.delta_secs();
    while *spawn_accumulator >= 1.0 {
        *spawn_accumulator -= 1.0;

        let forward = player.0.rotation * Vec3::Y;
        let exhaust_direction = -forward * thrust.signum();
        let side_direction = Vec3::new(forward.y, -forward.x, 0.0);
        let random = |state: &mut u64, min: f32, max: f32| min + (max - min) * random_unit(state);
        let size = Vec2::new(
            random(&mut random_state, 2.5, 5.0),
            random(&mut random_state, 8.0, 20.0),
        );
        let lifetime = random(&mut random_state, 0.14, 0.3);
        let jitter = random(&mut random_state, -0.22, 0.22);
        let offset = random(&mut random_state, -4.0, 4.0);
        let position = player.0.translation - forward * (SHIP_EXHAUST_OFFSET * thrust.signum())
            + exhaust_direction * random(&mut random_state, 0.0, 5.0)
            + side_direction * offset;
        let velocity = player.1.0
            + exhaust_direction * random(&mut random_state, 90.0, 180.0)
            + side_direction * random(&mut random_state, -28.0, 28.0);
        let angle =
            exhaust_direction.y.atan2(exhaust_direction.x) - std::f32::consts::FRAC_PI_2 + jitter;
        let material_index = (random_unit(&mut random_state) * 3.0) as usize;

        commands.spawn((
            Mesh2d(flame_assets.mesh.clone()),
            MeshMaterial2d(flame_assets.materials[material_index].clone()),
            Transform::from_translation(position.with_z(-0.25))
                .with_rotation(Quat::from_rotation_z(angle))
                .with_scale(Vec3::new(size.x, size.y, 1.0)),
            Velocity(velocity),
            FlameParticle {
                age: 0.0,
                lifetime,
                size,
            },
        ));
    }
}

fn update_flames(
    mut commands: Commands,
    mut flames: Query<(Entity, &mut Transform, &mut FlameParticle)>,
    time: Res<Time>,
) {
    for (entity, mut transform, mut flame) in &mut flames {
        flame.age += time.delta_secs();
        if flame.age >= flame.lifetime {
            commands.entity(entity).despawn();
            continue;
        }

        let scale = 1.0 - flame.age / flame.lifetime;
        transform.scale.x = flame.size.x * scale;
        transform.scale.y = flame.size.y * scale;
    }
}

fn move_ships(mut query: Query<(&mut Transform, &Velocity)>, time: Res<Time>) {
    for (mut transform, velocity) in &mut query {
        transform.translation.x += velocity.0.x * time.delta_secs();
        transform.translation.y += velocity.0.y * time.delta_secs();
        transform.rotate_z(velocity.0.z * time.delta_secs());
    }
}

fn follow_camera(
    player: Single<&Transform, (With<Player>, Without<Camera2d>)>,
    mut camera: Single<&mut Transform, (With<Camera2d>, Without<Player>)>,
) {
    camera.translation.x = player.translation.x;
    camera.translation.y = player.translation.y;
}

fn update_starfield(
    player: Single<&Transform, (With<Player>, Without<Star>)>,
    mut stars: Query<&mut Transform, (With<Star>, Without<Player>)>,
) {
    let field_size = STAR_FIELD_HALF_SIZE * 2.0;
    for mut star in &mut stars {
        let relative_position = star.translation - player.translation;
        if relative_position.x > STAR_FIELD_HALF_SIZE {
            star.translation.x -= field_size;
        } else if relative_position.x < -STAR_FIELD_HALF_SIZE {
            star.translation.x += field_size;
        }

        if relative_position.y > STAR_FIELD_HALF_SIZE {
            star.translation.y -= field_size;
        } else if relative_position.y < -STAR_FIELD_HALF_SIZE {
            star.translation.y += field_size;
        }
    }
}

fn shoot_laser(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    ship_transform: Single<&Transform, With<Player>>,
) {
    if !keyboard_input.just_pressed(KeyCode::KeyF) {
        return;
    }

    let forward = ship_transform.rotation * Vec3::Y;
    let laser_position = ship_transform.translation + forward * 65.0;

    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(10.0, 30.0))),
        MeshMaterial2d(materials.add(Color::srgb(1.0, 0.1, 0.1))),
        Laser,
        Velocity(forward * 500.0),
        Transform::from_translation(laser_position).with_rotation(ship_transform.rotation),
    ));
}

fn remove_distant_lasers(
    mut commands: Commands,
    lasers: Query<(Entity, &Transform), With<Laser>>,
    player: Single<&Transform, With<Player>>,
) {
    for (entity, transform) in &lasers {
        let relative_position = transform.translation - player.translation;
        if relative_position.x.abs() > 1000.0 || relative_position.y.abs() > 1000.0 {
            commands.entity(entity).despawn();
        }
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
            ..default()
        }))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                steer_ship,
                emit_flames,
                shoot_laser,
                move_ships,
                update_flames,
                follow_camera,
                update_starfield,
                remove_distant_lasers,
            )
                .chain(),
        )
        .run();
}
