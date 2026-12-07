pub mod achievements;
pub mod engine;
pub mod entities;
pub mod i18n;
pub mod rules;
pub mod save;

#[cfg(test)]
mod tests {
    use crate::achievements::AchievementId;
    use crate::engine::{GameState, PlayerAction, RunPhase, MAX_SECTORS};
    use crate::entities::{EnemyKind, Intent, Pos, Tile, GRID_H, GRID_W};
    use crate::i18n::Lang;
    use crate::rules::Behavior;
    use crate::save::SaveData;

    fn clean_arena() -> GameState {
        let mut gs = GameState::new_run(42, Lang::En);
        gs.grid = [[Tile::Floor; GRID_W]; GRID_H];
        gs.enemies.clear();
        gs.pickups.clear();
        gs.player.pos = Pos::new(2, 4);
        gs.player.hp = 6;
        gs.player.max_hp = 10;
        gs.player.ram = 10;
        gs.player.max_ram = 10;
        gs
    }

    #[test]
    fn test_phase_ghost_and_solid_crush() {
        let mut gs = clean_arena();
        let wall_pos = Pos::new(3, 4);
        gs.set_tile(wall_pos, Tile::Wall);

        // Cannot walk into solid wall initially
        assert!(!gs.is_walkable(wall_pos));

        // Hack WALLS => PHASE_GHOST (slot 0)
        gs.hack_rule(0, Behavior::PhaseGhost, Lang::En).unwrap();
        assert!(gs.is_walkable(wall_pos));
        assert!(gs
            .newly_unlocked_achievements
            .contains(&AchievementId::FirstHack));

        // Walk right into the wall
        gs.perform_action(PlayerAction::Move(1, 0), Lang::En);
        assert_eq!(gs.player.pos, wall_pos);
        assert!(gs
            .newly_unlocked_achievements
            .contains(&AchievementId::WallWalker));

        // Move out, place an enemy inside the phased wall, then restore SOLID_BLOCK to crush it!
        gs.perform_action(PlayerAction::Move(1, 0), Lang::En);
        gs.spawn_enemy(EnemyKind::Sentinel, wall_pos);
        assert_eq!(gs.enemies.len(), 1);

        gs.hack_rule(0, Behavior::SolidBlock, Lang::En).unwrap();
        assert!(gs.enemies.is_empty(), "Enemy inside solidified wall must be crushed");
    }

    #[test]
    fn test_plasma_heal_pulse_rewrites_hazard() {
        let mut gs = clean_arena();
        let plasma_pos = Pos::new(3, 4);
        gs.set_tile(plasma_pos, Tile::Plasma);
        gs.player.hp = 5;

        // Default BurnDamage hurts player (-2 HP)
        gs.perform_action(PlayerAction::Move(1, 0), Lang::En);
        assert_eq!(gs.player.hp, 3);

        // Rewrite PLASMA => HEAL_PULSE (slot 1)
        gs.hack_rule(1, Behavior::HealPulse, Lang::En).unwrap();
        gs.perform_action(PlayerAction::Wait, Lang::En);
        assert_eq!(gs.player.hp, 5);
        assert!(gs
            .newly_unlocked_achievements
            .contains(&AchievementId::PlasmaSpa));
    }

    #[test]
    fn test_sentinel_civil_war_betrayal() {
        let mut gs = clean_arena();
        gs.kernel.unlock_behavior(Behavior::HuntEnemies);
        gs.player.pos = Pos::new(0, 0);

        let s1 = gs.spawn_enemy(EnemyKind::Sentinel, Pos::new(5, 5));
        let _t1 = gs.spawn_enemy(EnemyKind::Turret, Pos::new(5, 6));

        // Initially Sentinel wants to move toward Player (0,0)
        let intents_before = gs.compute_enemy_intents();
        let s1_before = intents_before.iter().find(|i| i.enemy_id == s1).unwrap();
        assert!(!s1_before.betrayed);

        // Hack SENTINELS => HUNT_ENEMIES (slot 2)
        gs.hack_rule(2, Behavior::HuntEnemies, Lang::En).unwrap();
        let intents_after = gs.compute_enemy_intents();
        let s1_after = intents_after.iter().find(|i| i.enemy_id == s1).unwrap();
        assert!(s1_after.betrayed);
        assert_eq!(s1_after.intent, Intent::MeleeAttack(Pos::new(5, 6)));

        // Advance turn: Sentinel attacks adjacent Turret!
        let turret_hp_before = gs.enemies[1].hp;
        gs.perform_action(PlayerAction::Wait, Lang::En);
        assert!(gs.enemies[1].hp < turret_hp_before);
        assert!(gs
            .newly_unlocked_achievements
            .contains(&AchievementId::CivilWar));
    }

