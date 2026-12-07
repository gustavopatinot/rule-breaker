use crate::i18n::Lang;
use crate::rules::Behavior;

pub const GRID_W: usize = 9;
pub const GRID_H: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn in_bounds(self) -> bool {
        self.x >= 0 && self.x < GRID_W as i32 && self.y >= 0 && self.y < GRID_H as i32
    }

    pub fn manhattan(self, other: Pos) -> i32 {
        (self.x - other.x).abs() + (self.y - other.y).abs()
    }

    pub fn offset(self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Floor,
    Wall,
    Plasma,
    ExitLocked,
    ExitOpen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Sentinel,
    Turret,
    Warden,
    Overlord,
}

impl EnemyKind {
    pub fn max_hp(self, sector: u32) -> i32 {
        let bonus = (sector.saturating_sub(1) / 3) as i32;
        match self {
            EnemyKind::Sentinel => 3 + bonus,
            EnemyKind::Turret => 3 + bonus,
            EnemyKind::Warden => 5 + bonus,
            EnemyKind::Overlord => 12 + (sector as i32),
        }
    }

    pub fn attack_power(self) -> i32 {
        match self {
            EnemyKind::Sentinel => 2,
            EnemyKind::Turret => 2,
            EnemyKind::Warden => 3,
            EnemyKind::Overlord => 3,
        }
    }

    pub fn name(self, lang: Lang) -> &'static str {
        match self {
            EnemyKind::Sentinel => lang.tr("CENTINELA", "SENTINEL"),
            EnemyKind::Turret => lang.tr("TORRETA", "TURRET"),
            EnemyKind::Warden => lang.tr("GUARDIAN", "WARDEN"),
            EnemyKind::Overlord => lang.tr("NUCLEO_AEGIS", "AEGIS_CORE"),
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            EnemyKind::Sentinel => "S",
            EnemyKind::Turret => "T",
            EnemyKind::Warden => "W",
            EnemyKind::Overlord => "Ω",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Enemy {
    pub id: u32,
    pub kind: EnemyKind,
    pub pos: Pos,
    pub hp: i32,
    pub max_hp: i32,
    pub stunned: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickupKind {
    DataCore,
    MedPatch,
    ExploitChip(Behavior),
}

#[derive(Debug, Clone, Copy)]
pub struct Pickup {
    pub pos: Pos,
    pub kind: PickupKind,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub pos: Pos,
    pub hp: i32,
    pub max_hp: i32,
    pub ram: i32,
    pub max_ram: i32,
    pub weapon_dmg: i32,
    pub hack_discount: i32,
    pub facing: (i32, i32),
}

impl Default for Player {
    fn default() -> Self {
        Self {
            pos: Pos::new(1, 7),
            hp: 10,
            max_hp: 10,
            ram: 5,
            max_ram: 7,
            weapon_dmg: 2,
            hack_discount: 0,
            facing: (1, 0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    Idle,
    Stunned,
    MoveTo(Pos),
    MeleeAttack(Pos),
    LaserLine { dir: (i32, i32), end: Pos },
    SelfOverload,
}

#[derive(Debug, Clone)]
pub struct EnemyIntent {
    pub enemy_id: u32,
    pub from: Pos,
    pub intent: Intent,
    pub betrayed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeChoice {
    MaxRamPlus2,
    ReinforcedHull,
    OverclockLaser,
    ZeroDayDiscount,
    UnlockChip(Behavior),
}

impl UpgradeChoice {
    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            UpgradeChoice::MaxRamPlus2 => lang.tr("EXPANSION_RAM +2", "RAM_EXPANSION +2"),
            UpgradeChoice::ReinforcedHull => lang.tr("BLINDAJE_NUCLEO +3 HP", "CORE_ARMOR +3 HP"),
            UpgradeChoice::OverclockLaser => lang.tr("PULSO_SOBRECARGADO +1 DMG", "OVERCLOCK_PULSE +1 DMG"),
            UpgradeChoice::ZeroDayDiscount => lang.tr("EXPLOIT_EFICIENTE (-1 RAM)", "ZERO_DAY_DISCOUNT (-1 RAM)"),
            UpgradeChoice::UnlockChip(b) => b.label(lang),
        }
    }

    pub fn subtitle(self, lang: Lang) -> &'static str {
        match self {
            UpgradeChoice::MaxRamPlus2 => lang.tr("+2 RAM maxima y recarga total", "+2 Max RAM and full recharge"),
            UpgradeChoice::ReinforcedHull => lang.tr("+3 HP maximos y cura +5 HP", "+3 Max HP and heal +5 HP"),
            UpgradeChoice::OverclockLaser => lang.tr("+1 dano base de disparo laser", "+1 base laser weapon damage"),
            UpgradeChoice::ZeroDayDiscount => lang.tr("Todos los hacks cuestan -1 RAM (min 1)", "All rule hacks cost -1 RAM (min 1)"),
            UpgradeChoice::UnlockChip(b) => b.description(lang),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventSfx {
    Move,
    LaserShot,
    HackRule,
    Explosion,
    Heal,
    Damage,
    Pickup,
    Victory,
    Defeat,
}

#[derive(Debug, Clone)]
pub struct VisualBeam {
    pub from: Pos,
    pub to: Pos,
    pub friendly: bool,
    pub heal: bool,
}

#[derive(Debug, Clone)]
pub struct FloatingNote {
    pub pos: Pos,
    pub text: String,
    pub is_good: bool,
}
