//! Startup asset setup and gameplay world lifecycle.

use bevy::prelude::*;

use crate::components::{
    CrateAssets, CrateCaptureHud, CrateCaptureHudText, CrateMapArrow, EnemyAssets, FlameAssets,
    FlameEmitter, GameEntity, Health, HomingMissileWeapon, LaserWeapon, MINIMAP_DOT_SIZE,
    MINIMAP_SIZE, MinimapRoot, MinimapState, PLAYER_MAX_HEALTH, Player, PlayerHealthBarFill,
    PlayerMaxHealth, PlayerWeaponSelection, ProjectileAssets, SHIP_EXHAUST_OFFSET, STAR_COUNT,
    STAR_FIELD_HALF_SIZE, Ship, Star, Thrust, TurretHardpoint, UpgradeHudText, Velocity,
    WeaponChoice,
};
use crate::config::GameSession;

/// Creates the camera and rendering assets shared by gameplay systems.
pub(crate) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    asset_server: Res<AssetServer>,
) {
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scale: crate::ship::DEFAULT_CAMERA_SCALE,
            ..OrthographicProjection::default_2d()
        }),
    ));

    commands.insert_resource(FlameAssets {
        mesh: meshes.add(Rectangle::new(1.0, 1.0)),
        materials: [
            materials.add(Color::srgb(1.0, 0.95, 0.65)),
            materials.add(Color::srgb(1.0, 0.55, 0.08)),
            materials.add(Color::srgb(1.0, 0.18, 0.04)),
        ],
    });
    commands.insert_resource(ProjectileAssets {
        mesh: meshes.add(Rectangle::new(6.0, 18.0)),
        material: materials.add(Color::srgb(0.25, 0.95, 1.0)),
        laser_mesh: meshes.add(Rectangle::new(3.0, 28.0)),
        laser_material: materials.add(Color::srgb(0.65, 1.0, 1.0)),
        missile_mesh: meshes.add(Rectangle::new(10.0, 22.0)),
        missile_material: materials.add(Color::srgb(1.0, 0.52, 0.16)),
    });
    commands.insert_resource(EnemyAssets {
        ship_image: asset_server.load("enemy.png"),
        turret_mesh: meshes.add(Circle::new(6.0)),
        turret_barrel_mesh: meshes.add(Rectangle::new(15.0, 3.5)),
        turret_material: materials.add(Color::srgb(0.12, 0.2, 0.29)),
        turret_barrel_material: materials.add(Color::srgb(0.83, 0.27, 0.43)),
        health_bar_mesh: meshes.add(Rectangle::new(66.0, 6.0)),
        health_bar_background: materials.add(Color::srgb(0.12, 0.04, 0.08)),
        health_bar_fill: materials.add(Color::srgb(0.2, 0.9, 0.42)),
        projectile_mesh: meshes.add(Rectangle::new(7.0, 14.0)),
        projectile_material: materials.add(Color::srgb(1.0, 0.3, 0.48)),
    });
    commands.insert_resource(CrateAssets {
        capture_area_mesh: meshes.add(Circle::new(crate::crates::CAPTURE_RADIUS)),
        capture_area_material: materials.add(Color::srgba(0.45, 0.95, 0.55, 0.18)),
        epicenter_mesh: meshes.add(Rectangle::new(32.0, 32.0)),
        epicenter_material: materials.add(Color::srgb(0.48, 0.24, 0.08)),
        core_mesh: meshes.add(Rectangle::new(20.0, 20.0)),
        core_material: materials.add(Color::srgb(1.0, 0.72, 0.2)),
    });
}

