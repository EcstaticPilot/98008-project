use bevy::prelude::*;

use crate::components::{
    DamageFlash, EnemyHealthBar, EnemyShip, FlameAssets, FlameEmitter, FlameParticle, GameEntity,
    Health, PLAYER_MAX_HEALTH, Player, PlayerHealthBarFill, STAR_FIELD_HALF_SIZE, Star, Thrust,
    Velocity,
};

const ENEMY_HEALTH_BAR_WIDTH: f32 = 66.0;
const DAMAGE_FLASH_COLOR: Color = Color::srgb(1.0, 0.22, 0.2);

fn random_unit(state: &mut u64) -> f32 {
    if *state == 0 {
        *state = 0x9E37_79B9_7F4A_7C15;
    }
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / 16_777_216.0
}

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

pub(crate) fn update_health_bars(
    player: Single<&Health, With<Player>>,
    mut player_bar: Single<(&mut Node, &mut BackgroundColor), With<PlayerHealthBarFill>>,
    enemies: Query<(&Transform, &Health), (With<EnemyShip>, Without<EnemyHealthBar>)>,
    mut enemy_bars: Query<
        (&ChildOf, &mut Transform, &mut Visibility, &EnemyHealthBar),
        (With<EnemyHealthBar>, Without<EnemyShip>),
    >,
) {
    let player_ratio = (player.0 / PLAYER_MAX_HEALTH).clamp(0.0, 1.0);
    player_bar.0.width = percent(player_ratio * 100.0);
    player_bar.1.0 = health_color(player_ratio);

    for (parent, mut bar_transform, mut visibility, bar) in &mut enemy_bars {
        let Ok((ship_transform, health)) = enemies.get(parent.0) else {
            continue;
        };
        let ratio = (health.0 / bar.max_health).clamp(0.0, 1.0);
        *visibility = if ratio < 1.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        bar_transform.rotation = ship_transform.rotation.inverse();
        if bar.is_fill {
            bar_transform.scale.x = ratio;
            bar_transform.translation.x = -ENEMY_HEALTH_BAR_WIDTH * (1.0 - ratio) * 0.5;
        }
    }
}

fn health_color(ratio: f32) -> Color {
    if ratio > 0.6 {
        Color::srgb(0.2, 0.9, 0.42)
    } else if ratio > 0.3 {
        Color::srgb(1.0, 0.7, 0.18)
    } else {
        Color::srgb(1.0, 0.24, 0.2)
    }
}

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
