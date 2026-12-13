//! The Gunslinger: intent, movement, weapon, and spawning.

use std::time::Duration;

use bevy::{prelude::*, window::PrimaryWindow};

pub mod ammo_hud;
pub mod animation;
pub mod input;

use animation::{CharacterAsset, CharacterModel};

use crate::audio::{self, SoundBank};
use crate::combat::{
    Damage, Delivery, Faction, Health, HitCircle, HitCooldown, ImpactColor, Lifetime, Material,
    Projectile,
};
use crate::enemy::{self, Cover};
use crate::session::{Phase, Session};
pub use crate::weapon::gunslinger_revolvers::GunslingerWeapon;
use crate::weapon::gunslinger_revolvers::{self, SPEC as REVOLVERS};
use crate::world::camera;
use crate::world::route;
use crate::world::visuals::Visuals;

pub const PLAYER_Y: f32 = 0.75;

pub const UPGRADE_PRICE_STEPS: [u32; 8] = [10, 12, 14, 18, 24, 32, 42, 50];

pub fn upgrade_price(purchases: u32) -> u32 {
    UPGRADE_PRICE_STEPS[(purchases as usize).min(UPGRADE_PRICE_STEPS.len() - 1)]
}

pub fn fire_interval_for(purchases: u32) -> Duration {
    gunslinger_revolvers::fire_interval_for(purchases, upgrade_price)
}

#[derive(Component)]
pub struct Player;

#[derive(Component)]
pub struct LocalPlayer;

#[derive(Component)]
pub struct KeyboardMouseControlled;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerSlot(pub u8);

#[derive(Component)]
pub struct MovementSpeed(pub f32);

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct PlayerIntent {
    pub movement: Vec2,
    pub aim: Vec3,
    pub firing: bool,
}

pub fn is_shooting(intent: &PlayerIntent, weapon: &GunslingerWeapon) -> bool {
    intent.firing && weapon.can_fire()
}

#[derive(Component)]
pub struct FireCooldown(pub Duration);

#[derive(Component, Default, Clone, Copy)]
pub struct PlayerProgression {
    pub health_level: u32,
    pub capacity_level: u32,
    pub fire_rate_level: u32,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerStats {
    pub max_health: u32,
    pub capacity: u8,
    pub fire_interval: Duration,
}

impl PlayerProgression {
    pub fn stats(self) -> PlayerStats {
        let gunslinger = crate::character::gunslinger();
        PlayerStats {
            max_health: gunslinger.health()
                + self.health_level.min(
                    (gunslinger.max_health() - gunslinger.health())
                        / gunslinger.health_per_upgrade(),
                ) * gunslinger.health_per_upgrade(),
            capacity: REVOLVERS.starting_capacity
                + self.capacity_level.min(u32::from(
                    REVOLVERS.max_capacity - REVOLVERS.starting_capacity,
                )) as u8,
            fire_interval: fire_interval_for(self.fire_rate_level),
        }
    }
}

pub fn apply_progression(
    progression: PlayerProgression,
    stats: &mut PlayerStats,
    health: &mut Health,
    weapon: &mut GunslingerWeapon,
    restore: bool,
) {
    let next = progression.stats();
    health.0 = if restore {
        next.max_health
    } else {
        health
            .0
            .saturating_add(next.max_health.saturating_sub(stats.max_health))
            .min(next.max_health)
    };
    weapon.apply_stats(next.capacity, next.fire_interval);
    if restore {
        weapon.refill();
    }
    *stats = next;
}

/// The shop bought an upgrade, or the checkpoint is continuing.
/// The gunslinger rebuilds its own health and revolver.
#[derive(Message, Clone, Copy, Debug)]
pub struct GearRefresh {
    pub refill: bool,
}

pub fn refresh_gear(
    mut requests: MessageReader<GearRefresh>,
    mut players: Query<(
        &PlayerProgression,
        &mut PlayerStats,
        &mut Health,
        &mut GunslingerWeapon,
    )>,
) {
    for request in requests.read().copied() {
        for (progression, mut stats, mut health, mut weapon) in &mut players {
            apply_progression(
                *progression,
                &mut stats,
                &mut health,
                &mut weapon,
                request.refill,
            );
        }
    }
}

pub fn spawn_player(commands: &mut Commands, character: &CharacterAsset, position: Vec3) {
    let build = PlayerProgression::default();
    let stats = build.stats();
    let gunslinger = crate::character::gunslinger();
    let actor = commands
        .spawn((
            Player,
            LocalPlayer,
            KeyboardMouseControlled,
            PlayerSlot(0),
            PlayerIntent::default(),
            MovementSpeed(gunslinger.speed()),
            FireCooldown(Duration::ZERO),
            build,
            stats,
            GunslingerWeapon::default(),
            HitCooldown::default(),
            Health(stats.max_health),
            gunslinger.runtime_abilities(),
            Transform::from_translation(position),
            Visibility::default(),
        ))
        .id();
    commands.entity(actor).insert(HitCircle {
        radius: gunslinger.hit_radius(),
        faction: Faction::Player,
        swell: false,
    });
    commands.spawn((
        CharacterModel,
        WorldAssetRoot(character.scene.clone()),
        Transform::from_xyz(0.0, -PLAYER_Y, 0.0)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::PI))
            .with_scale(Vec3::splat(0.8)),
        Visibility::default(),
        ChildOf(actor),
    ));
}

