use bevy::prelude::*;

#[derive(Component)]
pub(crate) struct Player;

#[derive(Component)]
pub(crate) struct Health(pub(crate) f32);

#[derive(Component)]
pub(crate) struct PlayerHealthBarFill;

#[derive(Component)]
pub(crate) struct EnemyHealthBar {
    pub(crate) max_health: f32,
    pub(crate) is_fill: bool,
}

#[derive(Component)]
pub(crate) struct DamageFlash {
    pub(crate) remaining: f32,
}

#[derive(Component)]
pub(crate) struct PlayerDefeated;

#[derive(Component)]
pub(crate) struct GameEntity;

#[derive(Component)]
pub(crate) struct EnemyShip {
    pub(crate) attack_style: EnemyAttackStyle,
    pub(crate) flyby_side: f32,
    pub(crate) flyby_passing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EnemyAttackStyle {
    HoldDistance,
    Charge,
    FlyBy,
}

#[derive(Component)]
pub(crate) struct EnemyTurret {
    pub(crate) side: f32,
    pub(crate) fire_cooldown: f32,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProjectileFaction {
    Player,
    Enemy,
}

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
pub(crate) struct FlameEmitter {
    pub(crate) exhaust_offset: f32,
    pub(crate) spawn_accumulator: f32,
}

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
pub(crate) struct Projectile {
    pub(crate) faction: ProjectileFaction,
    pub(crate) damage: f32,
}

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

#[derive(Resource)]
pub(crate) struct EnemyAssets {
    pub(crate) ship_image: Handle<Image>,
    pub(crate) turret_mesh: Handle<Mesh>,
    pub(crate) turret_barrel_mesh: Handle<Mesh>,
    pub(crate) turret_material: Handle<ColorMaterial>,
    pub(crate) turret_barrel_material: Handle<ColorMaterial>,
    pub(crate) health_bar_mesh: Handle<Mesh>,
    pub(crate) health_bar_background: Handle<ColorMaterial>,
    pub(crate) health_bar_fill: Handle<ColorMaterial>,
    pub(crate) projectile_mesh: Handle<Mesh>,
    pub(crate) projectile_material: Handle<ColorMaterial>,
}

#[derive(Component)]
pub(crate) struct Star;

pub(crate) const STAR_COUNT: u32 = 400;
pub(crate) const STAR_FIELD_HALF_SIZE: f32 = 2000.0;
pub(crate) const SHIP_EXHAUST_OFFSET: f32 = 54.0;
pub(crate) const PLAYER_MAX_HEALTH: f32 = 100.0;
