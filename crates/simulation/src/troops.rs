//! 8 canonical troop types with upgrade chains, wages, and army roster for EYDORA v0.2.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TroopType {
    // Infantry line (Squad 0)
    Militia,
    Shieldbearer,
    VanguardKnight,
    // Flank / Cavalry line (Squad 1)
    Spearman,
    OutriderCavalry,
    // Ranged & Magic line (Squad 2)
    Archer,
    Crossbowman,
    StormMage,
}

pub const ALL_TROOP_TYPES: [TroopType; 8] = [
    TroopType::Militia,
    TroopType::Shieldbearer,
    TroopType::VanguardKnight,
    TroopType::Spearman,
    TroopType::OutriderCavalry,
    TroopType::Archer,
    TroopType::Crossbowman,
    TroopType::StormMage,
];

#[derive(Debug, Clone, Copy)]
pub struct TroopStats {
    pub max_hp: f32,
    pub damage: f32,
    pub speed: f32,
    pub attack_range: f32,
    pub attack_cooldown: f32,
    pub daily_wage: i32,
    pub recruit_cost: i32,
    pub upgrade_cost: i32,
    pub squad_group: usize, // 0 = Infantry, 1 = Flank/Cavalry, 2 = Ranged/Magic
}

impl TroopType {
    pub const fn index(self) -> usize {
        match self {
            Self::Militia => 0,
            Self::Shieldbearer => 1,
            Self::VanguardKnight => 2,
            Self::Spearman => 3,
            Self::OutriderCavalry => 4,
            Self::Archer => 5,
            Self::Crossbowman => 6,
            Self::StormMage => 7,
        }
    }

    pub const fn stats(self) -> TroopStats {
        match self {
            Self::Militia => TroopStats {
                max_hp: 65.0,
                damage: 9.0,
                speed: 3.6,
                attack_range: 1.85,
                attack_cooldown: 1.20,
                daily_wage: 1,
                recruit_cost: 18,
                upgrade_cost: 28,
                squad_group: 0,
            },
            Self::Shieldbearer => TroopStats {
                max_hp: 95.0,
                damage: 12.0,
                speed: 3.5,
                attack_range: 1.85,
                attack_cooldown: 1.15,
                daily_wage: 2,
                recruit_cost: 36,
                upgrade_cost: 55,
                squad_group: 0,
            },
            Self::VanguardKnight => TroopStats {
                max_hp: 135.0,
                damage: 17.0,
                speed: 3.8,
                attack_range: 2.0,
                attack_cooldown: 1.05,
                daily_wage: 4,
                recruit_cost: 75,
                upgrade_cost: 0,
                squad_group: 0,
            },
            Self::Spearman => TroopStats {
                max_hp: 68.0,
                damage: 14.0,
                speed: 4.3,
                attack_range: 2.2,
                attack_cooldown: 1.10,
                daily_wage: 2,
                recruit_cost: 28,
                upgrade_cost: 48,
                squad_group: 1,
            },
            Self::OutriderCavalry => TroopStats {
                max_hp: 100.0,
                damage: 19.0,
                speed: 6.2,
                attack_range: 2.2,
                attack_cooldown: 1.05,
                daily_wage: 4,
                recruit_cost: 68,
                upgrade_cost: 0,
                squad_group: 1,
            },
            Self::Archer => TroopStats {
                max_hp: 50.0,
                damage: 13.0,
                speed: 4.0,
                attack_range: 11.5,
                attack_cooldown: 1.45,
                daily_wage: 2,
                recruit_cost: 30,
                upgrade_cost: 45,
                squad_group: 2,
            },
            Self::Crossbowman => TroopStats {
                max_hp: 62.0,
                damage: 21.0,
                speed: 3.6,
                attack_range: 13.0,
                attack_cooldown: 1.80,
                daily_wage: 3,
                recruit_cost: 58,
                upgrade_cost: 0,
                squad_group: 2,
            },
            Self::StormMage => TroopStats {
                max_hp: 56.0,
                damage: 24.0,
                speed: 3.8,
                attack_range: 10.5,
                attack_cooldown: 1.60,
                daily_wage: 5,
                recruit_cost: 70,
                upgrade_cost: 0,
                squad_group: 2,
            },
        }
    }

