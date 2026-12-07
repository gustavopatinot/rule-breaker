use crate::i18n::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AchievementId {
    FirstHack,
    CivilWar,
    PlasmaSpa,
    QuantumSwap,
    WallWalker,
    VolatileBlast,
    BossSlayer,
    Untouchable,
    MainframeBreaker,
    KernelMaster,
}

impl AchievementId {
    pub const ALL: [AchievementId; 10] = [
        AchievementId::FirstHack,
        AchievementId::CivilWar,
        AchievementId::PlasmaSpa,
        AchievementId::QuantumSwap,
        AchievementId::WallWalker,
        AchievementId::VolatileBlast,
        AchievementId::BossSlayer,
        AchievementId::Untouchable,
        AchievementId::MainframeBreaker,
        AchievementId::KernelMaster,
    ];

    pub fn steam_api_key(self) -> &'static str {
        match self {
            AchievementId::FirstHack => "ACH_FIRST_HACK",
            AchievementId::CivilWar => "ACH_CIVIL_WAR",
            AchievementId::PlasmaSpa => "ACH_PLASMA_SPA",
            AchievementId::QuantumSwap => "ACH_QUANTUM_SWAP",
            AchievementId::WallWalker => "ACH_WALL_WALKER",
            AchievementId::VolatileBlast => "ACH_VOLATILE_BLAST",
            AchievementId::BossSlayer => "ACH_BOSS_SLAYER",
            AchievementId::Untouchable => "ACH_UNTOUCHABLE",
            AchievementId::MainframeBreaker => "ACH_MAINFRAME_BREAKER",
            AchievementId::KernelMaster => "ACH_KERNEL_MASTER",
        }
    }

    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            AchievementId::FirstHack => lang.tr("HOLA_KERNEL", "HELLO_KERNEL"),
            AchievementId::CivilWar => lang.tr("GUERRA_CIVIL_IA", "AI_CIVIL_WAR"),
            AchievementId::PlasmaSpa => lang.tr("SPA_DE_PLASMA", "PLASMA_SPA_DAY"),
            AchievementId::QuantumSwap => lang.tr("PERMUTACION_LETAL", "QUANTUM_ASSASSIN"),
            AchievementId::WallWalker => lang.tr("FANTASMA_EN_LA_RED", "GHOST_IN_THE_WALL"),
            AchievementId::VolatileBlast => lang.tr("DEMOLICION_LOGICA", "LOGIC_DEMOLITION"),
            AchievementId::BossSlayer => lang.tr("CAIDA_DEL_NUCLEO", "CORE_TAKEDOWN"),
            AchievementId::Untouchable => lang.tr("EJECUCION_LIMPIA", "CLEAN_EXECUTION"),
            AchievementId::MainframeBreaker => lang.tr("ROMPEDOR_DE_REGLAS", "RULE_BREAKER_PRIME"),
            AchievementId::KernelMaster => lang.tr("SOBREESCRITURA_TOTAL", "TOTAL_OVERWRITE"),
        }
    }

    pub fn description(self, lang: Lang) -> &'static str {
        match self {
            AchievementId::FirstHack => lang.tr(
                "Reescribe tu primera regla del Kernel",
                "Rewrite your first Kernel rule",
            ),
            AchievementId::CivilWar => lang.tr(
                "Haz que un Centinela ataque a otro enemigo",
                "Make a Sentinel attack another enemy",
            ),
            AchievementId::PlasmaSpa => lang.tr(
                "Curate pisando Plasma hackeado a PULSO_CURATIVO",
                "Heal yourself by standing on hacked Plasma",
            ),
            AchievementId::QuantumSwap => lang.tr(
                "Intercambia posicion con un enemigo usando un laser",
                "Swap positions with an enemy using a laser",
            ),
            AchievementId::WallWalker => lang.tr(
                "Atraviesa un muro solido usando FASE_FANTASMA",
                "Walk inside a wall using PHASE_GHOST",
            ),
            AchievementId::VolatileBlast => lang.tr(
                "Detona un muro hackeado como BOMBA_VOLATIL",
                "Detonate a wall hacked with VOLATILE_BOMB",
            ),
            AchievementId::BossSlayer => lang.tr(
                "Derrota a un Jefe NUCLEO_AEGIS",
                "Defeat an AEGIS_CORE Boss",
            ),
            AchievementId::Untouchable => lang.tr(
                "Completa un sector sin recibir dano",
                "Clear a sector without taking any damage",
            ),
            AchievementId::MainframeBreaker => lang.tr(
                "Completa los 8 sectores del Mainframe",
                "Complete all 8 sectors of the Mainframe",
            ),
            AchievementId::KernelMaster => lang.tr(
                "Manten 4 reglas hackeadas activas al mismo tiempo",
                "Have 4 hacked rules active simultaneously",
            ),
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.steam_api_key() == key)
    }
}

/// Optional Steamworks SDK bridge (active when compiled with `--features steam`).
pub struct SteamIntegration {
    #[cfg(feature = "steam")]
    client: Option<steamworks::Client>,
}

impl Default for SteamIntegration {
    fn default() -> Self {
        Self::new()
    }
}

impl SteamIntegration {
    pub fn new() -> Self {
        #[cfg(feature = "steam")]
        {
            let client = steamworks::Client::init().ok().map(|(c, _single)| c);
            Self { client }
        }
        #[cfg(not(feature = "steam"))]
        {
            Self {}
        }
    }

    pub fn unlock(&self, id: AchievementId) {
        #[cfg(feature = "steam")]
        if let Some(ref client) = self.client {
            let stats = client.user_stats();
            let _ = stats.achievement(id.steam_api_key()).set();
            let _ = stats.store_stats();
        }
        #[cfg(not(feature = "steam"))]
        let _ = id;
    }
}
