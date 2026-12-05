//! Shared ECS components and resources used by the game systems.

use bevy::prelude::*;

/// Marks the controllable player entity.
#[derive(Component)]
pub(crate) struct Player;

/// Weapon available to the player during a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum WeaponChoice {
    /// Fast-firing, high-velocity laser.
    #[default]
    Laser,
    /// Slow-firing homing missile.
    Missile,
}

impl WeaponChoice {
    /// Human-readable name shown in the title-screen selection.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Laser => "Laser",
            Self::Missile => "Missile",
        }
    }
}

/// Weapon selected from the title screen and used for the next run.
#[derive(Default, Resource)]
pub(crate) struct PlayerWeaponSelection(pub(crate) WeaponChoice);

/// Current health points for a combatant.
#[derive(Component)]
pub(crate) struct Health(
    /// Remaining health points.
    pub(crate) f32,
);

/// Maximum health capacity for the player, including upgrades.
#[derive(Component)]
pub(crate) struct PlayerMaxHealth(
    /// Current maximum health.
    pub(crate) f32,
);

/// Common behavior for entities that can lose health.
pub(crate) trait Damageable {
    /// Applies nonnegative damage and returns whether health reached zero.
    fn apply_damage(&mut self, amount: f32) -> bool;
}

impl Damageable for Health {
    fn apply_damage(&mut self, amount: f32) -> bool {
        self.0 = (self.0 - amount.max(0.0)).max(0.0);
        self.0 == 0.0
    }
}

/// Marker for the player HUD's health fill node.
#[derive(Component)]
pub(crate) struct PlayerHealthBarFill;

/// Root node for the bottom-right minimap.
#[derive(Component)]
pub(crate) struct MinimapRoot;

/// Associates a minimap dot with the enemy entity it represents.
#[derive(Component)]
pub(crate) struct EnemyMapDot {
    /// Enemy currently represented by this dot.
    pub(crate) enemy: Entity,
}

/// Associates a minimap dot with the crate entity it represents.
#[derive(Component)]
pub(crate) struct CrateMapDot {
    /// Crate currently represented by this dot.
    pub(crate) crate_entity: Entity,
}

/// Marks the directional indicator for the nearest minimap crate.
#[derive(Component)]
pub(crate) struct CrateMapArrow;

/// Cached minimap range and its one-second refresh timer.
#[derive(Default, Resource)]
pub(crate) struct MinimapState {
    /// Seconds accumulated since the last minimap update.
    pub(crate) elapsed: f32,
    /// World-space radius represented by the minimap.
    pub(crate) range: f32,
    /// Whether the minimap has completed its initial update.
    pub(crate) initialized: bool,
}

/// Progress and timed lifecycle state for a capturable supply crate.
#[derive(Component)]
pub(crate) struct CaptureCrate {
    /// Capture progress from zero to one.
    pub(crate) progress: f32,
    /// Seconds until another enemy arrives during capture.
    pub(crate) enemy_spawn_timer: f32,
    /// Whether the player is currently inside this crate's capture radius.
    pub(crate) is_capturing: bool,
    /// Whether this crate has finished opening.
    pub(crate) opened: bool,
    /// Seconds remaining before an opened crate is removed.
    pub(crate) cleanup_timer: f32,
}

/// Identifies the world-space percentage label attached to a crate.
#[derive(Component)]
pub(crate) struct CrateProgressLabel;

/// Marks a crate that should grant its drops after opening.
#[derive(Component)]
pub(crate) struct CrateRewardPending;

/// Top-of-screen panel shown while the player is inside a crate capture area.
#[derive(Component)]
pub(crate) struct CrateCaptureHud;

/// Percentage text displayed by the crate capture HUD panel.
#[derive(Component)]
pub(crate) struct CrateCaptureHudText;

/// Marks the left-side panel listing collected upgrades.
#[derive(Component)]
pub(crate) struct UpgradeHudText;

/// Marks enemies spawned to defend a crate while it is being captured.
#[derive(Component)]
pub(crate) struct CrateDefender;

/// Shared meshes and materials for crate capture areas and crate markers.
#[derive(Resource)]
pub(crate) struct CrateAssets {
    /// Translucent circle showing the capture radius.
    pub(crate) capture_area_mesh: Handle<Mesh>,
    /// Light-green material for the capture area.
    pub(crate) capture_area_material: Handle<ColorMaterial>,
    /// Outer mesh for the crate's central epicenter.
    pub(crate) epicenter_mesh: Handle<Mesh>,
    /// Outer material for the crate's central epicenter.
    pub(crate) epicenter_material: Handle<ColorMaterial>,
    /// Small central mesh identifying the crate itself.
    pub(crate) core_mesh: Handle<Mesh>,
    /// Gold material for the crate's central core.
    pub(crate) core_material: Handle<ColorMaterial>,
}

