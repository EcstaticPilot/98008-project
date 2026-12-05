//! Transient effects, health bars, and scrolling background visuals.

use bevy::prelude::*;

use crate::components::{
    CaptureCrate, CrateMapArrow, CrateMapDot, DamageFlash, ENEMY_HEALTH_BAR_FILL_Z, EnemyHealthBar,
    EnemyMapDot, EnemyShip, FlameAssets, FlameEmitter, FlameParticle, GameEntity, Health,
    MINIMAP_DOT_SIZE, MINIMAP_MAX_RANGE, MINIMAP_MIN_RANGE, MINIMAP_SIZE, MinimapRoot,
    MinimapState, Player, PlayerHealthBarFill, PlayerMaxHealth, STAR_FIELD_HALF_SIZE, Star, Thrust,
    Velocity,
};

const ENEMY_HEALTH_BAR_WIDTH: f32 = 66.0;
const DAMAGE_FLASH_COLOR: Color = Color::srgb(1.0, 0.22, 0.2);
const MINIMAP_RANGE_PADDING: f32 = 1.15;

/// Returns a deterministic pseudo-random value in the half-open interval [0, 1).
fn random_unit(state: &mut u64) -> f32 {
    if *state == 0 {
        *state = 0x9E37_79B9_7F4A_7C15;
    }
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / 16_777_216.0
}

/// Emits thrust-scaled exhaust particles for the player and enemies.
pub(crate) fn emit_flames(
    mut commands: Commands,
    flame_assets: Res<FlameAssets>,
    mut ships: Query<(&Transform, &Velocity, &Thrust, &mut FlameEmitter)>,
    time: Res<Time>,
    mut random_state: Local<u64>,
) {
    for (transform, velocity, ship_thrust, mut emitter) in &mut ships {
        let thrust = ship_thrust.0;
        emitter.spawn_accumulator += thrust.abs() * 36.0 * time.delta_secs();
        while emitter.spawn_accumulator >= 1.0 {
            emitter.spawn_accumulator -= 1.0;

            let forward = transform.rotation * Vec3::Y;
            let exhaust_direction = -forward * thrust.signum();
            let side_direction = Vec3::new(forward.y, -forward.x, 0.0);
            let random =
                |state: &mut u64, min: f32, max: f32| min + (max - min) * random_unit(state);
            let size = Vec2::new(
                random(&mut random_state, 2.5, 5.0),
                random(&mut random_state, 8.0, 20.0),
            );
            let lifetime = random(&mut random_state, 0.14, 0.3);
            let jitter = random(&mut random_state, -0.22, 0.22);
            let offset = random(&mut random_state, -4.0, 4.0);
            let position = transform.translation
                - forward * (emitter.exhaust_offset * thrust.signum())
                + exhaust_direction * random(&mut random_state, 0.0, 5.0)
                + side_direction * offset;
            let particle_velocity = velocity.0
                + exhaust_direction * random(&mut random_state, 90.0, 180.0)
                + side_direction * random(&mut random_state, -28.0, 28.0);
            let angle = exhaust_direction.y.atan2(exhaust_direction.x)
                - std::f32::consts::FRAC_PI_2
                + jitter;
            let material_index = (random_unit(&mut random_state) * 3.0) as usize;

            commands.spawn((
                Mesh2d(flame_assets.mesh.clone()),
                MeshMaterial2d(flame_assets.materials[material_index].clone()),
                Transform::from_translation(position.with_z(-0.25))
                    .with_rotation(Quat::from_rotation_z(angle))
                    .with_scale(Vec3::new(size.x, size.y, 1.0)),
                Velocity(particle_velocity),
                GameEntity,
                FlameParticle {
                    age: 0.0,
                    lifetime,
                    size,
                },
            ));
        }
    }
}