/// Spawns the player, HUD, starfield, and player turret mounts for a new run.
pub(crate) fn spawn_game_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    asset_server: Res<AssetServer>,
    mut camera: Single<&mut Transform, With<Camera2d>>,
    weapon_selection: Res<PlayerWeaponSelection>,
) {
    commands.insert_resource(GameSession::default());
    commands.insert_resource(MinimapState::default());
    camera.translation.x = 0.0;
    camera.translation.y = 0.0;

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(24),
                top: px(24),
                width: px(280),
                height: px(22),
                padding: UiRect::all(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.05, 0.07, 0.1)),
            GameEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Node {
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.2, 0.9, 0.42)),
                PlayerHealthBarFill,
            ));
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(24),
                width: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            CrateCaptureHud,
            GameEntity,
        ))
        .with_children(|hud| {
            hud.spawn((
                Node {
                    padding: UiRect::axes(px(18), px(8)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.06, 0.04, 0.88)),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("Crate capture: 0%"),
                    TextFont {
                        font_size: FontSize::Px(22.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.65, 1.0, 0.7)),
                    CrateCaptureHudText,
                ));
            });
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(24),
                bottom: px(24),
                width: px(MINIMAP_SIZE),
                height: px(MINIMAP_SIZE),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.05, 0.09, 0.86)),
            MinimapRoot,
            GameEntity,
        ))
        .with_children(|minimap| {
            minimap.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px((MINIMAP_SIZE - MINIMAP_DOT_SIZE) * 0.5),
                    top: px((MINIMAP_SIZE - MINIMAP_DOT_SIZE) * 0.5),
                    width: px(MINIMAP_DOT_SIZE),
                    height: px(MINIMAP_DOT_SIZE),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.3, 0.9, 1.0)),
            ));
            minimap.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px((MINIMAP_SIZE - 16.0) * 0.5),
                    top: px((MINIMAP_SIZE - 16.0) * 0.5),
                    width: px(16.0),
                    height: px(16.0),
                    display: Display::None,
                    ..default()
                },
                Text::new("↑"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.82, 0.3)),
                CrateMapArrow,
            ));
        });

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(24),
            top: px(64),
            width: px(300),
            padding: UiRect::all(px(10)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.05, 0.09, 0.86)),
        Text::new("UPGRADES\nNone collected yet"),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::WHITE),
        UpgradeHudText,
        GameEntity,
    ));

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
            GameEntity,
        ));
    }

    let mut ship_sprite = Sprite::from_image(asset_server.load("ship.png"));
    ship_sprite.custom_size = Some(Vec2::new(64.0, 108.0));
    let ship_entity = commands
        .spawn((
            ship_sprite,
            Ship,
            Player,
            Health(PLAYER_MAX_HEALTH),
            PlayerMaxHealth(PLAYER_MAX_HEALTH),
            Velocity(Vec3::ZERO),
            Thrust(0.0),
            FlameEmitter {
                exhaust_offset: SHIP_EXHAUST_OFFSET,
                spawn_accumulator: 0.0,
            },
            GameEntity,
        ))
        .id();

    let mount_mesh = meshes.add(Circle::new(7.0));
    let mount_core_mesh = meshes.add(Circle::new(3.0));
    let mount_barrel_mesh = meshes.add(Rectangle::new(18.0, 4.0));
    let mount_material = materials.add(Color::srgb(0.08, 0.16, 0.24));
    let mount_core_material = materials.add(Color::srgb(1.0, 0.66, 0.25));
    let mount_barrel_material = materials.add(Color::srgb(0.36, 0.48, 0.58));
    commands.entity(ship_entity).with_children(|parent| {
        for (position, translation, angle) in [
            (
                TurretHardpoint::Left,
                Vec3::new(-22.38, 0.0, 1.0),
                std::f32::consts::PI,
            ),
            (TurretHardpoint::Right, Vec3::new(24.07, 0.0, 1.0), 0.0),
            (
                TurretHardpoint::Top,
                Vec3::new(0.84, 13.0, 1.0),
                std::f32::consts::FRAC_PI_2,
            ),
        ] {
            let mut mount = parent.spawn((
                Mesh2d(mount_mesh.clone()),
                MeshMaterial2d(mount_material.clone()),
                Transform::from_translation(translation)
                    .with_rotation(Quat::from_rotation_z(angle)),
                position,
            ));
            match weapon_selection.0 {
                WeaponChoice::Laser => {
                    mount.insert(LaserWeapon { cooldown: 0.0 });
                }
                WeaponChoice::Missile => {
                    mount.insert(HomingMissileWeapon { cooldown: 0.0 });
                }
            }
            mount.with_children(|mount| {
                mount.spawn((
                    Mesh2d(mount_core_mesh.clone()),
                    MeshMaterial2d(mount_core_material.clone()),
                    Transform::from_xyz(0.0, 0.0, 0.1),
                ));
                mount.spawn((
                    Mesh2d(mount_barrel_mesh.clone()),
                    MeshMaterial2d(mount_barrel_material.clone()),
                    Transform::from_xyz(9.0, 0.0, 0.2),
                ));
            });
        }
    });
}

/// Removes gameplay entities before a fresh run starts.
pub(crate) fn clear_game_world(mut commands: Commands, entities: Query<Entity, With<GameEntity>>) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}