pub fn clear_inactive_intents(
    session: Res<Session>,
    mut players: Query<&mut PlayerIntent, With<Player>>,
) {
    if session.phase != Phase::Playing {
        for mut intent in &mut players {
            intent.movement = Vec2::ZERO;
            intent.firing = false;
        }
    }
}

pub fn move_players(
    time: Res<Time>,
    session: Res<Session>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &Transform), (With<camera::FollowCamera>, Without<Player>)>,
    covers: Query<(&Transform, &Cover), (With<Cover>, Without<Player>)>,
    mut players: Query<
        (
            &mut Transform,
            &PlayerIntent,
            &MovementSpeed,
            &GunslingerWeapon,
        ),
        With<Player>,
    >,
) {
    if session.phase != Phase::Playing {
        return;
    }
    let rear_limit = cameras.single().ok().and_then(|(camera, transform)| {
        windows
            .single()
            .ok()
            .and_then(|window| camera::rear_limit(camera, transform, window))
    });
    let gunslinger = crate::character::gunslinger();
    for (mut transform, intent, speed, weapon) in &mut players {
        let speed_factor = if is_shooting(intent, weapon) {
            gunslinger.shoot_move_factor()
        } else {
            1.0
        };
        transform.translation += Vec3::new(intent.movement.x, 0.0, intent.movement.y)
            * speed.0
            * speed_factor
            * time.delta_secs();
        transform.translation.x = route::clamp_actor_x(
            transform.translation.x,
            transform.translation.z,
            gunslinger.edge_radius(),
        );
        for (cover_transform, cover) in &covers {
            enemy::separate_from_cover(
                &mut transform.translation,
                gunslinger.cover_radius(),
                cover_transform.translation,
                cover,
            );
        }
        transform.translation.x = route::clamp_actor_x(
            transform.translation.x,
            transform.translation.z,
            gunslinger.edge_radius(),
        );
        if let Some(limit) = rear_limit {
            transform.translation.z = transform.translation.z.min(limit);
        }
    }
}

pub fn face_players(
    session: Res<Session>,
    mut players: Query<(&mut Transform, &PlayerIntent), With<Player>>,
) {
    if session.phase != Phase::Playing {
        return;
    }
    for (mut transform, intent) in &mut players {
        let direction = if intent.movement.length_squared() > 0.001 {
            Vec3::new(intent.movement.x, 0.0, intent.movement.y)
        } else {
            let mut direction = intent.aim - transform.translation;
            direction.y = 0.0;
            direction
        };
        if direction.length_squared() > 0.001 {
            transform.look_to(direction, Vec3::Y);
        }
    }
}