    pub const fn is_ranged(self) -> bool {
        matches!(self, Self::Archer | Self::Crossbowman | Self::StormMage)
    }

    pub const fn is_mounted(self) -> bool {
        matches!(self, Self::OutriderCavalry)
    }

    pub const fn next_upgrade(self) -> Option<TroopType> {
        match self {
            Self::Militia => Some(Self::Shieldbearer),
            Self::Shieldbearer => Some(Self::VanguardKnight),
            Self::Spearman => Some(Self::OutriderCavalry),
            Self::Archer => Some(Self::Crossbowman),
            _ => None,
        }
    }

    pub const fn name_ru(self) -> &'static str {
        match self {
            Self::Militia => "Ополченец",
            Self::Shieldbearer => "Щитоносец",
            Self::VanguardKnight => "Рыцарь Авангарда",
            Self::Spearman => "Копейщик",
            Self::OutriderCavalry => "Всадник-разведчик",
            Self::Archer => "Лучник",
            Self::Crossbowman => "Арбалетчик",
            Self::StormMage => "Маг Бури",
        }
    }

    pub const fn name_en(self) -> &'static str {
        match self {
            Self::Militia => "Militia",
            Self::Shieldbearer => "Shieldbearer",
            Self::VanguardKnight => "Vanguard Knight",
            Self::Spearman => "Spearman",
            Self::OutriderCavalry => "Outrider Cavalry",
            Self::Archer => "Archer",
            Self::Crossbowman => "Crossbowman",
            Self::StormMage => "Storm Mage",
        }
    }
}

/// Counts of all 8 troop types in an army.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmyRoster {
    pub counts: [usize; 8],
}

impl ArmyRoster {
    pub fn starting_player_army() -> Self {
        let mut counts = [0; 8];
        counts[TroopType::Militia.index()] = 2;
        counts[TroopType::Shieldbearer.index()] = 3;
        counts[TroopType::Spearman.index()] = 3;
        counts[TroopType::OutriderCavalry.index()] = 1;
        counts[TroopType::Archer.index()] = 2;
        counts[TroopType::StormMage.index()] = 1;
        Self { counts }
    }

    pub fn enemy_warband(vanguard: usize, skirmishers: usize) -> Self {
        let mut counts = [0; 8];
        counts[TroopType::Shieldbearer.index()] = vanguard.saturating_sub(1);
        counts[TroopType::VanguardKnight.index()] = usize::from(vanguard > 0);
        counts[TroopType::Spearman.index()] = skirmishers / 2;
        counts[TroopType::Archer.index()] = skirmishers - (skirmishers / 2);
        Self { counts }
    }

    pub fn get(&self, kind: TroopType) -> usize {
        self.counts[kind.index()]
    }

    pub fn add(&mut self, kind: TroopType, amount: usize) {
        self.counts[kind.index()] += amount;
    }

    pub fn total(&self) -> usize {
        self.counts.iter().sum()
    }

    pub fn total_daily_wages(&self) -> i32 {
        ALL_TROOP_TYPES
            .iter()
            .map(|&t| (self.counts[t.index()] as i32) * t.stats().daily_wage)
            .sum()
    }

    pub fn upgrade_one(&mut self, from: TroopType) -> Option<(TroopType, i32)> {
        let to = from.next_upgrade()?;
        if self.counts[from.index()] == 0 {
            return None;
        }
        self.counts[from.index()] -= 1;
        self.counts[to.index()] += 1;
        Some((to, from.stats().upgrade_cost))
    }

    pub fn group_count(&self, group: usize) -> usize {
        ALL_TROOP_TYPES
            .iter()
            .filter(|t| t.stats().squad_group == group)
            .map(|t| self.counts[t.index()])
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_troop_types_and_upgrade_chains_work() {
        assert_eq!(ALL_TROOP_TYPES.len(), 8);
        let mut roster = ArmyRoster::starting_player_army();
        let before = roster.total();
        assert_eq!(before, 12);
        let (promoted, cost) = roster.upgrade_one(TroopType::Militia).expect("upgrade");
        assert_eq!(promoted, TroopType::Shieldbearer);
        assert!(cost > 0);
        assert_eq!(roster.total(), before);
        assert!(roster.total_daily_wages() > 0);
    }
}
