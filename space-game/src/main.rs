use bevy::{
    asset::RenderAssetUsages, color::palettes::basic::PURPLE, math::EulerRot::ZXY, prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
/// space rougelite shooter with modular turret based weapons and accurate physics

#[derive(Component)]
struct Player;

#[derive(Component, Clone, Copy)]
struct TurretHardpoint(TurretPosition);

#[derive(Clone, Copy)]
enum TurretPosition {
    Left,
    Right,
    Top,
}

#[derive(Component)]
struct Ship;

#[derive(Component)]
struct Velocity(Vec3);

#[derive(Component)]
struct Laser;

#[derive(Component)]
struct Star;

const STAR_COUNT: u32 = 400;
const STAR_FIELD_HALF_SIZE: f32 = 2000.0;
const SHIP_SPRITE_WIDTH: usize = 64;
const SHIP_SPRITE_HEIGHT: usize = 96;

fn create_ship_sprite() -> Image {
    let mut pixels = vec![0; SHIP_SPRITE_WIDTH * SHIP_SPRITE_HEIGHT * 4];

    for y in 0..SHIP_SPRITE_HEIGHT {
        let body_width = match y {
            0..=19 => 3.0 + y as f32 * 0.48,
            20..=71 => 12.0,
            72..=83 => 12.0 - (y - 72) as f32 * 0.65,
            84..=86 => 4.0,
            _ => 0.0,
        };
        let wing_width = match y {
            36..=48 => 12.0 + (y - 36) as f32 * 1.2,
            49..=63 => 26.0 - (y - 49) as f32 * 0.85,
            _ => 0.0,
        };
        let half_width = body_width.max(wing_width);

        for x in 0..SHIP_SPRITE_WIDTH {
            let center_offset = (x as f32 - 31.5).abs();
            if center_offset > half_width {
                continue;
            }

            let cockpit = (center_offset / 4.0).powi(2) + ((y as f32 - 26.0) / 8.0).powi(2) <= 1.0;
            let wing_accent = (42..=45).contains(&y) && (17.0..=22.0).contains(&center_offset);
            let outline = center_offset >= half_width - 1.5;
            let color = if outline {
                [15, 31, 52, 255]
            } else if cockpit {
                [89, 226, 239, 255]
            } else if wing_accent {
                [255, 190, 91, 255]
            } else if center_offset <= 1.5 {
                [161, 231, 245, 255]
            } else {
                [71, 133, 177, 255]
            };

            let pixel = (y * SHIP_SPRITE_WIDTH + x) * 4;
            pixels[pixel..pixel + 4].copy_from_slice(&color);
        }
    }

    Image::new(
        Extent3d {
            width: SHIP_SPRITE_WIDTH as u32,
            height: SHIP_SPRITE_HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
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

    let ship_entity = commands
        .spawn((
            Sprite::from_image(images.add(create_ship_sprite())),
            Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::splat(1.5)),
            MeshMaterial2d(materials.add(Color::from(PURPLE))),
            // The sprite supplies the ship's color; keep the material component off the sprite.
            Ship,
            Player,
            Velocity(Vec3::ZERO),
        ))
        .id();

    let mount_mesh = meshes.add(Circle::new(7.0));
    let mount_core_mesh = meshes.add(Circle::new(3.0));
    let mount_material = materials.add(Color::srgb(0.08, 0.16, 0.24));
    let mount_core_material = materials.add(Color::srgb(1.0, 0.66, 0.25));
    commands.entity(ship_entity).with_children(|parent| {
        for (position, translation) in [
            (TurretPosition::Left, Vec3::new(-22.0, -8.0, 1.0)),
            (TurretPosition::Right, Vec3::new(22.0, -8.0, 1.0)),
            (TurretPosition::Top, Vec3::new(0.0, 25.0, 1.0)),
        ] {
            parent
                .spawn((
                    Mesh2d(mount_mesh.clone()),
                    MeshMaterial2d(mount_material.clone()),
                    Transform::from_translation(translation),
                    TurretHardpoint(position),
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
    mut ship_transform: Single<(&Transform, &mut Velocity), With<Player>>,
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
        .add_plugins(DefaultPlugins)
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                steer_ship,
                shoot_laser,
                move_ships,
                follow_camera,
                update_starfield,
                remove_distant_lasers,
            )
                .chain(),
        )
        .run();
}
