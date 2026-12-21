//! Core identifiers, reproducible seeds, and shared data types for EYDORA.
//! Zero rendering dependencies by architectural invariant.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SimSeed(pub u64);

impl Default for SimSeed {
    fn default() -> Self {
        Self(0xE7D0_0A00_0000_0001)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerformanceProfile {
    Survival,
    Potato,
    Low,
    Medium,
    High,
    Ultra,
}

impl PerformanceProfile {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Survival => "Survival",
            Self::Potato => "Potato",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Ultra => "Ultra",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitCountPreset {
    Zero,
    Ten,
    Twenty,
    Forty,
    Eighty,
}

impl UnitCountPreset {
    pub const fn count(self) -> usize {
        match self {
            Self::Zero => 0,
            Self::Ten => 10,
            Self::Twenty => 20,
            Self::Forty => 40,
            Self::Eighty => 80,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_counts_match_prototype_a_spec() {
        assert_eq!(UnitCountPreset::Zero.count(), 0);
        assert_eq!(UnitCountPreset::Ten.count(), 10);
        assert_eq!(UnitCountPreset::Twenty.count(), 20);
        assert_eq!(UnitCountPreset::Forty.count(), 40);
        assert_eq!(UnitCountPreset::Eighty.count(), 80);
    }
}