pub fn shoot(
    time: Res<Time>,
    session: Res<Session>,
    visuals: Res<Visuals>,
    sounds: Res<SoundBank>,
    mut commands: Commands,
    mut players: Query<
        (
            Entity,
            &Transform,
            &PlayerIntent,
            &mut FireCooldown,
            &mut GunslingerWeapon,
        ),
        With<Player>,
    >,
) {
    if session.phase != Phase::Playing {
        return;
    }
    for (entity, transform, intent, mut cooldown, mut weapon) in &mut players {
        cooldown.0 = cooldown.0.saturating_sub(time.delta());
        let charge = weapon.advance_charge(time.delta());
        if charge.levels_added > 0 {
            audio::play_game(&mut commands, &sounds.chamber_charge, 0.16, 1.0);
        }
        if charge.became_full {
            audio::play_game(&mut commands, &sounds.cylinder_full, 0.30, 1.0);
        }
        if !intent.firing {
            weapon.release_trigger();
            continue;
        }
        if cooldown.0 > Duration::ZERO {
            continue;
        }
        if !weapon.can_fire() {
            if weapon.take_empty_click() {
                audio::play_game(&mut commands, &sounds.empty_click, 0.34, 1.0);
            }
            continue;
        }
        let mut direction = intent.aim - transform.translation;
        direction.y = 0.0;
        let direction = direction.normalize_or_zero();
        if direction == Vec3::ZERO {
            continue;
        }
        let Some(fired) = weapon.fire() else {
            if weapon.take_empty_click() {
                audio::play_game(&mut commands, &sounds.empty_click, 0.34, 1.0);
            }
            continue;
        };
        cooldown.0 = weapon.fire_interval;
        let shot_material = visuals.player_bullet_materials[fired
            .charge
            .material_index()
            .expect("a fired chamber has charge")]
        .clone();
        let impact_color = match fired.charge {
            crate::weapon::gunslinger_revolvers::ChargeLevel::Low => Color::srgb(1.0, 0.10, 0.035),
            crate::weapon::gunslinger_revolvers::ChargeLevel::Medium => {
                Color::srgb(1.0, 0.62, 0.055)
            }
            crate::weapon::gunslinger_revolvers::ChargeLevel::High => Color::srgb(0.16, 0.58, 1.0),
            crate::weapon::gunslinger_revolvers::ChargeLevel::Empty => unreachable!(),
        };
        let side = if fired.gun == 0 { -1.0 } else { 1.0 };
        let lateral = Vec3::new(direction.z, 0.0, -direction.x) * side * REVOLVERS.muzzle_side;
        let muzzle = transform.translation + direction * REVOLVERS.muzzle_forward + lateral;
        for (shot_direction, shot_muzzle) in paired_shots(direction, muzzle) {
            commands.spawn((
                Projectile {
                    direction: shot_direction,
                    speed: REVOLVERS.projectile_speed,
                    radius: REVOLVERS.projectile_radius,
                    previous: shot_muzzle,
                    spent: false,
                    faction: Faction::Player,
                    material: Material::Plasma,
                    delivery: Delivery::Energy,
                    owner: entity,
                },
                Damage(fired.damage),
                ImpactColor(impact_color),
                crate::combat::Ricochet(2),
                Lifetime(REVOLVERS.projectile_lifetime.as_secs_f32()),
                Mesh3d(visuals.player_bullet_mesh.clone()),
                MeshMaterial3d(shot_material.clone()),
                Transform::from_translation(shot_muzzle)
                    .with_rotation(Quat::from_rotation_y(
                        shot_direction.x.atan2(shot_direction.z),
                    ))
                    .with_scale(Vec3::splat(REVOLVERS.projectile_scale)),
            ));
        }
        audio::play_game(&mut commands, sounds.player_shot(), 0.34, 1.0);
    }
}

