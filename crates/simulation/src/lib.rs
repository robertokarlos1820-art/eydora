//! Headless, deterministic simulation layer for EYDORA.
//! Must never depend on Bevy or any rendering crate.

pub mod character;
pub mod combat;
pub mod command;
pub mod companions;
pub mod diplomacy;
pub mod quests;
pub mod save;
pub mod shard;
pub mod troops;
pub mod world_map;

use eydora_core::{EntityId, SimSeed};

/// Simple deterministic PRNG (SplitMix64) for reproducible procedural setups.
#[derive(Debug, Clone)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    pub fn new(seed: SimSeed) -> Self {
        Self { state: seed.0 }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Returns a float in [0.0, 1.0).
    pub fn next_f32(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32) / ((1u32 << 24) as f32)
    }
}

#[derive(Debug, Clone)]
pub struct SoldierSim {
    pub id: EntityId,
    pub position: [f32; 3],
    pub home_position: [f32; 3],
    pub yaw: f32,
    pub phase: f32,
    pub patrol_radius: f32,
    pub speed: f32,
}

#[derive(Debug, Clone)]
pub struct BattlefieldSim {
    pub seed: SimSeed,
    pub elapsed_secs: f32,
    pub soldiers: Vec<SoldierSim>,
}

impl BattlefieldSim {
    pub fn new(seed: SimSeed, unit_count: usize) -> Self {
        let mut rng = DeterministicRng::new(seed);
        let mut soldiers = Vec::with_capacity(unit_count);

        let cols = (unit_count as f32).sqrt().ceil().max(1.0) as usize;
        let spacing = 2.4_f32;

        for idx in 0..unit_count {
            let row = idx / cols;
            let col = idx % cols;
            let x = (col as f32 - (cols as f32 - 1.0) * 0.5) * spacing;
            let z = (row as f32) * spacing;
            let phase = rng.next_f32() * std::f32::consts::TAU;
            let patrol_radius = 0.35 + rng.next_f32() * 0.45;
            let speed = 1.2 + rng.next_f32() * 0.8;

            soldiers.push(SoldierSim {
                id: EntityId((idx as u64) + 1),
                position: [x, 0.0, z],
                home_position: [x, 0.0, z],
                yaw: 0.0,
                phase,
                patrol_radius,
                speed,
            });
        }

        Self {
            seed,
            elapsed_secs: 0.0,
            soldiers,
        }
    }

    /// Advance simulation by a fixed timestep in seconds.
    pub fn step(&mut self, dt: f32) {
        self.elapsed_secs += dt;
        let t = self.elapsed_secs;
        for soldier in &mut self.soldiers {
            let angle = t * soldier.speed + soldier.phase;
            let dx = angle.cos() * soldier.patrol_radius;
            let dz = angle.sin() * soldier.patrol_radius;
            soldier.position[0] = soldier.home_position[0] + dx;
            soldier.position[2] = soldier.home_position[2] + dz;
            soldier.yaw = -angle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battlefield_simulation_is_reproducible() {
        let seed = SimSeed(42);
        let mut sim_a = BattlefieldSim::new(seed, 40);
        let mut sim_b = BattlefieldSim::new(seed, 40);

        for _ in 0..120 {
            sim_a.step(1.0 / 60.0);
            sim_b.step(1.0 / 60.0);
        }

        assert_eq!(sim_a.soldiers.len(), 40);
        for (a, b) in sim_a.soldiers.iter().zip(sim_b.soldiers.iter()) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.position, b.position);
            assert_eq!(a.yaw, b.yaw);
        }
    }

    #[test]
    fn battlefield_supports_all_prototype_a_group_sizes() {
        for count in [0, 10, 20, 40, 80] {
            let sim = BattlefieldSim::new(SimSeed::default(), count);
            assert_eq!(sim.soldiers.len(), count);
        }
    }
}
