//! Versioned Save/Load system for EYDORA MVP 0.1.
//! Saves only deterministic campaign state (never GPU resources or local scene visuals).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::world_map::WorldMapSim;

pub const SAVE_FORMAT_VERSION: u32 = 1;
pub const DEFAULT_SAVE_PATH: &str = "eydora_save.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGame {
    pub version: u32,
    pub world: WorldMapSim,
}

impl SaveGame {
    pub fn from_world(world: &WorldMapSim) -> Self {
        Self {
            version: SAVE_FORMAT_VERSION,
            world: world.clone(),
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("Serialize error: {e}"))
    }

    pub fn from_json(data: &str) -> Result<Self, String> {
        let parsed: Self =
            serde_json::from_str(data).map_err(|e| format!("Deserialize error: {e}"))?;
        if parsed.version != SAVE_FORMAT_VERSION {
            return Err(format!(
                "Unsupported save version {} (expected {})",
                parsed.version, SAVE_FORMAT_VERSION
            ));
        }
        Ok(parsed)
    }

    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let json = self.to_json()?;
        std::fs::write(path, json).map_err(|e| format!("Write error: {e}"))
    }

    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self, String> {
        let data = std::fs::read_to_string(path).map_err(|e| format!("Read error: {e}"))?;
        Self::from_json(&data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::Discipline;
    use crate::shard::ShardApplication;

    #[test]
    fn save_and_load_roundtrip_preserves_campaign_shard_and_character() {
        let mut world = WorldMapSim::new();
        world.day = 7;
        world.player.gold = 999;
        world.player.character.train_discipline(Discipline::Warlord);
        world.complete_dungeon(true, 130.0);
        world.apply_shard_choice(ShardApplication::ForgeIntoWeapon);

        let save = SaveGame::from_world(&world);
        let json = save.to_json().expect("should serialize");
        let loaded = SaveGame::from_json(&json).expect("should deserialize");

        assert_eq!(loaded.version, SAVE_FORMAT_VERSION);
        assert_eq!(loaded.world.day, 7);
        assert_eq!(loaded.world.player.gold, 999);
        assert_eq!(loaded.world.player.character.warlord_rank, 1);
        assert_eq!(loaded.world.shard.location, world.shard.location);
    }
}