fn paired_shots(direction: Vec3, muzzle: Vec3) -> [(Vec3, Vec3); 2] {
    let lateral = Vec3::new(direction.z, 0.0, -direction.x);
    [-1.0, 1.0].map(|side| {
        (
            (direction + lateral * side * REVOLVERS.pair_spread).normalize(),
            muzzle + lateral * side * REVOLVERS.pair_muzzle_offset,
        )
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn purchased_levels_rebuild_stats_without_accumulated_deltas() {
        let build = PlayerProgression {
            health_level: 2,
            capacity_level: 3,
            fire_rate_level: 4,
        };
        let expected = PlayerStats {
            max_health: 1400,
            capacity: 9,
            fire_interval: fire_interval_for(4),
        };
        assert_eq!(build.stats(), expected);
        assert_eq!(
            PlayerProgression {
                health_level: 100,
                capacity_level: 100,
                fire_rate_level: 100
            }
            .stats(),
            PlayerStats {
                max_health: crate::character::gunslinger().max_health(),
                capacity: REVOLVERS.max_capacity,
                fire_interval: REVOLVERS.minimum_fire_interval,
            }
        );
        let mut stats = PlayerProgression::default().stats();
        let mut health = Health(600);
        let mut weapon = GunslingerWeapon::default();
        apply_progression(build, &mut stats, &mut health, &mut weapon, false);
        assert_eq!(stats, expected);
        assert_eq!(health.0, 1000);
        assert_eq!(weapon.capacity, 9);
        assert_eq!(weapon.fire_interval, fire_interval_for(4));
        apply_progression(build, &mut stats, &mut health, &mut weapon, false);
        assert_eq!(health.0, 1000);
        assert!(weapon.is_full());
        apply_progression(build, &mut stats, &mut health, &mut weapon, true);
        assert_eq!(health.0, 1400);
        assert!(weapon.is_full());
    }

    #[test]
    fn fire_rate_upgrades_scale_with_price_and_keep_recharge_ratio() {
        assert_eq!(fire_interval_for(0), Duration::from_millis(200));
        assert!(fire_interval_for(1) < fire_interval_for(0));
        assert_eq!(fire_interval_for(100), Duration::from_millis(125));
        let mut weapon = GunslingerWeapon::default();
        let stats = PlayerProgression {
            fire_rate_level: 1,
            ..default()
        }
        .stats();
        weapon.apply_stats(stats.capacity, stats.fire_interval);
        assert_eq!(weapon.fire_interval, fire_interval_for(1));
        assert_eq!(weapon.recharge_interval, weapon.fire_interval.mul_f32(1.5));
    }

    #[test]
    fn drums_track_charge_shots_and_capacity() {
        let mut weapon = GunslingerWeapon::default();
        assert_eq!(
            (0..6)
                .map(|_| weapon.fire().unwrap().gun)
                .collect::<Vec<_>>(),
            vec![0, 1, 0, 1, 0, 1]
        );
        assert_eq!(weapon.total_charge(), 12);
        let stats = PlayerProgression {
            capacity_level: 1,
            ..default()
        }
        .stats();
        weapon.apply_stats(stats.capacity, stats.fire_interval);
        assert_eq!(weapon.capacity, 7);
        assert_eq!(weapon.drums[0].chambers.len(), 4);
        assert_eq!(weapon.drums[1].chambers.len(), 3);
        weapon.refill();
        assert!(weapon.is_full());
    }

    #[test]
    fn an_empty_held_trigger_clicks_only_once_until_released() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(Session::default())
            .insert_resource(Visuals::default())
            .insert_resource(SoundBank::default())
            .add_systems(Update, shoot);
        let mut weapon = GunslingerWeapon::default();
        for drum in &mut weapon.drums {
            drum.chambers
                .fill(crate::weapon::gunslinger_revolvers::ChargeLevel::Empty);
        }
        let player = app
            .world_mut()
            .spawn((
                Player,
                PlayerIntent {
                    aim: Vec3::NEG_Z,
                    firing: true,
                    ..default()
                },
                FireCooldown(Duration::ZERO),
                weapon,
                Transform::from_xyz(0.0, PLAYER_Y, 0.0),
            ))
            .id();

        app.update();
        assert_eq!(gameplay_audio_count(&mut app), 1);
        app.update();
        assert_eq!(gameplay_audio_count(&mut app), 1);

        app.world_mut()
            .get_mut::<PlayerIntent>(player)
            .unwrap()
            .firing = false;
        app.update();
        app.world_mut()
            .get_mut::<PlayerIntent>(player)
            .unwrap()
            .firing = true;
        app.update();
        assert_eq!(gameplay_audio_count(&mut app), 2);
    }

    fn gameplay_audio_count(app: &mut App) -> usize {
        app.world_mut()
            .query_filtered::<Entity, With<crate::audio::GameplayAudio>>()
            .iter(app.world())
            .count()
    }

    #[test]
    fn alternating_full_charge_shots_deal_three_hundred_each() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(Session::default())
            .insert_resource(Visuals::default())
            .insert_resource(SoundBank::default())
            .add_systems(Update, shoot);
        let player = app
            .world_mut()
            .spawn((
                Player,
                PlayerIntent {
                    aim: Vec3::new(0.0, 0.0, -10.0),
                    firing: true,
                    ..default()
                },
                FireCooldown(Duration::ZERO),
                GunslingerWeapon::default(),
                Transform::from_xyz(0.0, PLAYER_Y, 0.0),
            ))
            .id();
        for _ in 0..6 {
            app.world_mut().get_mut::<FireCooldown>(player).unwrap().0 = Duration::ZERO;
            app.update();
        }
        let mut shots: Vec<_> = app
            .world_mut()
            .query::<(&Projectile, &Transform)>()
            .iter(app.world())
            .filter(|(shot, _)| shot.faction == Faction::Player)
            .map(|(_, transform)| transform.translation.x)
            .collect();
        assert_eq!(shots.len(), 12);
        assert!(
            app.world_mut()
                .query::<(&Projectile, &Transform)>()
                .iter(app.world())
                .all(|(shot, transform)| {
                    (shot.speed - REVOLVERS.projectile_speed).abs() < 0.001
                        && (shot.radius - REVOLVERS.projectile_radius).abs() < 0.001
                        && transform.scale == Vec3::splat(REVOLVERS.projectile_scale)
                })
        );
        assert!(
            app.world_mut()
                .query::<(&Projectile, &Damage)>()
                .iter(app.world())
                .all(|(_, damage)| damage.0 == 300)
        );
        shots.sort_by(f32::total_cmp);
        assert!(shots[0] < -0.3 && shots[11] > 0.3);

        assert_eq!(
            app.world()
                .get::<GunslingerWeapon>(player)
                .unwrap()
                .total_charge(),
            12
        );
    }

    #[test]
    fn separate_player_intents_fire_independently() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(Session::default())
            .insert_resource(Visuals::default())
            .insert_resource(SoundBank::default())
            .add_systems(Update, shoot);
        let spawn = |world: &mut World, x: f32| {
            world
                .spawn((
                    Player,
                    PlayerIntent {
                        aim: Vec3::new(x, 0.0, -10.0),
                        firing: true,
                        ..default()
                    },
                    FireCooldown(Duration::ZERO),
                    GunslingerWeapon::default(),
                    Transform::from_xyz(x, PLAYER_Y, 0.0),
                ))
                .id()
        };
        let first = spawn(app.world_mut(), -2.0);
        let second = spawn(app.world_mut(), 2.0);
        app.update();
        let owners: Vec<_> = app
            .world_mut()
            .query::<&Projectile>()
            .iter(app.world())
            .map(|projectile| projectile.owner)
            .collect();
        assert_eq!(owners.len(), 4);
        assert!(owners.contains(&first));
        assert!(owners.contains(&second));
    }

    #[test]
    fn paired_shots_stay_within_one_metre_of_each_other_at_fifty_metres() {
        let shots = paired_shots(Vec3::NEG_Z, Vec3::ZERO);
        let first = shots[0].1 + shots[0].0 * 50.0;
        let second = shots[1].1 + shots[1].0 * 50.0;
        assert!(first.distance(second) < 1.0);
        assert!((first.x + second.x).abs() < 0.001);
    }
}
