//! Crate reward rolls, persistent upgrade effects, and the upgrade HUD.

use std::hash::BuildHasher;

use bevy::prelude::*;

use crate::components::{
    CrateRewardPending, Health, PLAYER_MAX_HEALTH, Player, PlayerMaxHealth, UpgradeHudText,
};

const UPGRADES_PER_CRATE: usize = 2;

/// Upgradeable player statistics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UpgradeKind {
    FireRate,
    ProjectileSpeed,
    Health,
    Acceleration,
}

impl UpgradeKind {
    fn label(self) -> &'static str {
        match self {
            Self::FireRate => "Fire Rate",
            Self::ProjectileSpeed => "Projectile Speed",
            Self::Health => "Health",
            Self::Acceleration => "Acceleration",
        }
    }
}

/// Rarity determines both the roll weight and the percentage bonus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UpgradeTier {
    Common,
    Uncommon,
    Epic,
    Legendary,
}

impl UpgradeTier {
    fn label(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Uncommon => "Uncommon",
            Self::Epic => "Epic",
            Self::Legendary => "Legendary",
        }
    }

    fn bonus(self) -> f32 {
        match self {
            Self::Common => 0.05,
            Self::Uncommon => 0.10,
            Self::Epic => 0.20,
            Self::Legendary => 0.35,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct UpgradeDrop {
    kind: UpgradeKind,
    tier: UpgradeTier,
}

/// A collected stack of upgrades with the same type and rarity.
#[derive(Debug)]
struct UpgradeStack {
    kind: UpgradeKind,
    tier: UpgradeTier,
    count: u32,
    total_bonus: f32,
}

/// All upgrade stacks collected during the current run.
#[derive(Default, Resource)]
pub(crate) struct UpgradeInventory {
    stacks: Vec<UpgradeStack>,
}

impl UpgradeInventory {
    fn record(&mut self, drop: UpgradeDrop) {
        let stack = self
            .stacks
            .iter_mut()
            .find(|stack| stack.kind == drop.kind && stack.tier == drop.tier);
        if let Some(stack) = stack {
            stack.count += 1;
            stack.total_bonus += drop.tier.bonus();
        } else {
            self.stacks.push(UpgradeStack {
                kind: drop.kind,
                tier: drop.tier,
                count: 1,
                total_bonus: drop.tier.bonus(),
            });
        }
    }

    fn hud_text(&self) -> String {
        let mut text = String::from("UPGRADES");
        if self.stacks.is_empty() {
            text.push_str("\nNone collected yet");
            return text;
        }

        for stack in &self.stacks {
            text.push_str(&format!(
                "\n{} {} +{:.0}% (x{})",
                stack.tier.label(),
                stack.kind.label(),
                stack.total_bonus * 100.0,
                stack.count
            ));
        }
        text
    }
}

/// Aggregate additive percentage bonuses for the current player.
#[derive(Default, Resource)]
pub(crate) struct PlayerUpgradeEffects {
    /// Bonus shots per second as a fraction of base rate.
    pub(crate) fire_rate_bonus: f32,
    /// Bonus projectile speed as a fraction of base speed.
    pub(crate) projectile_speed_bonus: f32,
    /// Bonus maximum health as a fraction of base health.
    pub(crate) health_bonus: f32,
    /// Bonus thrust acceleration as a fraction of base acceleration.
    pub(crate) acceleration_bonus: f32,
}

/// Clears all collected bonuses before starting a new run.
pub(crate) fn reset_upgrades(
    mut inventory: ResMut<UpgradeInventory>,
    mut effects: ResMut<PlayerUpgradeEffects>,
) {
    *inventory = UpgradeInventory::default();
    *effects = PlayerUpgradeEffects::default();
}

/// Grants exactly two randomized upgrades for each newly opened crate.
pub(crate) fn award_crate_upgrades(
    mut commands: Commands,
    mut pending_crates: Query<Entity, With<CrateRewardPending>>,
    mut inventory: ResMut<UpgradeInventory>,
    mut effects: ResMut<PlayerUpgradeEffects>,
    mut player: Single<(&mut Health, &mut PlayerMaxHealth), With<Player>>,
    mut random_state: Local<u64>,
) {
    let (health, max_health) = &mut *player;
    for crate_entity in &mut pending_crates {
        commands.entity(crate_entity).remove::<CrateRewardPending>();
        for _ in 0..UPGRADES_PER_CRATE {
            let drop = roll_upgrade(&mut random_state);
            apply_upgrade(drop, &mut inventory, &mut effects, health, max_health);
        }
    }
}

/// Refreshes the left-side list of collected upgrades.
pub(crate) fn update_upgrade_hud(
    inventory: Res<UpgradeInventory>,
    mut labels: Query<&mut Text, With<UpgradeHudText>>,
) {
    if !inventory.is_changed() {
        return;
    }
    let text = inventory.hud_text();
    for mut label in &mut labels {
        label.0.clone_from(&text);
    }
}

fn roll_upgrade(state: &mut u64) -> UpgradeDrop {
    let kind = match (random_unit(state) * 4.0) as u8 {
        0 => UpgradeKind::FireRate,
        1 => UpgradeKind::ProjectileSpeed,
        2 => UpgradeKind::Health,
        _ => UpgradeKind::Acceleration,
    };
    UpgradeDrop {
        kind,
        tier: tier_for_roll(random_unit(state)),
    }
}

fn tier_for_roll(value: f32) -> UpgradeTier {
    if value < 0.60 {
        UpgradeTier::Common
    } else if value < 0.85 {
        UpgradeTier::Uncommon
    } else if value < 0.97 {
        UpgradeTier::Epic
    } else {
        UpgradeTier::Legendary
    }
}

fn random_unit(state: &mut u64) -> f32 {
    if *state == 0 {
        *state = std::collections::hash_map::RandomState::new()
            .hash_one("crate-upgrade-rng")
            .max(1);
    }
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / 16_777_216.0
}

fn apply_upgrade(
    drop: UpgradeDrop,
    inventory: &mut UpgradeInventory,
    effects: &mut PlayerUpgradeEffects,
    health: &mut Health,
    max_health: &mut PlayerMaxHealth,
) {
    let bonus = drop.tier.bonus();
    inventory.record(drop);
    match drop.kind {
        UpgradeKind::FireRate => effects.fire_rate_bonus += bonus,
        UpgradeKind::ProjectileSpeed => effects.projectile_speed_bonus += bonus,
        UpgradeKind::Health => {
            effects.health_bonus += bonus;
            let new_max_health = PLAYER_MAX_HEALTH * (1.0 + effects.health_bonus);
            health.0 = (health.0 + new_max_health - max_health.0).min(new_max_health);
            max_health.0 = new_max_health;
        }
        UpgradeKind::Acceleration => effects.acceleration_bonus += bonus,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rarity_rolls_have_decreasing_probability_bands() {
        assert_eq!(tier_for_roll(0.0), UpgradeTier::Common);
        assert_eq!(tier_for_roll(0.5999), UpgradeTier::Common);
        assert_eq!(tier_for_roll(0.60), UpgradeTier::Uncommon);
        assert_eq!(tier_for_roll(0.85), UpgradeTier::Epic);
        assert_eq!(tier_for_roll(0.97), UpgradeTier::Legendary);
    }

    #[test]
    fn duplicate_upgrades_stack_their_percentage_and_health_increases_current_health() {
        let mut inventory = UpgradeInventory::default();
        let mut effects = PlayerUpgradeEffects::default();
        let mut health = Health(70.0);
        let mut max_health = PlayerMaxHealth(PLAYER_MAX_HEALTH);
        let health_drop = UpgradeDrop {
            kind: UpgradeKind::Health,
            tier: UpgradeTier::Uncommon,
        };

        apply_upgrade(
            health_drop,
            &mut inventory,
            &mut effects,
            &mut health,
            &mut max_health,
        );
        apply_upgrade(
            health_drop,
            &mut inventory,
            &mut effects,
            &mut health,
            &mut max_health,
        );

        assert_eq!(effects.health_bonus, 0.20);
        assert!((max_health.0 - 120.0).abs() < 1e-4);
        assert!((health.0 - 90.0).abs() < 1e-4);
        assert_eq!(inventory.stacks.len(), 1);
        assert_eq!(inventory.stacks[0].count, 2);
        assert!((inventory.stacks[0].total_bonus - 0.20).abs() < f32::EPSILON);
        assert!(inventory.hud_text().contains("Uncommon Health +20% (x2)"));
    }

    #[test]
    fn each_pending_crate_is_removed_after_granting_two_upgrades() {
        let mut app = App::new();
        app.init_resource::<UpgradeInventory>();
        app.init_resource::<PlayerUpgradeEffects>();
        app.add_systems(Update, award_crate_upgrades);
        let crate_entity = app.world_mut().spawn(CrateRewardPending).id();
        app.world_mut().spawn((
            Player,
            Health(PLAYER_MAX_HEALTH),
            PlayerMaxHealth(PLAYER_MAX_HEALTH),
        ));

        app.update();

        let inventory = app.world().resource::<UpgradeInventory>();
        assert_eq!(
            inventory
                .stacks
                .iter()
                .map(|stack| stack.count)
                .sum::<u32>(),
            UPGRADES_PER_CRATE as u32
        );
        assert!(
            app.world()
                .get::<CrateRewardPending>(crate_entity)
                .is_none()
        );
    }

    #[test]
    fn upgrade_hud_lists_collected_stacks() {
        let mut inventory = UpgradeInventory::default();
        let drop = UpgradeDrop {
            kind: UpgradeKind::FireRate,
            tier: UpgradeTier::Epic,
        };
        inventory.record(drop);
        inventory.record(drop);

        let mut app = App::new();
        app.insert_resource(inventory);
        app.add_systems(Update, update_upgrade_hud);
        let label = app
            .world_mut()
            .spawn((Text::new("UPGRADES"), UpgradeHudText))
            .id();

        app.update();

        assert_eq!(
            app.world().get::<Text>(label).unwrap().0,
            "UPGRADES\nEpic Fire Rate +40% (x2)"
        );
    }
}