/// Ages, shrinks, and removes expired exhaust particles.
pub(crate) fn update_flames(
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

/// Wraps stars around the player to create an endless scrolling field.
pub(crate) fn update_starfield(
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

/// Updates the player HUD and damaged enemy health bars.
#[allow(clippy::type_complexity)]
pub(crate) fn update_health_bars(
    player: Single<(&Health, &PlayerMaxHealth), With<Player>>,
    mut player_bar: Single<(&mut Node, &mut BackgroundColor), With<PlayerHealthBarFill>>,
    enemies: Query<(&Transform, &Health), (With<EnemyShip>, Without<EnemyHealthBar>)>,
    mut enemy_bars: Query<
        (&ChildOf, &mut Transform, &mut Visibility, &EnemyHealthBar),
        (With<EnemyHealthBar>, Without<EnemyShip>),
    >,
) {
    let player_ratio = health_fraction(player.0.0, player.1.0);
    player_bar.0.width = percent(player_ratio * 100.0);
    player_bar.1.0 = health_color(player_ratio);

    for (parent, mut bar_transform, mut visibility, bar) in &mut enemy_bars {
        let Ok((ship_transform, health)) = enemies.get(parent.0) else {
            continue;
        };
        let ratio = health_fraction(health.0, bar.max_health);
        *visibility = if ratio < 1.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        bar_transform.rotation = ship_transform.rotation.inverse();
        if bar.is_fill {
            bar_transform.scale.x = ratio;
            bar_transform.translation = enemy_health_fill_position(ship_transform.rotation, ratio);
        }
    }
}

fn enemy_health_fill_position(ship_rotation: Quat, ratio: f32) -> Vec3 {
    let left_alignment = Vec3::new(-ENEMY_HEALTH_BAR_WIDTH * (1.0 - ratio) * 0.5, 0.0, 0.0);
    Vec3::new(0.0, 66.0, ENEMY_HEALTH_BAR_FILL_Z) + ship_rotation.inverse() * left_alignment
}

/// Refreshes minimap range and enemy markers once per second, culling distant ships.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn update_minimap(
    mut commands: Commands,
    time: Res<Time>,
    player: Single<&Transform, With<Player>>,
    enemies: Query<(Entity, &Transform), With<EnemyShip>>,
    crates: Query<(Entity, &Transform), With<CaptureCrate>>,
    mut enemy_dots: Query<
        (Entity, &EnemyMapDot, &mut Node),
        (
            With<EnemyMapDot>,
            Without<CrateMapDot>,
            Without<CrateMapArrow>,
        ),
    >,
    mut crate_dots: Query<
        (Entity, &CrateMapDot, &mut Node),
        (
            With<CrateMapDot>,
            Without<EnemyMapDot>,
            Without<CrateMapArrow>,
        ),
    >,
    mut crate_arrows: Query<
        (&mut Node, &mut Text),
        (
            With<CrateMapArrow>,
            Without<EnemyMapDot>,
            Without<CrateMapDot>,
        ),
    >,
    minimap: Single<Entity, With<MinimapRoot>>,
    mut state: ResMut<MinimapState>,
) {
    if !minimap_update_due(&mut state, time.delta_secs()) {
        return;
    }

    let player_position = player.translation.truncate();
    let enemy_positions: Vec<_> = enemies
        .iter()
        .map(|(entity, transform)| (entity, transform.translation.truncate()))
        .collect();
    let crate_positions: Vec<_> = crates
        .iter()
        .map(|(entity, transform)| (entity, transform.translation.truncate()))
        .collect();
    let farthest_enemy = enemy_positions
        .iter()
        .map(|(_, position)| position.distance(player_position))
        .fold(0.0_f32, f32::max);
    let farthest_crate = crate_positions
        .iter()
        .map(|(_, position)| position.distance(player_position))
        .fold(0.0_f32, f32::max);
    state.range = minimap_range(farthest_enemy.max(farthest_crate));
    for (enemy, position) in &enemy_positions {
        if enemy_is_too_far(position.distance(player_position), state.range) {
            commands.entity(*enemy).despawn();
        }
    }

    let mut tracked_enemies = Vec::new();
    for (dot_entity, dot, mut node) in &mut enemy_dots {
        let Some((_, position)) = enemy_positions
            .iter()
            .find(|(enemy, _)| *enemy == dot.enemy)
        else {
            commands.entity(dot_entity).despawn();
            continue;
        };
        let relative_position = *position - player_position;
        if relative_position.length() > state.range {
            commands.entity(dot_entity).despawn();
            continue;
        }

        let dot_position = minimap_dot_position(relative_position, state.range);
        node.left = px(dot_position.x);
        node.top = px(dot_position.y);
        tracked_enemies.push(dot.enemy);
    }

    for (enemy, position) in enemy_positions {
        let relative_position = position - player_position;
        if relative_position.length() > state.range || tracked_enemies.contains(&enemy) {
            continue;
        }

        let dot_position = minimap_dot_position(relative_position, state.range);
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(dot_position.x),
                top: px(dot_position.y),
                width: px(MINIMAP_DOT_SIZE),
                height: px(MINIMAP_DOT_SIZE),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgb(1.0, 0.16, 0.2)),
            EnemyMapDot { enemy },
            ChildOf(*minimap),
        ));
    }

    let mut tracked_crates = Vec::new();
    for (dot_entity, dot, mut node) in &mut crate_dots {
        let Some((_, position)) = crate_positions
            .iter()
            .find(|(crate_entity, _)| *crate_entity == dot.crate_entity)
        else {
            commands.entity(dot_entity).despawn();
            continue;
        };
        let relative_position = *position - player_position;
        let dot_position = minimap_dot_position_clamped(relative_position, state.range);
        node.left = px(dot_position.x);
        node.top = px(dot_position.y);
        tracked_crates.push(dot.crate_entity);
    }

    for (crate_entity, position) in &crate_positions {
        if tracked_crates.contains(crate_entity) {
            continue;
        }

        let dot_position = minimap_dot_position_clamped(*position - player_position, state.range);
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(dot_position.x),
                top: px(dot_position.y),
                width: px(MINIMAP_DOT_SIZE),
                height: px(MINIMAP_DOT_SIZE),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgb(1.0, 0.78, 0.2)),
            CrateMapDot {
                crate_entity: *crate_entity,
            },
            GameEntity,
            ChildOf(*minimap),
        ));
    }

    let nearest_crate = crate_positions.iter().min_by(|(_, left), (_, right)| {
        left.distance_squared(player_position)
            .total_cmp(&right.distance_squared(player_position))
    });
    for (mut node, mut text) in &mut crate_arrows {
        if let Some((_, position)) = nearest_crate {
            let relative_position = *position - player_position;
            let (arrow_position, glyph) = minimap_arrow_position(relative_position, state.range);
            node.display = Display::Flex;
            node.left = px(arrow_position.x);
            node.top = px(arrow_position.y);
            if text.0 != glyph {
                text.0 = glyph.to_owned();
            }
        } else {
            node.display = Display::None;
        }
    }
}

