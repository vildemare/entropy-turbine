//! The two chamber rings at the lower right of the screen.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;
use bevy::text::{FontSize, FontSource};

use crate::player::{GunslingerWeapon, LocalPlayer};
use crate::ui::UiFonts;
use crate::weapon::gunslinger_revolvers::{ChargeLevel, SPEC as REVOLVERS};

const DRUM_CENTER: f32 = 70.0;
const CHAMBER_SIZE: f32 = 19.0;

fn max_chambers_per_gun() -> usize {
    usize::from(REVOLVERS.max_capacity.div_ceil(2))
}

#[derive(Component)]
pub struct AmmoHud {
    displayed_angle: [f32; 2],
    capacity: [usize; 2],
    loaded: [usize; 2],
    full_flash: [f32; 2],
}

#[derive(Component)]
pub(crate) struct DrumRing(usize);

#[derive(Component)]
pub(crate) struct ChamberIcon {
    gun: usize,
    index: usize,
}

fn ring_diameter(chambers: usize) -> f32 {
    (86.0 + chambers.saturating_sub(3) as f32 * 8.0).min(130.0)
}

pub fn spawn(commands: &mut Commands, fonts: &UiFonts) {
    commands
        .spawn((
            AmmoHud {
                displayed_angle: [0.0; 2],
                capacity: [3; 2],
                loaded: [3; 2],
                full_flash: [0.0; 2],
            },
            Node {
                position_type: PositionType::Absolute,
                right: px(20),
                bottom: px(52),
                width: px(292),
                height: px(148),
                flex_direction: FlexDirection::Row,
                column_gap: px(12),
                ..default()
            },
            GlobalZIndex(5),
        ))
        .with_children(|hud| {
            for gun in 0..2 {
                hud.spawn(Node {
                    position_type: PositionType::Relative,
                    width: px(140),
                    height: px(148),
                    ..default()
                })
                .with_children(|drum| {
                    drum.spawn((
                        DrumRing(gun),
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(27),
                            top: px(27),
                            width: px(86),
                            height: px(86),
                            border: UiRect::all(px(2)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.06, 0.06, 0.055)),
                        BorderColor::all(Color::srgb(0.68, 0.49, 0.26)),
                    ));
                    for index in 0..max_chambers_per_gun() {
                        drum.spawn((
                            ChamberIcon { gun, index },
                            Node {
                                position_type: PositionType::Absolute,
                                width: px(CHAMBER_SIZE),
                                height: px(CHAMBER_SIZE),
                                border: UiRect::all(px(2)),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(Color::WHITE),
                            BorderColor::all(Color::WHITE),
                            BoxShadow::default(),
                            if index < 3 {
                                Visibility::Visible
                            } else {
                                Visibility::Hidden
                            },
                        ));
                    }
                    drum.spawn((
                        Text::new(if gun == 0 { "LEFT" } else { "RIGHT" }),
                        TextFont {
                            font: FontSource::Handle(fonts.body.clone()),
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.84, 0.72, 0.51)),
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(42),
                            bottom: px(1),
                            ..default()
                        },
                    ));
                });
            }
        });
}

