use crate::achievements::AchievementId;
use crate::entities::{
    Enemy, EnemyIntent, EnemyKind, EventSfx, FloatingNote, Intent, Pickup, PickupKind, Player, Pos,
    Tile, UpgradeChoice, VisualBeam, GRID_H, GRID_W,
};
use crate::i18n::Lang;
use crate::rules::{Behavior, KernelMatrix, Subject};

pub const MAX_SECTORS: u32 = 8;

#[derive(Debug, Clone)]
pub struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    pub fn range_i32(&mut self, min_inclusive: i32, max_exclusive: i32) -> i32 {
        if max_exclusive <= min_inclusive {
            return min_inclusive;
        }
        let span = (max_exclusive - min_inclusive) as u64;
        min_inclusive + (self.next_u64() % span) as i32
    }

    pub fn chance(&mut self, percent: u32) -> bool {
        (self.next_u64() % 100) < u64::from(percent)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunPhase {
    Title,
    Playing,
    UpgradeDraft,
    GameOver,
    Victory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerAction {
    Move(i32, i32),
    Shoot(i32, i32),
    Wait,
}

#[derive(Debug, Clone)]
pub struct GameState {
    pub phase: RunPhase,
    pub seed: u64,
    pub rng: XorShift64,
    pub sector: u32,
    pub turn: u32,
    pub score: u32,
    pub grid: [[Tile; GRID_W]; GRID_H],
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub pickups: Vec<Pickup>,
    pub kernel: KernelMatrix,
    pub upgrade_choices: Vec<UpgradeChoice>,
    pub logs: Vec<String>,
    pub sfx_queue: Vec<EventSfx>,
    pub beams: Vec<VisualBeam>,
    pub notes: Vec<FloatingNote>,
    pub newly_unlocked_achievements: Vec<AchievementId>,
    pub sector_took_damage: bool,
    pub hacks_used_this_run: u32,
    next_enemy_id: u32,
}

impl GameState {
    pub fn new_run(seed: u64, lang: Lang) -> Self {
        let mut state = Self {
            phase: RunPhase::Playing,
            seed,
            rng: XorShift64::new(seed),
            sector: 1,
            turn: 1,
            score: 0,
            grid: [[Tile::Floor; GRID_W]; GRID_H],
            player: Player::default(),
            enemies: Vec::new(),
            pickups: Vec::new(),
            kernel: KernelMatrix::default_boot(),
            upgrade_choices: Vec::new(),
            logs: Vec::new(),
            sfx_queue: Vec::new(),
            beams: Vec::new(),
            notes: Vec::new(),
            newly_unlocked_achievements: Vec::new(),
            sector_took_damage: false,
            hacks_used_this_run: 0,
            next_enemy_id: 1,
        };
        state.generate_sector(lang);
        state.push_log(
            lang.tr(
                "INTRUSION INICIADA. REESCRIBE EL KERNEL PARA SOBREVIVIR.",
                "INTRUSION STARTED. REWRITE THE KERNEL TO SURVIVE.",
            )
            .to_string(),
        );
        state
    }

    pub fn push_log(&mut self, msg: String) {
        self.logs.push(msg);
        if self.logs.len() > 8 {
            self.logs.remove(0);
        }
    }

    fn trigger_achievement(&mut self, id: AchievementId) {
        if !self.newly_unlocked_achievements.contains(&id) {
            self.newly_unlocked_achievements.push(id);
        }
    }

    pub fn tile_at(&self, pos: Pos) -> Tile {
        if !pos.in_bounds() {
            return Tile::Wall;
        }
        self.grid[pos.y as usize][pos.x as usize]
    }

    pub fn set_tile(&mut self, pos: Pos, tile: Tile) {
        if pos.in_bounds() {
            self.grid[pos.y as usize][pos.x as usize] = tile;
        }
    }

    pub fn is_walkable(&self, pos: Pos) -> bool {
        if !pos.in_bounds() {
            return false;
        }
        match self.tile_at(pos) {
            Tile::Wall => self.kernel.behavior_of(Subject::Walls) == Behavior::PhaseGhost,
            _ => true,
        }
    }

    pub fn enemy_index_at(&self, pos: Pos) -> Option<usize> {
        self.enemies.iter().position(|e| e.hp > 0 && e.pos == pos)
    }

    pub fn is_occupied(&self, pos: Pos) -> bool {
        self.player.pos == pos || self.enemy_index_at(pos).is_some()
    }

    pub fn generate_sector(&mut self, lang: Lang) {
        self.grid = [[Tile::Floor; GRID_W]; GRID_H];
        self.enemies.clear();
        self.pickups.clear();
        self.beams.clear();
        self.notes.clear();
        self.sector_took_damage = false;

        let start = Pos::new(1, GRID_H as i32 - 2);
        let exit = Pos::new(GRID_W as i32 - 2, 1);
        self.player.pos = start;
        self.player.facing = (1, 0);
        self.set_tile(exit, Tile::ExitLocked);

        // Carve a guaranteed safe corridor between start and exit so no sector is ever soft-locked
        let mut safe_path = Vec::new();
        let mut cur = start;
        safe_path.push(cur);
        while cur != exit {
            let move_x = if cur.x == exit.x {
                false
            } else if cur.y == exit.y {
                true
            } else {
                self.rng.chance(50)
            };
            if move_x {
                cur.x += if exit.x > cur.x { 1 } else { -1 };
            } else {
                cur.y += if exit.y > cur.y { 1 } else { -1 };
            }
            safe_path.push(cur);
        }

        // Place tactical walls and plasma pools off the guaranteed safe path
        let wall_count = 10 + (self.sector.min(5) as usize);
        let plasma_count = 5 + (self.sector.min(6) as usize);

        for _ in 0..wall_count {
            let p = Pos::new(
                self.rng.range_i32(0, GRID_W as i32),
                self.rng.range_i32(0, GRID_H as i32),
            );
            if !safe_path.contains(&p) && p.manhattan(start) > 1 && p != exit {
                self.set_tile(p, Tile::Wall);
            }
        }

        for _ in 0..plasma_count {
            let p = Pos::new(
                self.rng.range_i32(0, GRID_W as i32),
                self.rng.range_i32(0, GRID_H as i32),
            );
            if !safe_path.contains(&p)
                && p.manhattan(start) > 1
                && p != exit
                && self.tile_at(p) == Tile::Floor
            {
                self.set_tile(p, Tile::Plasma);
            }
        }

        // Spawn Enemies scaled by sector
        let is_boss_sector = self.sector == 4 || self.sector == MAX_SECTORS;
        if is_boss_sector {
            let boss_pos = Pos::new(GRID_W as i32 - 3, 2);
            self.set_tile(boss_pos, Tile::Floor);
            self.spawn_enemy(EnemyKind::Overlord, boss_pos);
        }

        let enemy_budget = 2 + self.sector.min(6);
        let mut attempts = 0;
        let mut spawned = 0;
        while spawned < enemy_budget && attempts < 120 {
            attempts += 1;
            let p = Pos::new(
                self.rng.range_i32(0, GRID_W as i32),
                self.rng.range_i32(0, GRID_H as i32),
            );
            if self.tile_at(p) != Tile::Floor
                || p.manhattan(start) < 3
                || p == exit
                || self.is_occupied(p)
            {
                continue;
            }
            let roll = self.rng.range_i32(0, 100);
            let kind = if self.sector >= 3 && roll < 25 {
                EnemyKind::Warden
            } else if roll < 60 {
                EnemyKind::Sentinel
            } else {
                EnemyKind::Turret
            };
            self.spawn_enemy(kind, p);
            spawned += 1;
        }

        // Place Data Cores (+RAM), MedPatch, and rare Exploit Chips
        let core_count = 2 + (self.sector % 2);
        for _ in 0..core_count {
            if let Some(p) = self.random_free_floor() {
                self.pickups.push(Pickup {
                    pos: p,
                    kind: PickupKind::DataCore,
                });
            }
        }
        if self.player.hp < self.player.max_hp || self.rng.chance(55) {
            if let Some(p) = self.random_free_floor() {
                self.pickups.push(Pickup {
                    pos: p,
                    kind: PickupKind::MedPatch,
                });
            }
        }

        let rare_pool = [
            Behavior::HuntEnemies,
            Behavior::VolatileBomb,
            Behavior::GravityPull,
            Behavior::SelfDamage,
            Behavior::FreezeStun,
        ];
        let locked_rares: Vec<Behavior> = rare_pool
            .into_iter()
            .filter(|b| !self.kernel.unlocked_behaviors.contains(b))
            .collect();
        if !locked_rares.is_empty() {
            let idx = self.rng.range_i32(0, locked_rares.len() as i32) as usize;
            if let Some(p) = self.random_free_floor() {
                self.pickups.push(Pickup {
                    pos: p,
                    kind: PickupKind::ExploitChip(locked_rares[idx]),
                });
            }
        }

        self.kernel.tick_locks();
        self.push_log(format!(
            "{} {}/{} — {} {}",
            lang.tr("SECTOR", "SECTOR"),
            self.sector,
            MAX_SECTORS,
            self.enemies.len(),
            lang.tr("PROCESOS HOSTILES", "HOSTILE DAEMONS")
        ));
    }

    fn random_free_floor(&mut self) -> Option<Pos> {
        for _ in 0..80 {
            let p = Pos::new(
                self.rng.range_i32(0, GRID_W as i32),
                self.rng.range_i32(0, GRID_H as i32),
            );
            if self.tile_at(p) == Tile::Floor
                && !self.is_occupied(p)
                && !self.pickups.iter().any(|pk| pk.pos == p)
            {
                return Some(p);
            }
        }
        None
    }

    pub fn spawn_enemy(&mut self, kind: EnemyKind, pos: Pos) -> u32 {
        let id = self.next_enemy_id;
        self.next_enemy_id += 1;
        let max_hp = kind.max_hp(self.sector);
        self.enemies.push(Enemy {
            id,
            kind,
            pos,
            hp: max_hp,
            max_hp,
            stunned: 0,
        });
        id
    }

    pub fn effective_hack_cost(&self, behavior: Behavior) -> i32 {
        (behavior.ram_cost() - self.player.hack_discount).max(1)
    }

    /// Rewrites a Kernel Rule Slot in real time (0 turns spent!).
    pub fn hack_rule(
        &mut self,
        slot_index: usize,
        new_behavior: Behavior,
        lang: Lang,
    ) -> Result<(), &'static str> {
        if self.phase != RunPhase::Playing {
            return Err("NOT_PLAYING");
        }
        if slot_index >= self.kernel.slots.len() {
            return Err("INVALID_SLOT");
        }
        let slot = self.kernel.slots[slot_index];
        if slot.locked_turns > 0 {
            return Err("SLOT_LOCKED");
        }
        if slot.behavior == new_behavior {
            return Err("SAME_RULE");
        }
        if !slot.subject.allowed_behaviors().contains(&new_behavior) {
            return Err("INCOMPATIBLE_BEHAVIOR");
        }
        if !self.kernel.unlocked_behaviors.contains(&new_behavior) {
            return Err("CHIP_LOCKED");
        }
        let cost = self.effective_hack_cost(new_behavior);
        if self.player.ram < cost {
            return Err("LOW_RAM");
        }

        self.player.ram -= cost;
        self.kernel.slots[slot_index].behavior = new_behavior;
        self.hacks_used_this_run += 1;
        self.sfx_queue.push(EventSfx::HackRule);

        self.trigger_achievement(AchievementId::FirstHack);
        if self.kernel.active_hack_count() >= 4 {
            self.trigger_achievement(AchievementId::KernelMaster);
        }

        self.push_log(format!(
            "PATCH >> [{} => {}] (-{} RAM)",
            slot.subject.label(lang),
            new_behavior.label(lang),
            cost
        ));

        // Emergent Crush Check: Solidifying walls while an enemy is phased inside crushes them!
        if slot.subject == Subject::Walls && new_behavior == Behavior::SolidBlock {
            for i in 0..self.enemies.len() {
                let epos = self.enemies[i].pos;
                if self.tile_at(epos) == Tile::Wall && self.enemies[i].hp > 0 {
                    self.enemies[i].hp -= 6;
                    self.notes.push(FloatingNote {
                        pos: epos,
                        text: "CRUSH -6".to_string(),
                        is_good: true,
                    });
                    self.sfx_queue.push(EventSfx::Explosion);
                }
            }
            self.cleanup_dead_enemies(lang);
        }

        Ok(())
    }

    /// Computes live enemy telegraphs under the current Kernel Rules.
    pub fn compute_enemy_intents(&self) -> Vec<EnemyIntent> {
        let mut out = Vec::new();
        let sentinel_rule = self.kernel.behavior_of(Subject::Sentinels);
        let turret_rule = self.kernel.behavior_of(Subject::Turrets);

        for enemy in &self.enemies {
            if enemy.hp <= 0 {
                continue;
            }
            if enemy.stunned > 0 {
                out.push(EnemyIntent {
                    enemy_id: enemy.id,
                    from: enemy.pos,
                    intent: Intent::Stunned,
                    betrayed: false,
                });
                continue;
            }

            match enemy.kind {
                EnemyKind::Sentinel | EnemyKind::Warden => match sentinel_rule {
                    Behavior::FreezeStun => out.push(EnemyIntent {
                        enemy_id: enemy.id,
                        from: enemy.pos,
                        intent: Intent::Stunned,
                        betrayed: false,
                    }),
                    Behavior::FleePanic => {
                        let next = self.best_step_away(enemy.pos, self.player.pos);
                        let intent = if next != enemy.pos {
                            Intent::MoveTo(next)
                        } else {
                            Intent::Idle
                        };
                        out.push(EnemyIntent {
                            enemy_id: enemy.id,
                            from: enemy.pos,
                            intent,
                            betrayed: false,
                        });
                    }
                    Behavior::HuntEnemies => {
                        if let Some(target_pos) = self.nearest_other_enemy(enemy.id, enemy.pos) {
                            let intent = if enemy.pos.manhattan(target_pos) == 1 {
                                Intent::MeleeAttack(target_pos)
                            } else {
                                let step = self.best_step_toward(enemy.pos, target_pos);
                                if step != enemy.pos {
                                    Intent::MoveTo(step)
                                } else {
                                    Intent::Idle
                                }
                            };
                            out.push(EnemyIntent {
                                enemy_id: enemy.id,
                                from: enemy.pos,
                                intent,
                                betrayed: true,
                            });
                        } else {
                            out.push(EnemyIntent {
                                enemy_id: enemy.id,
                                from: enemy.pos,
                                intent: Intent::Idle,
                                betrayed: true,
                            });
                        }
                    }
                    _ => {
                        let intent = if enemy.pos.manhattan(self.player.pos) == 1 {
                            Intent::MeleeAttack(self.player.pos)
                        } else {
                            let step = self.best_step_toward(enemy.pos, self.player.pos);
                            if step != enemy.pos {
                                Intent::MoveTo(step)
                            } else {
                                Intent::Idle
                            }
                        };
                        out.push(EnemyIntent {
                            enemy_id: enemy.id,
                            from: enemy.pos,
                            intent,
                            betrayed: false,
                        });
                    }
                },
                EnemyKind::Turret | EnemyKind::Overlord => match turret_rule {
                    Behavior::FreezeStun => out.push(EnemyIntent {
                        enemy_id: enemy.id,
                        from: enemy.pos,
                        intent: Intent::Stunned,
                        betrayed: false,
                    }),
                    Behavior::SelfDamage => out.push(EnemyIntent {
                        enemy_id: enemy.id,
                        from: enemy.pos,
                        intent: Intent::SelfOverload,
                        betrayed: false,
                    }),
                    _ => {
                        if let Some((dir, end)) = self.cardinal_los_to_player(enemy.pos) {
                            out.push(EnemyIntent {
                                enemy_id: enemy.id,
                                from: enemy.pos,
                                intent: Intent::LaserLine { dir, end },
                                betrayed: false,
                            });
                        } else if enemy.kind == EnemyKind::Overlord {
                            let step = self.best_step_toward(enemy.pos, self.player.pos);
                            let intent = if step != enemy.pos {
                                Intent::MoveTo(step)
                            } else {
                                Intent::Idle
                            };
                            out.push(EnemyIntent {
                                enemy_id: enemy.id,
                                from: enemy.pos,
                                intent,
                                betrayed: false,
                            });
                        } else {
                            out.push(EnemyIntent {
                                enemy_id: enemy.id,
                                from: enemy.pos,
                                intent: Intent::Idle,
                                betrayed: false,
                            });
                        }
                    }
                },
            }
        }
        out
    }

    fn nearest_other_enemy(&self, self_id: u32, from: Pos) -> Option<Pos> {
        self.enemies
            .iter()
            .filter(|e| e.hp > 0 && e.id != self_id)
            .min_by_key(|e| from.manhattan(e.pos))
            .map(|e| e.pos)
    }

    fn best_step_toward(&self, from: Pos, target: Pos) -> Pos {
        let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        let mut best = from;
        let mut best_dist = from.manhattan(target);
        for (dx, dy) in dirs {
            let cand = from.offset(dx, dy);
            if cand == target || (self.is_walkable(cand) && !self.is_occupied(cand)) {
                let d = cand.manhattan(target);
                if d < best_dist {
                    best_dist = d;
                    best = cand;
                }
            }
        }
        best
    }

    fn best_step_away(&self, from: Pos, threat: Pos) -> Pos {
        let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        let mut best = from;
        let mut best_dist = from.manhattan(threat);
        for (dx, dy) in dirs {
            let cand = from.offset(dx, dy);
            if self.is_walkable(cand) && !self.is_occupied(cand) {
                let d = cand.manhattan(threat);
                if d > best_dist {
                    best_dist = d;
                    best = cand;
                }
            }
        }
        best
    }

    fn cardinal_los_to_player(&self, from: Pos) -> Option<((i32, i32), Pos)> {
        let dx = (self.player.pos.x - from.x).signum();
        let dy = (self.player.pos.y - from.y).signum();
        if (dx == 0 && dy == 0) || (dx != 0 && dy != 0) {
            return None;
        }
        let walls_ghost = self.kernel.behavior_of(Subject::Walls) == Behavior::PhaseGhost;
        let mut cur = from.offset(dx, dy);
        while cur.in_bounds() {
            if self.tile_at(cur) == Tile::Wall && !walls_ghost {
                return None;
            }
            if cur == self.player.pos {
                return Some(((dx, dy), cur));
            }
            if self.enemy_index_at(cur).is_some() {
                return None;
            }
            cur = cur.offset(dx, dy);
        }
        None
    }

    pub fn perform_action(&mut self, action: PlayerAction, lang: Lang) {
        if self.phase != RunPhase::Playing {
            return;
        }
        self.beams.clear();
        self.notes.clear();

        let turn_consumed = match action {
            PlayerAction::Move(dx, dy) => self.handle_player_move(dx, dy, lang),
            PlayerAction::Shoot(dx, dy) => {
                self.player.facing = (dx, dy);
                self.fire_laser(self.player.pos, (dx, dy), self.player.weapon_dmg, true, lang);
                true
            }
            PlayerAction::Wait => {
                let gain = (self.player.max_ram - self.player.ram).min(2);
                self.player.ram += gain;
                self.notes.push(FloatingNote {
                    pos: self.player.pos,
                    text: format!("+{} RAM", gain.max(1)),
                    is_good: true,
                });
                true
            }
        };

        if !turn_consumed || self.phase != RunPhase::Playing {
            return;
        }

        self.cleanup_dead_enemies(lang);
        if self.check_exit_entered(lang) {
            return;
        }

        self.advance_world_turn(lang);
    }

    fn handle_player_move(&mut self, dx: i32, dy: i32, lang: Lang) -> bool {
        if dx == 0 && dy == 0 {
            return false;
        }
        self.player.facing = (dx, dy);
        let dest = self.player.pos.offset(dx, dy);
        if !dest.in_bounds() {
            return false;
        }

        // Melee cyber-strike if moving into an enemy
        if let Some(eidx) = self.enemy_index_at(dest) {
            let dmg = self.player.weapon_dmg;
            self.enemies[eidx].hp -= dmg;
            self.sfx_queue.push(EventSfx::Damage);
            self.notes.push(FloatingNote {
                pos: dest,
                text: format!("-{} HP", dmg),
                is_good: true,
            });
            return true;
        }

        // Touching a wall when WALLS => HEAL_PULSE heals the player!
        if self.tile_at(dest) == Tile::Wall {
            let wall_rule = self.kernel.behavior_of(Subject::Walls);
            if wall_rule == Behavior::HealPulse {
                self.heal_player(2);
                return true;
            } else if wall_rule != Behavior::PhaseGhost {
                return false;
            }
        }

        self.player.pos = dest;
        self.sfx_queue.push(EventSfx::Move);

        if self.tile_at(dest) == Tile::Wall {
            self.trigger_achievement(AchievementId::WallWalker);
        }

        // Collect pickups on destination
        if let Some(pidx) = self.pickups.iter().position(|pk| pk.pos == dest) {
            let pickup = self.pickups.remove(pidx);
            self.sfx_queue.push(EventSfx::Pickup);
            match pickup.kind {
                PickupKind::DataCore => {
                    self.player.ram = (self.player.ram + 2).min(self.player.max_ram);
                    self.score += 50;
                    self.notes.push(FloatingNote {
                        pos: dest,
                        text: "+2 RAM".to_string(),
                        is_good: true,
                    });
                }
                PickupKind::MedPatch => {
                    self.heal_player(3);
                }
                PickupKind::ExploitChip(b) => {
                    self.kernel.unlock_behavior(b);
                    self.player.ram = (self.player.ram + 1).min(self.player.max_ram);
                    self.score += 100;
                    self.notes.push(FloatingNote {
                        pos: dest,
                        text: format!("CHIP: {}", b.label(lang)),
                        is_good: true,
                    });
                    self.push_log(format!(
                        "{}: [{}]",
                        lang.tr("NUEVO CHIP DESBLOQUEADO", "NEW EXPLOIT CHIP UNLOCKED"),
                        b.label(lang)
                    ));
                }
            }
        }

        true
    }

    fn fire_laser(
        &mut self,
        origin: Pos,
        dir: (i32, i32),
        base_dmg: i32,
        from_player: bool,
        lang: Lang,
    ) {
        self.sfx_queue.push(EventSfx::LaserShot);
        let wall_rule = self.kernel.behavior_of(Subject::Walls);
        let laser_rule = self.kernel.behavior_of(Subject::Lasers);
        let is_heal = laser_rule == Behavior::HealPulse;

        let mut cur = origin.offset(dir.0, dir.1);
        let mut last_pos = origin;

        while cur.in_bounds() {
            last_pos = cur;

            // Check wall interaction
            if self.tile_at(cur) == Tile::Wall {
                match wall_rule {
                    Behavior::PhaseGhost => {
                        // Laser passes straight through phased walls!
                    }
                    Behavior::VolatileBomb => {
                        self.beams.push(VisualBeam {
                            from: origin,
                            to: cur,
                            friendly: from_player,
                            heal: is_heal,
                        });
                        self.detonate_wall(cur, lang);
                        return;
                    }
                    Behavior::HealPulse => {
                        if from_player {
                            self.heal_player(2);
                        }
                        break;
                    }
                    _ => break,
                }
            }

            // Check unit hit
            if cur == self.player.pos && !from_player {
                self.beams.push(VisualBeam {
                    from: origin,
                    to: cur,
                    friendly: false,
                    heal: is_heal,
                });
                self.apply_laser_hit_on_player(origin, dir, base_dmg, laser_rule, lang);
                return;
            }

            if let Some(eidx) = self.enemy_index_at(cur) {
                self.beams.push(VisualBeam {
                    from: origin,
                    to: cur,
                    friendly: from_player,
                    heal: is_heal,
                });
                self.apply_laser_hit_on_enemy(origin, eidx, dir, base_dmg, from_player, laser_rule);
                return;
            }

            cur = cur.offset(dir.0, dir.1);
        }

        self.beams.push(VisualBeam {
            from: origin,
            to: last_pos,
            friendly: from_player,
            heal: is_heal,
        });
    }

    fn apply_laser_hit_on_player(
        &mut self,
        shooter_pos: Pos,
        dir: (i32, i32),
        base_dmg: i32,
        laser_rule: Behavior,
        lang: Lang,
    ) {
        match laser_rule {
            Behavior::HealPulse => {
                self.heal_player(2);
            }
            Behavior::SwapPlaces => {
                if let Some(eidx) = self.enemy_index_at(shooter_pos) {
                    let old_p = self.player.pos;
                    self.player.pos = shooter_pos;
                    self.enemies[eidx].pos = old_p;
                    self.notes.push(FloatingNote {
                        pos: self.player.pos,
                        text: "SWAP!".to_string(),
                        is_good: true,
                    });
                }
            }
            Behavior::Knockback => {
                self.damage_player(1, lang);
                self.push_player(dir, 2, lang);
            }
            _ => {
                self.damage_player(base_dmg, lang);
            }
        }
    }

    fn apply_laser_hit_on_enemy(
        &mut self,
        shooter_pos: Pos,
        eidx: usize,
        dir: (i32, i32),
        base_dmg: i32,
        from_player: bool,
        laser_rule: Behavior,
    ) {
        let target_pos = self.enemies[eidx].pos;
        match laser_rule {
            Behavior::HealPulse => {
                self.enemies[eidx].hp = (self.enemies[eidx].hp + 2).min(self.enemies[eidx].max_hp);
                self.sfx_queue.push(EventSfx::Heal);
                self.notes.push(FloatingNote {
                    pos: target_pos,
                    text: "+2 HP".to_string(),
                    is_good: false,
                });
            }
            Behavior::SwapPlaces => {
                if from_player {
                    let p_old = self.player.pos;
                    self.player.pos = target_pos;
                    self.enemies[eidx].pos = p_old;
                    self.enemies[eidx].stunned = self.enemies[eidx].stunned.max(1);
                    self.trigger_achievement(AchievementId::QuantumSwap);
                    self.notes.push(FloatingNote {
                        pos: p_old,
                        text: "SWAP!".to_string(),
                        is_good: true,
                    });
                } else if let Some(sidx) = self.enemy_index_at(shooter_pos) {
                    let a = self.enemies[sidx].pos;
                    self.enemies[sidx].pos = target_pos;
                    self.enemies[eidx].pos = a;
                }
            }
            Behavior::Knockback => {
                let dmg = (base_dmg - 1).max(1);
                self.enemies[eidx].hp -= dmg;
                self.sfx_queue.push(EventSfx::Damage);
                self.push_enemy(eidx, dir, 2);
            }
            _ => {
                self.enemies[eidx].hp -= base_dmg;
                self.sfx_queue.push(EventSfx::Damage);
                self.notes.push(FloatingNote {
                    pos: target_pos,
                    text: format!("-{} HP", base_dmg),
                    is_good: true,
                });
            }
        }
    }

    fn push_enemy(&mut self, eidx: usize, dir: (i32, i32), steps: i32) {
        for _ in 0..steps {
            if self.enemies[eidx].hp <= 0 {
                break;
            }
            let next = self.enemies[eidx].pos.offset(dir.0, dir.1);
            if !next.in_bounds() || !self.is_walkable(next) || self.is_occupied(next) {
                self.enemies[eidx].hp -= 2;
                self.notes.push(FloatingNote {
                    pos: self.enemies[eidx].pos,
                    text: "SLAM -2".to_string(),
                    is_good: true,
                });
                break;
            }
            self.enemies[eidx].pos = next;
        }
    }

    fn push_player(&mut self, dir: (i32, i32), steps: i32, lang: Lang) {
        for _ in 0..steps {
            let next = self.player.pos.offset(dir.0, dir.1);
            if !next.in_bounds() || !self.is_walkable(next) || self.is_occupied(next) {
                self.damage_player(1, lang);
                break;
            }
            self.player.pos = next;
        }
    }

    fn detonate_wall(&mut self, center: Pos, lang: Lang) {
        self.set_tile(center, Tile::Floor);
        self.sfx_queue.push(EventSfx::Explosion);
        self.trigger_achievement(AchievementId::VolatileBlast);
        self.notes.push(FloatingNote {
            pos: center,
            text: "BOOM!".to_string(),
            is_good: true,
        });

        for dy in -1..=1 {
            for dx in -1..=1 {
                let p = center.offset(dx, dy);
                if !p.in_bounds() {
                    continue;
                }
                if p == self.player.pos {
                    self.damage_player(3, lang);
                }
                if let Some(eidx) = self.enemy_index_at(p) {
                    self.enemies[eidx].hp -= 4;
                    self.notes.push(FloatingNote {
                        pos: p,
                        text: "-4 BLAST".to_string(),
                        is_good: true,
                    });
                }
            }
        }
    }

    fn advance_world_turn(&mut self, lang: Lang) {
        self.turn += 1;

        // 1. Plasma Field Phase
        self.apply_plasma_effects(lang);
        if self.phase != RunPhase::Playing {
            return;
        }

        // 2. Enemy Actions Phase
        let sentinel_rule = self.kernel.behavior_of(Subject::Sentinels);
        let turret_rule = self.kernel.behavior_of(Subject::Turrets);
        let enemy_ids: Vec<u32> = self.enemies.iter().map(|e| e.id).collect();

        for eid in enemy_ids {
            if self.phase != RunPhase::Playing {
                break;
            }
            let Some(idx) = self.enemies.iter().position(|e| e.id == eid && e.hp > 0) else {
                continue;
            };
            if self.enemies[idx].stunned > 0 {
                self.enemies[idx].stunned -= 1;
                continue;
            }

            let kind = self.enemies[idx].kind;
            let epos = self.enemies[idx].pos;
            let atk = kind.attack_power();

            match kind {
                EnemyKind::Sentinel | EnemyKind::Warden => match sentinel_rule {
                    Behavior::FreezeStun => {}
                    Behavior::FleePanic => {
                        let next = self.best_step_away(epos, self.player.pos);
                        self.enemies[idx].pos = next;
                    }
                    Behavior::HuntEnemies => {
                        if let Some(tpos) = self.nearest_other_enemy(eid, epos) {
                            if epos.manhattan(tpos) == 1 {
                                if let Some(tidx) = self.enemy_index_at(tpos) {
                                    self.enemies[tidx].hp -= atk;
                                    self.sfx_queue.push(EventSfx::Damage);
                                    self.trigger_achievement(AchievementId::CivilWar);
                                    self.notes.push(FloatingNote {
                                        pos: tpos,
                                        text: format!("BETRAY -{}", atk),
                                        is_good: true,
                                    });
                                }
                            } else {
                                let step = self.best_step_toward(epos, tpos);
                                if !self.is_occupied(step) {
                                    self.enemies[idx].pos = step;
                                }
                            }
                        }
                    }
                    _ => {
                        if epos.manhattan(self.player.pos) == 1 {
                            self.damage_player(atk, lang);
                            if kind == EnemyKind::Warden && self.phase == RunPhase::Playing {
                                let push_dir = (
                                    (self.player.pos.x - epos.x).signum(),
                                    (self.player.pos.y - epos.y).signum(),
                                );
                                self.push_player(push_dir, 1, lang);
                            }
                        } else {
                            let step = self.best_step_toward(epos, self.player.pos);
                            if !self.is_occupied(step) {
                                self.enemies[idx].pos = step;
                            }
                        }
                    }
                },
                EnemyKind::Turret | EnemyKind::Overlord => {
                    match turret_rule {
                        Behavior::FreezeStun => {}
                        Behavior::SelfDamage => {
                            self.enemies[idx].hp -= 2;
                            self.sfx_queue.push(EventSfx::Explosion);
                            self.notes.push(FloatingNote {
                                pos: epos,
                                text: "OVERLOAD -2".to_string(),
                                is_good: true,
                            });
                        }
                        Behavior::HealPulse => {
                            self.enemies[idx].hp =
                                (self.enemies[idx].hp + 1).min(self.enemies[idx].max_hp);
                        }
                        _ => {
                            if let Some((dir, _)) = self.cardinal_los_to_player(epos) {
                                self.fire_laser(epos, dir, atk, false, lang);
                            } else if kind == EnemyKind::Overlord {
                                let step = self.best_step_toward(epos, self.player.pos);
                                if !self.is_occupied(step) {
                                    self.enemies[idx].pos = step;
                                }
                            }
                        }
                    }

                    // Overlord Boss Mechanic: periodically locks a Kernel slot for 2 turns!
                    if kind == EnemyKind::Overlord
                        && self.turn % 3 == 0
                        && self
                            .enemies
                            .iter()
                            .any(|e| e.id == eid && e.hp > 0)
                    {
                        let slot_i = self.rng.range_i32(0, self.kernel.slots.len() as i32) as usize;
                        self.kernel.slots[slot_i].locked_turns = 2;
                        let subj = self.kernel.slots[slot_i].subject.label(lang);
                        self.push_log(format!(
                            "AEGIS_CORE >> {} [{}] (2T)!",
                            lang.tr("BLOQUEO DE REGLA", "LOCKED RULE"),
                            subj
                        ));
                    }
                }
            }
        }

        // 3. Cleanup, passive RAM regen & portal unlock check
        self.cleanup_dead_enemies(lang);
        self.kernel.tick_locks();
        if self.phase == RunPhase::Playing {
            self.player.ram = (self.player.ram + 1).min(self.player.max_ram);
            let _ = self.check_exit_entered(lang);
        }
    }

    fn apply_plasma_effects(&mut self, lang: Lang) {
        let plasma_rule = self.kernel.behavior_of(Subject::Plasma);

        // Gravity Pull pulls orthogonally adjacent units onto unoccupied Plasma tiles
        if plasma_rule == Behavior::GravityPull {
            for y in 0..GRID_H {
                for x in 0..GRID_W {
                    let p = Pos::new(x as i32, y as i32);
                    if self.tile_at(p) != Tile::Plasma || self.is_occupied(p) {
                        continue;
                    }
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let adj = p.offset(dx, dy);
                        if let Some(eidx) = self.enemy_index_at(adj) {
                            self.enemies[eidx].pos = p;
                            break;
                        }
                    }
                }
            }
        }

        // Apply active Plasma tile effect to Player
        if self.tile_at(self.player.pos) == Tile::Plasma {
            match plasma_rule {
                Behavior::BurnDamage => self.damage_player(2, lang),
                Behavior::HealPulse => {
                    let before = self.player.hp;
                    self.heal_player(2);
                    if self.player.hp > before {
                        self.trigger_achievement(AchievementId::PlasmaSpa);
                    }
                }
                Behavior::GravityPull => self.damage_player(1, lang),
                Behavior::FreezeStun => {}
                _ => {}
            }
        }

        // Apply active Plasma tile effect to Enemies
        for i in 0..self.enemies.len() {
            if self.enemies[i].hp <= 0 {
                continue;
            }
            let pos = self.enemies[i].pos;
            if self.tile_at(pos) == Tile::Plasma {
                match plasma_rule {
                    Behavior::BurnDamage => {
                        self.enemies[i].hp -= 2;
                        self.notes.push(FloatingNote {
                            pos,
                            text: "-2 PLASMA".to_string(),
                            is_good: true,
                        });
                    }
                    Behavior::HealPulse => {
                        self.enemies[i].hp =
                            (self.enemies[i].hp + 2).min(self.enemies[i].max_hp);
                    }
                    Behavior::GravityPull => {
                        self.enemies[i].hp -= 1;
                    }
                    Behavior::FreezeStun => {
                        self.enemies[i].stunned = self.enemies[i].stunned.max(1);
                    }
                    _ => {}
                }
            }
        }
    }

    fn heal_player(&mut self, amount: i32) {
        let old = self.player.hp;
        self.player.hp = (self.player.hp + amount).min(self.player.max_hp);
        let gained = self.player.hp - old;
        self.sfx_queue.push(EventSfx::Heal);
        self.notes.push(FloatingNote {
            pos: self.player.pos,
            text: format!("+{} HP", gained.max(1)),
            is_good: true,
        });
    }

    fn damage_player(&mut self, amount: i32, lang: Lang) {
        if amount <= 0 || self.phase != RunPhase::Playing {
            return;
        }
        self.player.hp -= amount;
        self.sector_took_damage = true;
        self.sfx_queue.push(EventSfx::Damage);
        self.notes.push(FloatingNote {
            pos: self.player.pos,
            text: format!("-{} HP", amount),
            is_good: false,
        });
        if self.player.hp <= 0 {
            self.player.hp = 0;
            self.phase = RunPhase::GameOver;
            self.sfx_queue.push(EventSfx::Defeat);
            self.push_log(
                lang.tr(
                    "PROCESO TERMINADO // CONEXION PERDIDA.",
                    "PROCESS TERMINATED // CONNECTION LOST.",
                )
                .to_string(),
            );
        }
    }

    fn cleanup_dead_enemies(&mut self, lang: Lang) {
        let mut boss_slain = false;
        let mut kills = 0u32;
        self.enemies.retain(|e| {
            if e.hp <= 0 {
                kills += 1;
                if e.kind == EnemyKind::Overlord {
                    boss_slain = true;
                }
                false
            } else {
                true
            }
        });

        if kills > 0 {
            self.score += kills * 100;
        }
        if boss_slain {
            self.score += 500;
            self.trigger_achievement(AchievementId::BossSlayer);
            self.push_log(
                lang.tr(
                    "NUCLEO_AEGIS DESTRUIDO! +500 PTS",
                    "AEGIS_CORE DESTROYED! +500 PTS",
                )
                .to_string(),
            );
        }

        if self.enemies.is_empty() {
            for y in 0..GRID_H {
                for x in 0..GRID_W {
                    if self.grid[y][x] == Tile::ExitLocked {
                        self.grid[y][x] = Tile::ExitOpen;
                        self.push_log(
                            lang.tr(
                                "SECTOR LIMPIO >> PORTAL DE SALIDA ABIERTO!",
                                "SECTOR CLEAR >> EXIT PORTAL UNLOCKED!",
                            )
                            .to_string(),
                        );
                    }
                }
            }
        }
    }

    fn check_exit_entered(&mut self, lang: Lang) -> bool {
        if self.tile_at(self.player.pos) == Tile::ExitOpen {
            if !self.sector_took_damage {
                self.trigger_achievement(AchievementId::Untouchable);
            }
            self.score += 200 * self.sector;
            if self.sector >= MAX_SECTORS {
                self.phase = RunPhase::Victory;
                self.sfx_queue.push(EventSfx::Victory);
                self.trigger_achievement(AchievementId::MainframeBreaker);
                self.push_log(
                    lang.tr(
                        "MAINFRAME AEGIS-9 HACKEADO! VICTORIA TOTAL!",
                        "AEGIS-9 MAINFRAME BREACHED! TOTAL VICTORY!",
                    )
                    .to_string(),
                );
            } else {
                self.prepare_upgrade_draft();
                self.phase = RunPhase::UpgradeDraft;
                self.sfx_queue.push(EventSfx::Victory);
            }
            return true;
        }
        false
    }

    fn prepare_upgrade_draft(&mut self) {
        let mut pool = vec![
            UpgradeChoice::MaxRamPlus2,
            UpgradeChoice::ReinforcedHull,
            UpgradeChoice::OverclockLaser,
        ];
        if self.player.hack_discount < 2 {
            pool.push(UpgradeChoice::ZeroDayDiscount);
        }
        for rare in [
            Behavior::HuntEnemies,
            Behavior::VolatileBomb,
            Behavior::GravityPull,
            Behavior::SelfDamage,
            Behavior::FreezeStun,
        ] {
            if !self.kernel.unlocked_behaviors.contains(&rare) {
                pool.push(UpgradeChoice::UnlockChip(rare));
            }
        }

        self.upgrade_choices.clear();
        while self.upgrade_choices.len() < 3 && !pool.is_empty() {
            let idx = self.rng.range_i32(0, pool.len() as i32) as usize;
            self.upgrade_choices.push(pool.remove(idx));
        }
    }

    pub fn choose_upgrade(&mut self, choice_index: usize, lang: Lang) {
        if self.phase != RunPhase::UpgradeDraft || choice_index >= self.upgrade_choices.len() {
            return;
        }
        let choice = self.upgrade_choices[choice_index];
        match choice {
            UpgradeChoice::MaxRamPlus2 => {
                self.player.max_ram += 2;
                self.player.ram = self.player.max_ram;
            }
            UpgradeChoice::ReinforcedHull => {
                self.player.max_hp += 3;
                self.player.hp = (self.player.hp + 5).min(self.player.max_hp);
            }
            UpgradeChoice::OverclockLaser => {
                self.player.weapon_dmg += 1;
            }
            UpgradeChoice::ZeroDayDiscount => {
                self.player.hack_discount = (self.player.hack_discount + 1).min(2);
            }
            UpgradeChoice::UnlockChip(b) => {
                self.kernel.unlock_behavior(b);
                self.player.ram = self.player.max_ram;
            }
        }

        self.sector += 1;
        self.phase = RunPhase::Playing;
        self.generate_sector(lang);
    }
}