/// Chooses a bounded minimap radius with padding around the farthest enemy.
fn minimap_range(farthest_enemy: f32) -> f32 {
    (farthest_enemy * MINIMAP_RANGE_PADDING).clamp(MINIMAP_MIN_RANGE, MINIMAP_MAX_RANGE)
}

/// Advances the update timer and reports whether a minimap refresh is due.
fn minimap_update_due(state: &mut MinimapState, delta_seconds: f32) -> bool {
    state.elapsed += delta_seconds;
    if state.initialized && state.elapsed < 1.0 {
        return false;
    }
    if state.initialized {
        state.elapsed = (state.elapsed - 1.0).rem_euclid(1.0);
    } else {
        state.elapsed = 0.0;
        state.initialized = true;
    }
    true
}

/// Returns whether an enemy is more than twice the current minimap radius away.
fn enemy_is_too_far(distance: f32, range: f32) -> bool {
    distance > range * 2.0
}

/// Converts a world-space offset to a top-left UI position inside the minimap.
fn minimap_dot_position(relative_position: Vec2, range: f32) -> Vec2 {
    let center = MINIMAP_SIZE * 0.5;
    let edge = (MINIMAP_SIZE - MINIMAP_DOT_SIZE) * 0.5;
    Vec2::new(
        center + relative_position.x / range * edge - MINIMAP_DOT_SIZE * 0.5,
        center - relative_position.y / range * edge - MINIMAP_DOT_SIZE * 0.5,
    )
}