/// Marks one part of an enemy's hidden-until-damaged health bar.
#[derive(Component)]
pub(crate) struct EnemyHealthBar {
    /// Full health used to calculate the remaining fraction.
    pub(crate) max_health: f32,
    /// Whether this entity represents the changing foreground fill.
    pub(crate) is_fill: bool,
}

/// Timer for the brief sprite tint shown after a hit.
#[derive(Component)]
pub(crate) struct DamageFlash {
    /// Remaining time before restoring the normal sprite color.
    pub(crate) remaining: f32,
}

/// Marks the player after health reaches zero.
#[derive(Component)]
pub(crate) struct PlayerDefeated;

/// Marks gameplay entities so they can be removed between runs.
#[derive(Component)]
pub(crate) struct GameEntity;

/// Enemy movement and attack behavior state.
#[derive(Component)]
pub(crate) struct EnemyShip {
    /// Strategy chosen when the enemy is spawned.
    pub(crate) attack_style: EnemyAttackStyle,
    /// Direction used for this enemy's fly-by orbit.
    pub(crate) flyby_side: f32,
    /// Whether the enemy is currently passing the player.
    pub(crate) flyby_passing: bool,
    /// Whether this enemy has detected the player and entered combat.
    pub(crate) has_seen_player: bool,
}

/// Distinct movement and firing strategies used by enemy ships.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EnemyAttackStyle {
    /// Keep a preferred range while continuously aiming at the player.
    HoldDistance,
    /// Pursue the player with sustained forward thrust.
    Charge,
    /// Approach, pass the player, and arc away before returning.
    FlyBy,
}

/// Independently aimed enemy weapon mount.
#[derive(Component)]
pub(crate) struct EnemyTurret {
    /// Side of the hull occupied by this mount.
    pub(crate) side: f32,
    /// Seconds until this mount can fire again.
    pub(crate) fire_cooldown: f32,
}

/// Identifies which side fired a projectile.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProjectileFaction {
    /// A shot fired by the player.
    Player,
    /// A shot fired by an enemy.
    Enemy,
}

/// Player weapon mount and its permitted aiming region.
#[derive(Component, Clone, Copy)]
pub(crate) enum TurretHardpoint {
    /// Left-side player mount.
    Left,
    /// Right-side player mount.
    Right,
    /// Forward player mount.
    Top,
}

/// Marks a ship entity.
#[derive(Component)]
pub(crate) struct Ship;

/// Linear velocity in XY and angular velocity in Z.
#[derive(Component)]
pub(crate) struct Velocity(
    /// XY movement velocity and Z angular velocity.
    pub(crate) Vec3,
);

/// Signed forward/reverse engine throttle.
#[derive(Component)]
pub(crate) struct Thrust(
    /// Positive values thrust forward; negative values thrust in reverse.
    pub(crate) f32,
);

/// Per-ship state for rate-limited engine exhaust particles.
#[derive(Component)]
pub(crate) struct FlameEmitter {
    /// Distance from the ship origin to its engine exhaust.
    pub(crate) exhaust_offset: f32,
    /// Fractional particle count carried between frames.
    pub(crate) spawn_accumulator: f32,
}

/// Lifetime and size information for a thrust particle.
#[derive(Component)]
pub(crate) struct FlameParticle {
    /// Seconds since emission.
    pub(crate) age: f32,
    /// Total particle lifetime in seconds.
    pub(crate) lifetime: f32,
    /// Initial width and height.
    pub(crate) size: Vec2,
}

/// Mesh and color assets used by engine-flame rendering.
#[derive(Resource)]
pub(crate) struct FlameAssets {
    /// Shared particle rectangle.
    pub(crate) mesh: Handle<Mesh>,
    /// Color variants selected for emitted flames.
    pub(crate) materials: [Handle<ColorMaterial>; 3],
}

/// Projectile entity and its collision faction.
#[derive(Component)]
pub(crate) struct Projectile {
    /// Identifies which side fired this projectile.
    pub(crate) faction: ProjectileFaction,
    /// Health removed on impact.
    pub(crate) damage: f32,
    /// World-space origin used to enforce the configured range.
    pub(crate) origin: Vec2,
}

/// Cooldown state for the player's projectile mount.
///
/// Future weapon types can define their own components and firing systems.
#[derive(Component)]
pub(crate) struct ProjectileWeapon {
    /// Seconds until the mount can fire again.
    pub(crate) cooldown: f32,
}

