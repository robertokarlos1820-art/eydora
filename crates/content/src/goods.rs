//! 10 canonical trade goods for EYDORA MVP 0.1 (from 05_STRATEGY/WORLD_SIMULATION.md).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TradeGood {
    Grain,
    Meat,
    Fish,
    Timber,
    Stone,
    Iron,
    Bronze,
    Leather,
    Cloth,
    Herbs,
}

pub const ALL_TRADE_GOODS: [TradeGood; 10] = [
    TradeGood::Grain,
    TradeGood::Meat,
    TradeGood::Fish,
    TradeGood::Timber,
    TradeGood::Stone,
    TradeGood::Iron,
    TradeGood::Bronze,
    TradeGood::Leather,
    TradeGood::Cloth,
    TradeGood::Herbs,
];

impl TradeGood {
    pub const fn index(self) -> usize {
        match self {
            Self::Grain => 0,
            Self::Meat => 1,
            Self::Fish => 2,
            Self::Timber => 3,
            Self::Stone => 4,
            Self::Iron => 5,
            Self::Bronze => 6,
            Self::Leather => 7,
            Self::Cloth => 8,
            Self::Herbs => 9,
        }
    }

    pub const fn base_price(self) -> i32 {
        match self {
            Self::Grain => 14,
            Self::Meat => 22,
            Self::Fish => 18,
            Self::Timber => 16,
            Self::Stone => 20,
            Self::Iron => 34,
            Self::Bronze => 30,
            Self::Leather => 24,
            Self::Cloth => 28,
            Self::Herbs => 26,
        }
    }

    pub const fn name_en(self) -> &'static str {
        match self {
            Self::Grain => "Grain",
            Self::Meat => "Meat",
            Self::Fish => "Fish",
            Self::Timber => "Timber",
            Self::Stone => "Stone",
            Self::Iron => "Iron",
            Self::Bronze => "Bronze",
            Self::Leather => "Leather",
            Self::Cloth => "Cloth",
            Self::Herbs => "Herbs",
        }
    }

    pub const fn name_ru(self) -> &'static str {
        match self {
            Self::Grain => "Зерно",
            Self::Meat => "Мясо",
            Self::Fish => "Рыба",
            Self::Timber => "Древесина",
            Self::Stone => "Камень",
            Self::Iron => "Железо",
            Self::Bronze => "Бронза",
            Self::Leather => "Кожа",
            Self::Cloth => "Ткани",
            Self::Herbs => "Травы",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_trade_goods_have_distinct_indices_and_positive_prices() {
        assert_eq!(ALL_TRADE_GOODS.len(), 10);
        for (i, g) in ALL_TRADE_GOODS.iter().enumerate() {
            assert_eq!(g.index(), i);
            assert!(g.base_price() > 0);
        }
    }
}
