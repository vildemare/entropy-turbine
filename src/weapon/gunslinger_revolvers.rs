//! The Gunslinger's independently defined paired revolvers.

use std::time::Duration;

use bevy::prelude::*;

pub const MAX_CHARGE: u8 = 3;
pub const RECHARGE_PERCENT: u32 = 150;
pub const FIRE_RATE_GAIN_AT_FULL_PRICE: f32 = 0.25;

#[derive(Clone, Copy, Debug)]
pub struct RevolverSpec {
    pub starting_capacity: u8,
    pub max_capacity: u8,
    pub starting_fire_interval: Duration,
    pub minimum_fire_interval: Duration,
    pub projectile_speed: f32,
    pub projectile_lifetime: Duration,
    pub damage_per_charge: u32,
    pub projectile_radius: f32,
    pub projectile_scale: f32,
    pub pair_spread: f32,
    pub pair_muzzle_offset: f32,
    pub muzzle_forward: f32,
    pub muzzle_side: f32,
}

pub const SPEC: RevolverSpec = RevolverSpec {
    starting_capacity: 6,
    max_capacity: 20,
    starting_fire_interval: Duration::from_millis(200),
    minimum_fire_interval: Duration::from_millis(125),
    projectile_speed: 45.3,
    projectile_lifetime: Duration::from_millis(1125),
    damage_per_charge: 100,
    projectile_radius: 0.113,
    projectile_scale: 0.667,
    pair_spread: 0.009,
    pair_muzzle_offset: 0.025,
    muzzle_forward: 0.95,
    muzzle_side: 0.34,
};

pub fn fire_interval_for(purchases: u32, price_for: impl Fn(u32) -> u32) -> Duration {
    if purchases == 0 {
        return SPEC.starting_fire_interval;
    }
    let base_rate = 1.0 / SPEC.starting_fire_interval.as_secs_f32();
    let maximum_rate = 1.0 / SPEC.minimum_fire_interval.as_secs_f32();
    let purchased_rate: f32 = (0..purchases)
        .map(|level| price_for(level) as f32 / 50.0 * FIRE_RATE_GAIN_AT_FULL_PRICE)
        .sum();
    let rate = base_rate + purchased_rate;
    if rate >= maximum_rate {
        SPEC.minimum_fire_interval
    } else {
        Duration::from_secs_f32(1.0 / rate)
    }
}