/// Cooldown state for a high-rate laser mount.
#[derive(Component)]
pub(crate) struct LaserWeapon {
    /// Seconds until the mount can fire again.
    pub(crate) cooldown: f32,
}

/// Cooldown state for a homing missile launcher.
#[derive(Component)]
pub(crate) struct HomingMissileWeapon {
    /// Seconds until the launcher can fire again.
    pub(crate) cooldown: f32,
}

/// Guidance parameters for an active homing missile.
#[derive(Component)]
pub(crate) struct HomingMissile {
    /// Enemy entity acquired at launch, if the player aimed within lock range.
    pub(crate) target: Option<Entity>,
    /// Target flight speed in world units per second.
    pub(crate) speed: f32,
    /// Maximum steering rate in radians per second.
    pub(crate) turn_rate: f32,
}

/// Player projectile, laser, and homing-missile rendering assets.
#[derive(Resource)]
pub(crate) struct ProjectileAssets {
    /// Shared projectile rectangle.
    pub(crate) mesh: Handle<Mesh>,
    /// Player projectile material.
    pub(crate) material: Handle<ColorMaterial>,
    /// Thin mesh used for laser shots.
    pub(crate) laser_mesh: Handle<Mesh>,
    /// Bright material used for laser shots.
    pub(crate) laser_material: Handle<ColorMaterial>,
    /// Mesh used for homing missiles.
    pub(crate) missile_mesh: Handle<Mesh>,
    /// Material used for homing missiles.
    pub(crate) missile_material: Handle<ColorMaterial>,
}

/// Enemy sprite, turret, health-bar, and projectile rendering assets.
#[derive(Resource)]
pub(crate) struct EnemyAssets {
    /// Enemy hull texture.
    pub(crate) ship_image: Handle<Image>,
    /// Turret base mesh.
    pub(crate) turret_mesh: Handle<Mesh>,
    /// Turret barrel mesh.
    pub(crate) turret_barrel_mesh: Handle<Mesh>,
    /// Turret base material.
    pub(crate) turret_material: Handle<ColorMaterial>,
    /// Turret barrel material.
    pub(crate) turret_barrel_material: Handle<ColorMaterial>,
    /// Health bar rectangle mesh.
    pub(crate) health_bar_mesh: Handle<Mesh>,
    /// Enemy health bar background.
    pub(crate) health_bar_background: Handle<ColorMaterial>,
    /// Enemy health bar fill.
    pub(crate) health_bar_fill: Handle<ColorMaterial>,
    /// Enemy projectile mesh.
    pub(crate) projectile_mesh: Handle<Mesh>,
    /// Enemy projectile material.
    pub(crate) projectile_material: Handle<ColorMaterial>,
}

/// Star field element repositioned around the player.
#[derive(Component)]
pub(crate) struct Star;

/// Number of stars in the scrolling background.
pub(crate) const STAR_COUNT: u32 = 400;
/// Half-width and half-height of the wrapped star field.
pub(crate) const STAR_FIELD_HALF_SIZE: f32 = 2000.0;
/// Player engine offset used when emitting exhaust.
pub(crate) const SHIP_EXHAUST_OFFSET: f32 = 54.0;
/// Player's starting and maximum health.
pub(crate) const PLAYER_MAX_HEALTH: f32 = 100.0;
/// Minimap panel width and height in UI pixels.
pub(crate) const MINIMAP_SIZE: f32 = 180.0;
/// Minimum world-space radius represented by the minimap.
pub(crate) const MINIMAP_MIN_RANGE: f32 = 500.0;
/// Maximum world-space radius represented by the minimap.
pub(crate) const MINIMAP_MAX_RANGE: f32 = 2000.0;
/// Diameter of the player and enemy markers in UI pixels.
pub(crate) const MINIMAP_DOT_SIZE: f32 = 8.0;
/// Depth of an enemy health-bar background relative to its ship.
pub(crate) const ENEMY_HEALTH_BAR_BACKGROUND_Z: f32 = 2.0;
/// Depth of an enemy health-bar fill, layered ahead of its background.
pub(crate) const ENEMY_HEALTH_BAR_FILL_Z: f32 = 2.1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damageable_health_clamps_damage_and_reports_defeat() {
        let mut health = Health(25.0);

        assert!(!health.apply_damage(-10.0));
        assert_eq!(health.0, 25.0);
        assert!(!health.apply_damage(10.0));
        assert_eq!(health.0, 15.0);
        assert!(health.apply_damage(30.0));
        assert_eq!(health.0, 0.0);
    }
}
