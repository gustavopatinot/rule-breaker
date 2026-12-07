use crate::i18n::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Subject {
    Walls,
    Plasma,
    Sentinels,
    Turrets,
    Lasers,
}

impl Subject {
    pub const ALL: [Subject; 5] = [
        Subject::Walls,
        Subject::Plasma,
        Subject::Sentinels,
        Subject::Turrets,
        Subject::Lasers,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Subject::Walls => lang.tr("MUROS", "WALLS"),
            Subject::Plasma => lang.tr("PLASMA", "PLASMA"),
            Subject::Sentinels => lang.tr("CENTINELAS", "SENTINELS"),
            Subject::Turrets => lang.tr("TORRETAS", "TURRETS"),
            Subject::Lasers => lang.tr("LASERES", "LASERS"),
        }
    }

    pub fn allowed_behaviors(self) -> &'static [Behavior] {
        match self {
            Subject::Walls => &[
                Behavior::SolidBlock,
                Behavior::PhaseGhost,
                Behavior::VolatileBomb,
                Behavior::HealPulse,
            ],
            Subject::Plasma => &[
                Behavior::BurnDamage,
                Behavior::HealPulse,
                Behavior::GravityPull,
                Behavior::FreezeStun,
            ],
            Subject::Sentinels => &[
                Behavior::HuntPlayer,
                Behavior::HuntEnemies,
                Behavior::FleePanic,
                Behavior::FreezeStun,
            ],
            Subject::Turrets => &[
                Behavior::FireLasers,
                Behavior::HealPulse,
                Behavior::SelfDamage,
                Behavior::FreezeStun,
            ],
            Subject::Lasers => &[
                Behavior::LethalHit,
                Behavior::HealPulse,
                Behavior::SwapPlaces,
                Behavior::Knockback,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Behavior {
    // Wall behaviors
    SolidBlock,
    PhaseGhost,
    VolatileBomb,
    // Hazard / Field behaviors
    BurnDamage,
    GravityPull,
    // AI behaviors
    HuntPlayer,
    HuntEnemies,
    FleePanic,
    FireLasers,
    SelfDamage,
    // Projectile / Shared behaviors
    LethalHit,
    HealPulse,
    SwapPlaces,
    Knockback,
    FreezeStun,
}

impl Behavior {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Behavior::SolidBlock => lang.tr("BLOQUEO_SOLIDO", "SOLID_BLOCK"),
            Behavior::PhaseGhost => lang.tr("FASE_FANTASMA", "PHASE_GHOST"),
            Behavior::VolatileBomb => lang.tr("BOMBA_VOLATIL", "VOLATILE_BOMB"),
            Behavior::BurnDamage => lang.tr("QUEMADURA_2DMG", "BURN_2DMG"),
            Behavior::GravityPull => lang.tr("ATRACCION_GRAV", "GRAVITY_PULL"),
            Behavior::HuntPlayer => lang.tr("CAZAR_JUGADOR", "HUNT_PLAYER"),
            Behavior::HuntEnemies => lang.tr("CAZAR_ALIADOS", "HUNT_ENEMIES"),
            Behavior::FleePanic => lang.tr("HUIR_PANICO", "FLEE_PANIC"),
            Behavior::FireLasers => lang.tr("DISPARAR_LASER", "FIRE_LASERS"),
            Behavior::SelfDamage => lang.tr("SOBRECARGA_AUTO", "SELF_OVERLOAD"),
            Behavior::LethalHit => lang.tr("IMPACTO_LETAL", "LETHAL_HIT"),
            Behavior::HealPulse => lang.tr("PULSO_CURATIVO", "HEAL_PULSE"),
            Behavior::SwapPlaces => lang.tr("PERMUTAR_POS", "SWAP_PLACES"),
            Behavior::Knockback => lang.tr("EMPUJE_FUERZA", "KNOCKBACK_2"),
            Behavior::FreezeStun => lang.tr("CONGELAR_IA", "FREEZE_STUN"),
        }
    }

    pub fn description(self, lang: Lang) -> &'static str {
        match self {
            Behavior::SolidBlock => lang.tr("Bloquea paso y disparos", "Blocks movement & shots"),
            Behavior::PhaseGhost => lang.tr("Permite atravesar libremente", "Walk & shoot right through"),
            Behavior::VolatileBomb => lang.tr("Explota en area 3x3 al recibir disparo", "Explodes 3x3 when shot"),
            Behavior::BurnDamage => lang.tr("Inflige 2 DMG al pisar", "Deals 2 DMG when stepped on"),
            Behavior::GravityPull => lang.tr("Atrae unidades cercanas cada turno", "Pulls adjacent units in"),
            Behavior::HuntPlayer => lang.tr("Persigue y ataca al jugador", "Pursues and attacks player"),
            Behavior::HuntEnemies => lang.tr("Traiciona y ataca a otros enemigos!", "Betrays & attacks enemies!"),
            Behavior::FleePanic => lang.tr("Huye lejos del jugador sin atacar", "Runs away from player"),
            Behavior::FireLasers => lang.tr("Dispara laseres en linea recta", "Fires lasers in cardinal LOS"),
            Behavior::SelfDamage => lang.tr("Recibe 2 DMG al intentar disparar", "Takes 2 DMG instead of firing"),
            Behavior::LethalHit => lang.tr("Inflige dano directo al impactar", "Deals direct damage on hit"),
            Behavior::HealPulse => lang.tr("Cura +2 HP en vez de herir!", "Heals +2 HP instead of hurting!"),
            Behavior::SwapPlaces => lang.tr("Intercambia posicion con el objetivo!", "Swaps positions with target!"),
            Behavior::Knockback => lang.tr("Empuja 2 celdas (+dano por choque)", "Knocks target back 2 tiles"),
            Behavior::FreezeStun => lang.tr("Inmoviliza / desactiva durante el turno", "Stuns / disables actions"),
        }
    }

    pub fn ram_cost(self) -> i32 {
        match self {
            Behavior::SolidBlock | Behavior::BurnDamage | Behavior::HuntPlayer
            | Behavior::FireLasers | Behavior::LethalHit => 1,
            Behavior::PhaseGhost | Behavior::FleePanic | Behavior::Knockback
            | Behavior::GravityPull => 2,
            Behavior::HealPulse | Behavior::VolatileBomb | Behavior::SwapPlaces
            | Behavior::SelfDamage | Behavior::FreezeStun => 2,
            Behavior::HuntEnemies => 3,
        }
    }

    pub fn is_beneficial_hack(self) -> bool {
        !matches!(
            self,
            Behavior::SolidBlock
                | Behavior::BurnDamage
                | Behavior::HuntPlayer
                | Behavior::FireLasers
                | Behavior::LethalHit
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KernelRule {
    pub subject: Subject,
    pub behavior: Behavior,
    pub locked_turns: u8,
}

#[derive(Debug, Clone)]
pub struct KernelMatrix {
    pub slots: [KernelRule; 5],
    pub unlocked_behaviors: Vec<Behavior>,
}

impl KernelMatrix {
    pub fn default_boot() -> Self {
        Self {
            slots: [
                KernelRule {
                    subject: Subject::Walls,
                    behavior: Behavior::SolidBlock,
                    locked_turns: 0,
                },
                KernelRule {
                    subject: Subject::Plasma,
                    behavior: Behavior::BurnDamage,
                    locked_turns: 0,
                },
                KernelRule {
                    subject: Subject::Sentinels,
                    behavior: Behavior::HuntPlayer,
                    locked_turns: 0,
                },
                KernelRule {
                    subject: Subject::Turrets,
                    behavior: Behavior::FireLasers,
                    locked_turns: 0,
                },
                KernelRule {
                    subject: Subject::Lasers,
                    behavior: Behavior::LethalHit,
                    locked_turns: 0,
                },
            ],
            unlocked_behaviors: vec![
                Behavior::SolidBlock,
                Behavior::PhaseGhost,
                Behavior::BurnDamage,
                Behavior::HealPulse,
                Behavior::HuntPlayer,
                Behavior::FleePanic,
                Behavior::FireLasers,
                Behavior::LethalHit,
                Behavior::SwapPlaces,
                Behavior::Knockback,
            ],
        }
    }

    pub fn behavior_of(&self, subject: Subject) -> Behavior {
        for rule in &self.slots {
            if rule.subject == subject {
                return rule.behavior;
            }
        }
        match subject {
            Subject::Walls => Behavior::SolidBlock,
            Subject::Plasma => Behavior::BurnDamage,
            Subject::Sentinels => Behavior::HuntPlayer,
            Subject::Turrets => Behavior::FireLasers,
            Subject::Lasers => Behavior::LethalHit,
        }
    }

    pub fn unlock_behavior(&mut self, b: Behavior) -> bool {
        if !self.unlocked_behaviors.contains(&b) {
            self.unlocked_behaviors.push(b);
            true
        } else {
            false
        }
    }

    pub fn available_for(&self, subject: Subject) -> Vec<Behavior> {
        subject
            .allowed_behaviors()
            .iter()
            .copied()
            .filter(|b| self.unlocked_behaviors.contains(b))
            .collect()
    }

    pub fn tick_locks(&mut self) {
        for slot in &mut self.slots {
            if slot.locked_turns > 0 {
                slot.locked_turns -= 1;
            }
        }
    }

    pub fn active_hack_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|r| r.behavior.is_beneficial_hack())
            .count()
    }
}