/// Keeps crate markers within the minimap even when a crate is beyond its radius.
fn minimap_dot_position_clamped(relative_position: Vec2, range: f32) -> Vec2 {
    minimap_dot_position(relative_position.clamp_length_max(range), range)
}

/// Places a small directional arrow beside the nearest crate's minimap marker.
fn minimap_arrow_position(relative_position: Vec2, range: f32) -> (Vec2, &'static str) {
    let marker = minimap_dot_position_clamped(relative_position, range)
        + Vec2::splat(MINIMAP_DOT_SIZE * 0.5);
    let screen_direction = Vec2::new(relative_position.x, -relative_position.y).normalize_or_zero();
    let arrow_center =
        (marker - screen_direction * 12.0).clamp(Vec2::splat(8.0), Vec2::splat(MINIMAP_SIZE - 8.0));
    let angle = screen_direction.y.atan2(screen_direction.x);
    let direction_index = ((angle / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8);
    let glyph = match direction_index {
        0 => "→",
        1 => "↘",
        2 => "↓",
        3 => "↙",
        4 => "←",
        5 => "↖",
        6 => "↑",
        _ => "↗",
    };
    (arrow_center - Vec2::splat(8.0), glyph)
}

/// Clamps current health to a normalized fraction of the maximum.
fn health_fraction(current: f32, maximum: f32) -> f32 {
    (current / maximum).clamp(0.0, 1.0)
}

/// Chooses a readable health color based on the remaining health fraction.
fn health_color(ratio: f32) -> Color {
    if ratio > 0.6 {
        Color::srgb(0.2, 0.9, 0.42)
    } else if ratio > 0.3 {
        Color::srgb(1.0, 0.7, 0.18)
    } else {
        Color::srgb(1.0, 0.24, 0.2)
    }
}

/// Applies a brief red sprite tint after combat damage.
pub(crate) fn update_damage_flashes(
    mut commands: Commands,
    time: Res<Time>,
    mut ships: Query<(Entity, &mut Sprite, &mut DamageFlash)>,
) {
    for (entity, mut sprite, mut flash) in &mut ships {
        flash.remaining -= time.delta_secs();
        if flash.remaining <= 0.0 {
            sprite.color = Color::WHITE;
            commands.entity(entity).remove::<DamageFlash>();
        } else {
            sprite.color = DAMAGE_FLASH_COLOR;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::EnemyAttackStyle;
    use std::time::Duration;

    fn minimap_test_app(enemy_position: Vec3) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(MinimapState::default());
        app.add_systems(Update, update_minimap);
        app.world_mut().spawn((Player, Transform::default()));
        app.world_mut()
            .spawn((MinimapRoot, Node::default(), GameEntity));
        let enemy = app
            .world_mut()
            .spawn((
                EnemyShip {
                    attack_style: EnemyAttackStyle::Charge,
                    flyby_side: 1.0,
                    flyby_passing: false,
                    has_seen_player: false,
                },
                Transform::from_translation(enemy_position),
            ))
            .id();
        (app, enemy)
    }

    #[test]
    fn health_fraction_stays_within_bar_bounds() {
        assert_eq!(health_fraction(75.0, 100.0), 0.75);
        assert_eq!(health_fraction(0.0, 100.0), 0.0);
        assert_eq!(health_fraction(150.0, 100.0), 1.0);
        assert_eq!(health_fraction(-10.0, 100.0), 0.0);
    }

    #[test]
    fn health_color_warns_as_health_gets_low() {
        assert_eq!(health_color(0.8), Color::srgb(0.2, 0.9, 0.42));
        assert_eq!(health_color(0.5), Color::srgb(1.0, 0.7, 0.18));
        assert_eq!(health_color(0.2), Color::srgb(1.0, 0.24, 0.2));
    }

    #[test]
    fn minimap_range_autoscales_within_configured_limits() {
        assert_eq!(minimap_range(0.0), MINIMAP_MIN_RANGE);
        assert_eq!(minimap_range(1000.0), 1150.0);
        assert_eq!(minimap_range(10_000.0), MINIMAP_MAX_RANGE);
    }

    #[test]
    fn minimap_culls_only_beyond_twice_its_radius() {
        assert!(!enemy_is_too_far(1000.0, 500.0));
        assert!(enemy_is_too_far(1000.1, 500.0));
        assert!(!enemy_is_too_far(4000.0, MINIMAP_MAX_RANGE));
        assert!(enemy_is_too_far(4000.1, MINIMAP_MAX_RANGE));
    }

    #[test]
    fn minimap_markers_remain_inside_the_panel() {
        let center = minimap_dot_position(Vec2::ZERO, MINIMAP_MIN_RANGE);
        let upper_right = minimap_dot_position(Vec2::splat(MINIMAP_MIN_RANGE), MINIMAP_MIN_RANGE);

        assert_eq!(center, Vec2::splat((MINIMAP_SIZE - MINIMAP_DOT_SIZE) * 0.5));
        assert_eq!(upper_right, Vec2::new(MINIMAP_SIZE - MINIMAP_DOT_SIZE, 0.0));
    }

    #[test]
    fn minimap_updates_immediately_then_at_one_second_intervals() {
        let mut state = MinimapState::default();

        assert!(minimap_update_due(&mut state, 0.016));
        assert!(!minimap_update_due(&mut state, 0.5));
        assert!(!minimap_update_due(&mut state, 0.49));
        assert!(minimap_update_due(&mut state, 0.01));
    }

    #[test]
    fn minimap_system_tracks_nearby_enemies_and_culls_beyond_double_range() {
        let (mut app, far_enemy) = minimap_test_app(Vec3::new(4100.0, 0.0, 0.0));
        let near_enemy = app
            .world_mut()
            .spawn((
                EnemyShip {
                    attack_style: EnemyAttackStyle::Charge,
                    flyby_side: 1.0,
                    flyby_passing: false,
                    has_seen_player: false,
                },
                Transform::from_xyz(900.0, 0.0, 0.0),
            ))
            .id();

        app.update();

        assert!(
            app.world().get::<EnemyShip>(far_enemy).is_none(),
            "enemies beyond twice the capped minimap radius should be removed"
        );
        let world = app.world_mut();
        let mut dots = world.query::<&EnemyMapDot>();
        let tracked: Vec<_> = dots.iter(world).map(|dot| dot.enemy).collect();
        assert_eq!(tracked, vec![near_enemy]);
        assert_eq!(
            app.world().resource::<MinimapState>().range,
            MINIMAP_MAX_RANGE
        );
    }

    #[test]
    fn minimap_marks_crates_and_points_to_the_nearest_one() {
        let (mut app, _) = minimap_test_app(Vec3::new(100.0, 0.0, 0.0));
        app.world_mut().spawn((
            CaptureCrate {
                progress: 0.0,
                enemy_spawn_timer: 2.5,
                is_capturing: false,
                opened: false,
                cleanup_timer: 2.0,
            },
            Transform::from_xyz(0.0, 800.0, 0.0),
        ));
        app.world_mut().spawn((
            CaptureCrate {
                progress: 0.0,
                enemy_spawn_timer: 2.5,
                is_capturing: false,
                opened: false,
                cleanup_timer: 2.0,
            },
            Transform::from_xyz(0.0, 2300.0, 0.0),
        ));
        let arrow = app
            .world_mut()
            .spawn((Node::default(), Text::new("→"), CrateMapArrow))
            .id();

        app.update();

        assert_eq!(
            app.world().resource::<MinimapState>().range,
            MINIMAP_MAX_RANGE
        );
        assert_eq!(app.world().get::<Text>(arrow).unwrap().0, "↑");
        assert_eq!(
            app.world().get::<Node>(arrow).unwrap().display,
            Display::Flex
        );
        let world = app.world_mut();
        let mut crate_dots = world.query::<&CrateMapDot>();
        assert_eq!(crate_dots.iter(world).count(), 2);
    }

    #[test]
    fn minimap_range_changes_only_on_the_one_second_refresh() {
        let (mut app, enemy) = minimap_test_app(Vec3::new(100.0, 0.0, 0.0));
        app.update();
        assert_eq!(
            app.world().resource::<MinimapState>().range,
            MINIMAP_MIN_RANGE
        );

        app.world_mut()
            .get_mut::<Transform>(enemy)
            .unwrap()
            .translation = Vec3::new(700.0, 0.0, 0.0);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(500));
        app.update();
        assert_eq!(
            app.world().resource::<MinimapState>().range,
            MINIMAP_MIN_RANGE
        );

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(500));
        app.update();
        assert_eq!(app.world().resource::<MinimapState>().range, 805.0);
    }

    #[test]
    fn health_bar_system_updates_player_and_reveals_damaged_enemies() {
        let mut app = App::new();
        app.add_systems(Update, update_health_bars);

        app.world_mut()
            .spawn((Player, Health(40.0), PlayerMaxHealth(100.0)));
        let player_bar = app
            .world_mut()
            .spawn((
                Node::default(),
                BackgroundColor(Color::WHITE),
                PlayerHealthBarFill,
            ))
            .id();
        let ship_rotation = Quat::from_rotation_z(0.7);
        let enemy = app
            .world_mut()
            .spawn((
                EnemyShip {
                    attack_style: EnemyAttackStyle::HoldDistance,
                    flyby_side: 1.0,
                    flyby_passing: false,
                    has_seen_player: false,
                },
                Transform::from_rotation(ship_rotation),
                Health(30.0),
            ))
            .id();
        let enemy_background = app
            .world_mut()
            .spawn((
                ChildOf(enemy),
                Transform::from_xyz(0.0, 66.0, 2.0),
                Visibility::Hidden,
                EnemyHealthBar {
                    max_health: 60.0,
                    is_fill: false,
                },
            ))
            .id();
        let enemy_fill = app
            .world_mut()
            .spawn((
                ChildOf(enemy),
                Transform::from_xyz(0.0, 66.0, 2.0),
                Visibility::Hidden,
                EnemyHealthBar {
                    max_health: 60.0,
                    is_fill: true,
                },
            ))
            .id();

        app.update();

        let player_node = app.world().get::<Node>(player_bar).unwrap();
        assert_eq!(player_node.width, percent(40.0));
        assert_eq!(
            app.world().get::<Visibility>(enemy_fill),
            Some(&Visibility::Inherited)
        );
        assert_eq!(
            app.world().get::<Visibility>(enemy_background),
            Some(&Visibility::Inherited)
        );
        assert!((app.world().get::<Transform>(enemy_fill).unwrap().scale.x - 0.5).abs() < 1e-5);
        let fill_transform = app.world().get::<Transform>(enemy_fill).unwrap();
        let background_transform = app.world().get::<Transform>(enemy_background).unwrap();
        let world_offset =
            ship_rotation * (fill_transform.translation - background_transform.translation);
        assert!((world_offset.x + ENEMY_HEALTH_BAR_WIDTH * 0.25).abs() < 1e-5);
        assert!(world_offset.y.abs() < 1e-5);
        assert!((world_offset.z - 0.1).abs() < 1e-5);
    }
}
