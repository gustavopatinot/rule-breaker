use crate::achievements::AchievementId;
use crate::i18n::Lang;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct SaveData {
    pub high_score: u32,
    pub best_sector: u32,
    pub total_runs: u32,
    pub total_hacks: u32,
    pub unlocked_achievements: Vec<AchievementId>,
    pub lang: Lang,
    pub low_spec_mode: bool,
    pub muted: bool,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            high_score: 0,
            best_sector: 1,
            total_runs: 0,
            total_hacks: 0,
            unlocked_achievements: Vec::new(),
            lang: Lang::Es,
            low_spec_mode: false,
            muted: false,
        }
    }
}

impl SaveData {
    pub const DEFAULT_PATH: &'static str = "savegame.json";

    pub fn unlock_achievement(&mut self, id: AchievementId) -> bool {
        if !self.unlocked_achievements.contains(&id) {
            self.unlocked_achievements.push(id);
            true
        } else {
            false
        }
    }

    /// Lightweight zero-dependency JSON serializer for tiny fast builds.
    pub fn to_json(&self) -> String {
        let ach_list: Vec<String> = self
            .unlocked_achievements
            .iter()
            .map(|a| format!("\"{}\"", a.steam_api_key()))
            .collect();
        format!(
            "{{\n  \"high_score\": {},\n  \"best_sector\": {},\n  \"total_runs\": {},\n  \"total_hacks\": {},\n  \"lang\": \"{}\",\n  \"low_spec_mode\": {},\n  \"muted\": {},\n  \"unlocked_achievements\": [{}]\n}}\n",
            self.high_score,
            self.best_sector,
            self.total_runs,
            self.total_hacks,
            self.lang.code(),
            self.low_spec_mode,
            self.muted,
            ach_list.join(", ")
        )
    }

    pub fn from_json(raw: &str) -> Self {
        let mut data = Self::default();
        for line in raw.lines() {
            let trimmed = line.trim().trim_end_matches(',');
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim().trim_matches('"');
                let val = v.trim();
                match key {
                    "high_score" => {
                        if let Ok(n) = val.parse::<u32>() {
                            data.high_score = n;
                        }
                    }
                    "best_sector" => {
                        if let Ok(n) = val.parse::<u32>() {
                            data.best_sector = n.max(1);
                        }
                    }
                    "total_runs" => {
                        if let Ok(n) = val.parse::<u32>() {
                            data.total_runs = n;
                        }
                    }
                    "total_hacks" => {
                        if let Ok(n) = val.parse::<u32>() {
                            data.total_hacks = n;
                        }
                    }
                    "lang" => {
                        let code = val.trim_matches('"');
                        data.lang = if code == "EN" { Lang::En } else { Lang::Es };
                    }
                    "low_spec_mode" => {
                        data.low_spec_mode = val == "true";
                    }
                    "muted" => {
                        data.muted = val == "true";
                    }
                    "unlocked_achievements" => {
                        let inner = val.trim_start_matches('[').trim_end_matches(']');
                        for item in inner.split(',') {
                            let akey = item.trim().trim_matches('"');
                            if let Some(ach) = AchievementId::from_key(akey) {
                                data.unlock_achievement(ach);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        data
    }

    pub fn load_or_default(path: impl AsRef<Path>) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => Self::from_json(&text),
            Err(_) => Self::default(),
        }
    }

    pub fn save_to_disk(&self, path: impl AsRef<Path>) {
        let _ = fs::write(path, self.to_json());
    }
}