pub fn update(
    time: Res<Time>,
    weapons: Query<&GunslingerWeapon, With<LocalPlayer>>,
    mut hud: Query<&mut AmmoHud>,
    mut rings: Query<
        (&DrumRing, &mut Node, &mut BackgroundColor, &mut BorderColor),
        Without<ChamberIcon>,
    >,
    mut icons: Query<
        (
            &ChamberIcon,
            &mut Node,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut BoxShadow,
            &mut Visibility,
        ),
        Without<DrumRing>,
    >,
) {
    let (Some(weapon), Ok(mut hud)) = (weapons.iter().next(), hud.single_mut()) else {
        return;
    };
    for gun in 0..2 {
        let count = weapon.drums[gun].chambers.len();
        let fully_charged = weapon.drums[gun]
            .chambers
            .iter()
            .filter(|&&chamber| chamber == ChargeLevel::High)
            .count();
        let target = weapon.drums[gun].spin_steps as f32 * TAU / count as f32;
        if hud.capacity[gun] != count {
            hud.displayed_angle[gun] = target;
            hud.capacity[gun] = count;
        } else {
            hud.displayed_angle[gun] += (target - hud.displayed_angle[gun])
                .clamp(-time.delta_secs() * 17.0, time.delta_secs() * 17.0);
        }
        if fully_charged == count && hud.loaded[gun] < count {
            hud.full_flash[gun] = 1.0;
        } else {
            hud.full_flash[gun] = (hud.full_flash[gun] - time.delta_secs() * 2.8).max(0.0);
        }
        hud.loaded[gun] = fully_charged;
    }
    for (ring, mut node, mut background, mut border) in &mut rings {
        let flash = hud.full_flash[ring.0];
        let kick = (flash * std::f32::consts::PI).sin().max(0.0) * 7.0;
        let diameter = ring_diameter(weapon.drums[ring.0].chambers.len()) + kick;
        node.width = px(diameter);
        node.height = px(diameter);
        node.left = px(DRUM_CENTER - diameter * 0.5);
        node.top = px(DRUM_CENTER - diameter * 0.5);
        if flash > 0.0 {
            *background =
                BackgroundColor(Color::srgb(0.06 + flash * 0.14, 0.06 + flash * 0.09, 0.055));
            *border = BorderColor::all(Color::srgb(1.0, 0.74 + flash * 0.18, 0.25));
        } else {
            *background = BackgroundColor(Color::srgb(0.06, 0.06, 0.055));
            *border = BorderColor::all(Color::srgb(0.68, 0.49, 0.26));
        }
    }
    let charging = weapon.charging_chamber();
    let pulse = 0.65 + (time.elapsed_secs() * 8.0).sin() * 0.25;
    for (icon, mut node, mut background, mut border, mut glow, mut visibility) in &mut icons {
        let drum = &weapon.drums[icon.gun];
        if icon.index >= drum.chambers.len() {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Visible;
        let count = drum.chambers.len();
        let orbit = ring_diameter(count) * 0.5 - 13.0;
        let angle =
            icon.index as f32 * TAU / count as f32 - hud.displayed_angle[icon.gun] - FRAC_PI_2;
        node.left = px(DRUM_CENTER + orbit * angle.cos() - CHAMBER_SIZE * 0.5);
        node.top = px(DRUM_CENTER + orbit * angle.sin() - CHAMBER_SIZE * 0.5);
        let flash = hud.full_flash[icon.gun];
        *background = BackgroundColor(match drum.chambers[icon.index] {
            ChargeLevel::Empty => Color::BLACK,
            ChargeLevel::Low => Color::srgb(0.88, 0.12, 0.08),
            ChargeLevel::Medium => Color::srgb(0.95, 0.62, 0.08),
            ChargeLevel::High => Color::srgb(0.20 + flash * 0.25, 0.58, 1.0),
        });
        let is_charging = charging == Some((icon.gun, icon.index));
        node.border = UiRect::all(px(if is_charging { 3 } else { 2 }));
        *border = BorderColor::all(if is_charging {
            Color::srgb(0.35 + pulse * 0.35, 0.78 + pulse * 0.18, 1.0)
        } else {
            Color::srgb(0.36, 0.34, 0.29)
        });
        *glow = if is_charging {
            BoxShadow::new(
                Color::srgba(0.18, 0.72, 1.0, 0.34 + pulse * 0.36),
                px(0),
                px(0),
                px(2 + (pulse * 2.0) as i32),
                px(8 + (pulse * 6.0) as i32),
            )
        } else {
            BoxShadow::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn chamber_ring_grows_with_capacity() {
        assert!(ring_diameter(4) > ring_diameter(3));
        assert!(ring_diameter(6) > ring_diameter(5));
        assert!(ring_diameter(6) < 140.0);
    }

    #[test]
    fn fired_chamber_turns_black_stays_put_and_shows_charge_target() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .add_systems(Startup, |mut commands: Commands| {
                spawn(
                    &mut commands,
                    &UiFonts {
                        heading: Handle::default(),
                        body: Handle::default(),
                    },
                );
            })
            .add_systems(Update, update);
        let player = app
            .world_mut()
            .spawn((LocalPlayer, GunslingerWeapon::default()))
            .id();
        app.update();
        {
            let mut weapon = app.world_mut().get_mut::<GunslingerWeapon>(player).unwrap();
            weapon.drums[0].chambers[0] = ChargeLevel::Empty;
            weapon.drums[0].next = 1;
            weapon.drums[0].spin_steps = 1;
        }
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(200));
        app.update();
        let mut query = app
            .world_mut()
            .query::<(&ChamberIcon, &Node, &BackgroundColor, &BorderColor)>();
        let mut empty = None;
        let mut next = None;
        for (icon, node, fill, border) in query.iter(app.world()) {
            if icon.gun == 0 && icon.index == 0 {
                empty = Some((fill.0, border.top));
            }
            if icon.gun == 0 && icon.index == 1 {
                next = Some(node.top);
            }
        }
        let (fill, border) = empty.unwrap();
        assert_eq!(fill, Color::BLACK);
        assert_ne!(border, Color::srgb(0.36, 0.34, 0.29));
        assert_eq!(next, Some(px(30.5)));
    }
}