pub fn recharge_interval_for(fire_interval: Duration) -> Duration {
    fire_interval.mul_f32(RECHARGE_PERCENT as f32 / 100.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum ChargeLevel {
    #[default]
    Empty = 0,
    Low = 1,
    Medium = 2,
    High = 3,
}

impl ChargeLevel {
    pub fn damage(self) -> u32 {
        u32::from(self as u8) * SPEC.damage_per_charge
    }

    pub fn material_index(self) -> Option<usize> {
        match self {
            Self::Empty => None,
            Self::Low => Some(0),
            Self::Medium => Some(1),
            Self::High => Some(2),
        }
    }

    fn charge(&mut self) -> bool {
        let next = match self {
            Self::Empty => Self::Low,
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => return false,
        };
        *self = next;
        true
    }

    fn spend_one(&mut self) {
        *self = match self {
            Self::High => Self::Medium,
            Self::Medium => Self::Low,
            Self::Low | Self::Empty => Self::Empty,
        };
    }
}

#[derive(Clone)]
pub struct RevolverDrum {
    pub chambers: Vec<ChargeLevel>,
    pub next: usize,
    /// Clockwise steps made by fired chambers.
    pub spin_steps: i32,
    charge_cursor: usize,
}

impl RevolverDrum {
    fn new(capacity: usize) -> Self {
        Self {
            chambers: vec![ChargeLevel::High; capacity],
            next: 0,
            spin_steps: 0,
            charge_cursor: 0,
        }
    }

    fn fire(&mut self) -> Option<ChargeLevel> {
        let charge = self.chambers[self.next];
        if charge == ChargeLevel::Empty {
            return None;
        }
        self.chambers[self.next].spend_one();
        self.next = (self.next + 1) % self.chambers.len();
        self.spin_steps += 1;
        Some(charge)
    }

    fn next_charge_index(&self) -> Option<usize> {
        let count = self.chambers.len();
        // An empty firing chamber always has priority. It must become usable
        // before this drum is allowed to advance on a shot.
        if self.chambers[self.next] == ChargeLevel::Empty {
            Some(self.next)
        } else {
            (0..count)
                .map(|offset| (self.charge_cursor + count - offset) % count)
                .find(|&index| self.chambers[index] < ChargeLevel::High)
        }
    }

    fn charge_at(&mut self, index: usize) {
        let count = self.chambers.len();
        self.chambers[index].charge();
        self.charge_cursor = (index + count - 1) % count;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FiredCharge {
    pub gun: usize,
    pub charge: ChargeLevel,
    pub damage: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChargeProgress {
    pub levels_added: u8,
    pub became_full: bool,
}

#[derive(Component)]
pub struct GunslingerWeapon {
    pub capacity: u8,
    pub fire_interval: Duration,
    pub recharge_interval: Duration,
    pub recharge_remaining: Duration,
    pub drums: [RevolverDrum; 2],
    next_gun: usize,
    next_charge_gun: usize,
    dry_trigger_latched: bool,
}

impl Default for GunslingerWeapon {
    fn default() -> Self {
        let fire_interval = SPEC.starting_fire_interval;
        let drum_sizes = [
            usize::from(SPEC.starting_capacity.div_ceil(2)),
            usize::from(SPEC.starting_capacity / 2),
        ];
        Self {
            capacity: SPEC.starting_capacity,
            fire_interval,
            recharge_interval: recharge_interval_for(fire_interval),
            recharge_remaining: recharge_interval_for(fire_interval),
            drums: [
                RevolverDrum::new(drum_sizes[0]),
                RevolverDrum::new(drum_sizes[1]),
            ],
            next_gun: 0,
            next_charge_gun: 0,
            dry_trigger_latched: false,
        }
    }
}

impl GunslingerWeapon {
    pub fn can_fire(&self) -> bool {
        self.drums[self.next_gun].chambers[self.drums[self.next_gun].next] != ChargeLevel::Empty
    }

    pub fn fire(&mut self) -> Option<FiredCharge> {
        let gun = self.next_gun;
        let charge = self.drums[gun].fire()?;
        self.next_gun = 1 - gun;
        self.dry_trigger_latched = false;
        Some(FiredCharge {
            gun,
            charge,
            damage: charge.damage(),
        })
    }

    /// Advances the always-running charger and reports completed charge steps.
    pub fn advance_charge(&mut self, delta: Duration) -> ChargeProgress {
        let was_full = self.is_full();
        let mut levels_added = 0_u8;
        let mut remaining_delta = delta;
        while remaining_delta >= self.recharge_remaining {
            remaining_delta -= self.recharge_remaining;
            levels_added = levels_added.saturating_add(u8::from(self.charge_one()));
            self.recharge_remaining = self.recharge_interval;
        }
        self.recharge_remaining -= remaining_delta;
        ChargeProgress {
            levels_added,
            became_full: !was_full && self.is_full(),
        }
    }

    pub fn charging_chamber(&self) -> Option<(usize, usize)> {
        // First attend to the revolver that must fire next. If its current
        // chamber is empty, no other chamber may steal this charging tick.
        let due = self.next_gun;
        if self.drums[due].chambers[self.drums[due].next] == ChargeLevel::Empty {
            return Some((due, self.drums[due].next));
        }
        for gun in [self.next_charge_gun, 1 - self.next_charge_gun] {
            if let Some(index) = self.drums[gun].next_charge_index() {
                return Some((gun, index));
            }
        }
        None
    }

    fn charge_one(&mut self) -> bool {
        let Some((gun, index)) = self.charging_chamber() else {
            return false;
        };
        self.drums[gun].charge_at(index);
        self.next_charge_gun = 1 - gun;
        true
    }

    pub fn apply_stats(&mut self, capacity: u8, fire_interval: Duration) {
        let sizes = [usize::from(capacity.div_ceil(2)), usize::from(capacity / 2)];
        for (drum, size) in self.drums.iter_mut().zip(sizes) {
            drum.chambers.resize(size, ChargeLevel::High);
            drum.next %= size;
            drum.charge_cursor %= size;
        }
        self.capacity = capacity;
        self.fire_interval = fire_interval;
        self.recharge_interval = recharge_interval_for(fire_interval);
        self.recharge_remaining = self.recharge_remaining.min(self.recharge_interval);
    }

    pub fn refill(&mut self) {
        for drum in &mut self.drums {
            drum.chambers.fill(ChargeLevel::High);
        }
        self.recharge_remaining = self.recharge_interval;
        self.dry_trigger_latched = false;
    }

    pub fn release_trigger(&mut self) {
        self.dry_trigger_latched = false;
    }

    /// Reports an empty trigger once, then latches until the trigger is
    /// released or a shot succeeds.
    pub fn take_empty_click(&mut self) -> bool {
        if self.dry_trigger_latched {
            false
        } else {
            self.dry_trigger_latched = true;
            true
        }
    }

    pub fn total_charge(&self) -> u16 {
        self.drums
            .iter()
            .flat_map(|drum| drum.chambers.iter())
            .map(|charge| *charge as u16)
            .sum()
    }

    pub fn is_full(&self) -> bool {
        self.total_charge() == u16::from(self.capacity) * u16::from(MAX_CHARGE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn price(level: u32) -> u32 {
        [10, 12, 14, 18, 24, 32, 42, 50][(level as usize).min(7)]
    }

    #[test]
    fn charge_sets_damage_and_spends_only_one_level() {
        let mut weapon = GunslingerWeapon::default();
        let shot = weapon.fire().unwrap();
        assert_eq!(shot.charge, ChargeLevel::High);
        assert_eq!(shot.damage, 300);
        assert_eq!(weapon.drums[0].chambers[0], ChargeLevel::Medium);
        assert_eq!(ChargeLevel::Low.material_index(), Some(0));
        assert_eq!(ChargeLevel::Medium.material_index(), Some(1));
        assert_eq!(ChargeLevel::High.material_index(), Some(2));
    }

    #[test]
    fn empty_current_chamber_blocks_rotation_until_charged() {
        let mut weapon = GunslingerWeapon::default();
        weapon.drums[0].chambers[0] = ChargeLevel::Empty;
        assert!(!weapon.can_fire());
        assert_eq!(weapon.fire(), None);
        assert_eq!(weapon.drums[0].next, 0);
        let progress = weapon.advance_charge(weapon.recharge_interval);
        assert_eq!(progress.levels_added, 1);
        assert!(weapon.can_fire());
        assert_eq!(weapon.drums[0].chambers[0], ChargeLevel::Low);
        assert_eq!(weapon.drums[0].spin_steps, 0);
        assert_eq!(weapon.charging_chamber(), Some((0, 0)));
    }

    #[test]
    fn charging_is_fifty_percent_slower_at_every_fire_rate() {
        for level in [0, 1, 8, 100] {
            let fire = fire_interval_for(level, price);
            let recharge = recharge_interval_for(fire);
            assert!((recharge.as_secs_f32() / fire.as_secs_f32() - 1.5).abs() < 0.001);
        }
    }

    #[test]
    fn first_rate_purchase_is_one_fifth_of_a_full_price_purchase() {
        let base = 1.0 / fire_interval_for(0, price).as_secs_f32();
        let first_gain = 1.0 / fire_interval_for(1, price).as_secs_f32() - base;
        let before_full = 1.0 / fire_interval_for(7, price).as_secs_f32();
        let full_gain = 1.0 / fire_interval_for(8, price).as_secs_f32() - before_full;
        assert!((first_gain / full_gain - 0.2).abs() < 0.001);
    }
}
