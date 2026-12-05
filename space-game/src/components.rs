use bevy::prelude::*;

#[derive(Component)]
pub(crate) struct Player;

#[derive(Component, Clone, Copy)]
pub(crate) enum TurretHardpoint {
    Left,
    Right,
    Top,
}

#[derive(Component)]
pub(crate) struct Ship;

#[derive(Component)]
pub(crate) struct Velocity(pub(crate) Vec3);

#[derive(Component)]
pub(crate) struct Thrust(pub(crate) f32);

#[derive(Component)]
pub(crate) struct FlameParticle {
    pub(crate) age: f32,
    pub(crate) lifetime: f32,
    pub(crate) size: Vec2,
}

#[derive(Resource)]
pub(crate) struct FlameAssets {
    pub(crate) mesh: Handle<Mesh>,
    pub(crate) materials: [Handle<ColorMaterial>; 3],
}

#[derive(Component)]
pub(crate) struct Projectile;

// Future weapon types can use their own components and firing systems; only projectiles are implemented for now.
#[derive(Component)]
pub(crate) struct ProjectileWeapon {
    pub(crate) cooldown: f32,
}

#[derive(Resource)]
pub(crate) struct ProjectileAssets {
    pub(crate) mesh: Handle<Mesh>,
    pub(crate) material: Handle<ColorMaterial>,
}

#[derive(Component)]
pub(crate) struct Star;

pub(crate) const STAR_COUNT: u32 = 400;
pub(crate) const STAR_FIELD_HALF_SIZE: f32 = 2000.0;
pub(crate) const SHIP_EXHAUST_OFFSET: f32 = 54.0;