    #[test]
    fn test_quantum_swap_laser_into_plasma() {
        let mut gs = clean_arena();
        let plasma_pos = Pos::new(2, 4);
        gs.player.pos = plasma_pos;
        gs.set_tile(plasma_pos, Tile::Plasma);
        let enemy_pos = Pos::new(6, 4);
        gs.spawn_enemy(EnemyKind::Warden, enemy_pos);

        // Hack LASERS => SWAP_PLACES (slot 4)
        gs.hack_rule(4, Behavior::SwapPlaces, Lang::En).unwrap();
        let warden_hp_before = gs.enemies[0].hp;

        // Shoot East at Warden: swaps player off Plasma and drops Warden onto Plasma!
        gs.perform_action(PlayerAction::Shoot(1, 0), Lang::En);
        assert_eq!(gs.player.pos, enemy_pos);
        assert_eq!(gs.enemies[0].pos, plasma_pos);
        assert!(gs.enemies[0].hp < warden_hp_before);
        assert!(gs
            .newly_unlocked_achievements
            .contains(&AchievementId::QuantumSwap));
    }

    #[test]
    fn test_volatile_bomb_wall_explosion() {
        let mut gs = clean_arena();
        gs.kernel.unlock_behavior(Behavior::VolatileBomb);
        let wall_pos = Pos::new(5, 4);
        gs.set_tile(wall_pos, Tile::Wall);
        gs.spawn_enemy(EnemyKind::Sentinel, Pos::new(5, 5));

        // Hack WALLS => VOLATILE_BOMB (slot 0)
        gs.hack_rule(0, Behavior::VolatileBomb, Lang::En).unwrap();
        gs.perform_action(PlayerAction::Shoot(1, 0), Lang::En);

        assert_eq!(gs.tile_at(wall_pos), Tile::Floor);
        assert!(gs.enemies.is_empty(), "Adjacent sentinel should die in 3x3 wall blast");
        assert!(gs
            .newly_unlocked_achievements
            .contains(&AchievementId::VolatileBlast));
    }

    #[test]
    fn test_enemy_turret_heals_player_when_lasers_hacked() {
        let mut gs = clean_arena();
        gs.player.pos = Pos::new(2, 4);
        gs.player.hp = 4;
        gs.spawn_enemy(EnemyKind::Turret, Pos::new(7, 4));

        // Hack LASERS => HEAL_PULSE (slot 4)
        gs.hack_rule(4, Behavior::HealPulse, Lang::En).unwrap();
        gs.perform_action(PlayerAction::Wait, Lang::En);

        assert_eq!(gs.player.hp, 6, "Turret laser must heal player +2 HP");
    }

    #[test]
    fn test_procgen_all_sectors_and_bosses() {
        let mut gs = GameState::new_run(2026, Lang::Es);
        for s in 1..=MAX_SECTORS {
            gs.sector = s;
            gs.generate_sector(Lang::Es);
            assert_eq!(gs.phase, RunPhase::Playing);
            assert!(!gs.enemies.is_empty());
            if s == 4 || s == MAX_SECTORS {
                assert!(
                    gs.enemies.iter().any(|e| e.kind == EnemyKind::Overlord),
                    "Sector {} must spawn AEGIS_CORE boss",
                    s
                );
            }
        }
    }

    #[test]
    fn test_save_data_json_roundtrip() {
        let mut save = SaveData {
            high_score: 4850,
            best_sector: 7,
            total_runs: 12,
            total_hacks: 64,
            unlocked_achievements: Vec::new(),
            lang: Lang::En,
            low_spec_mode: true,
            muted: false,
        };
        save.unlock_achievement(AchievementId::FirstHack);
        save.unlock_achievement(AchievementId::CivilWar);

        let json = save.to_json();
        let loaded = SaveData::from_json(&json);

        assert_eq!(loaded.high_score, 4850);
        assert_eq!(loaded.best_sector, 7);
        assert_eq!(loaded.total_runs, 12);
        assert_eq!(loaded.total_hacks, 64);
        assert_eq!(loaded.lang, Lang::En);
        assert!(loaded.low_spec_mode);
        assert!(!loaded.muted);
        assert_eq!(loaded.unlocked_achievements.len(), 2);
        assert!(loaded
            .unlocked_achievements
            .contains(&AchievementId::CivilWar));
    }
}
