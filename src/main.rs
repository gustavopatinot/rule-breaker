#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;

use audio::SoundBank;
use macroquad::prelude::*;
use rule_breaker::achievements::{AchievementId, SteamIntegration};
use rule_breaker::engine::{GameState, PlayerAction, RunPhase, MAX_SECTORS};
use rule_breaker::entities::{
    EnemyKind, EventSfx, Intent, PickupKind, Pos, Tile, VisualBeam, GRID_H, GRID_W,
};
use rule_breaker::i18n::Lang;
use rule_breaker::rules::{Behavior, Subject};
use rule_breaker::save::SaveData;

fn window_conf() -> Conf {
    Conf {
        window_title: "RULE//BREAKER".to_owned(),
        window_width: 1280,
        window_height: 760,
        window_resizable: true,
        high_dpi: true,
        sample_count: 1,
        ..Default::default()
    }
}

struct ActiveBeamAnim {
    beam: VisualBeam,
    timer: f32,
}

struct FloatingTextAnim {
    pos: Pos,
    text: String,
    is_good: bool,
    timer: f32,
}

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    color: Color,
}

struct ToastBanner {
    achievement: AchievementId,
    timer: f32,
}

struct UiApp {
    save: SaveData,
    steam: SteamIntegration,
    sounds: SoundBank,
    state: GameState,
    in_title: bool,
    show_help: bool,
    selected_slot: usize,
    beam_anims: Vec<ActiveBeamAnim>,
    note_anims: Vec<FloatingTextAnim>,
    particles: Vec<Particle>,
    toasts: Vec<ToastBanner>,
    shake_timer: f32,
    status_flash: Option<(String, f32)>,
    seed_counter: u64,
}

impl UiApp {
    async fn new() -> Self {
        let save = SaveData::load_or_default(SaveData::DEFAULT_PATH);
        let lang = save.lang;
        let steam = SteamIntegration::new();
        let sounds = SoundBank::init().await;
        let initial_seed = 0x2026_AE61_5001_u64;
        let state = GameState::new_run(initial_seed, lang);

        Self {
            save,
            steam,
            sounds,
            state,
            in_title: true,
            show_help: false,
            selected_slot: 0,
            beam_anims: Vec::new(),
            note_anims: Vec::new(),
            particles: Vec::new(),
            toasts: Vec::new(),
            shake_timer: 0.0,
            status_flash: None,
            seed_counter: initial_seed,
        }
    }

    fn start_new_run(&mut self) {
        self.seed_counter = self
            .seed_counter
            .wrapping_add((get_time() * 10_000.0) as u64 + 0x9E37);
        self.state = GameState::new_run(self.seed_counter, self.save.lang);
        self.in_title = false;
        self.beam_anims.clear();
        self.note_anims.clear();
        self.particles.clear();
        self.save.total_runs += 1;
        self.save.save_to_disk(SaveData::DEFAULT_PATH);
    }

    fn sync_events(&mut self, board_rect: Rect) {
        let sfx_list: Vec<EventSfx> = self.state.sfx_queue.drain(..).collect();
        for sfx in sfx_list {
            self.sounds.play(sfx, self.save.muted);
            if matches!(sfx, EventSfx::Explosion | EventSfx::Damage) {
                self.shake_timer = 0.18;
            }
        }

        let beams = std::mem::take(&mut self.state.beams);
        for b in beams {
            if !self.save.low_spec_mode {
                let (tx, ty) = tile_center(board_rect, b.to);
                let col = if b.heal {
                    col_emerald()
                } else if b.friendly {
                    col_cyan()
                } else {
                    col_crimson()
                };
                self.spawn_burst(tx, ty, col, 12);
            }
            self.beam_anims.push(ActiveBeamAnim {
                beam: b,
                timer: 0.28,
            });
        }

        let notes = std::mem::take(&mut self.state.notes);
        for n in notes {
            if !self.save.low_spec_mode {
                let (nx, ny) = tile_center(board_rect, n.pos);
                let col = if n.is_good { col_cyan() } else { col_crimson() };
                self.spawn_burst(nx, ny, col, 8);
            }
            self.note_anims.push(FloatingTextAnim {
                pos: n.pos,
                text: n.text,
                is_good: n.is_good,
                timer: 0.85,
            });
        }

        let new_achs: Vec<AchievementId> =
            self.state.newly_unlocked_achievements.drain(..).collect();
        let mut dirty = false;
        for ach in new_achs {
            if self.save.unlock_achievement(ach) {
                self.steam.unlock(ach);
                self.toasts.push(ToastBanner {
                    achievement: ach,
                    timer: 4.0,
                });
                dirty = true;
            }
        }

        if self.state.score > self.save.high_score {
            self.save.high_score = self.state.score;
            dirty = true;
        }
        if self.state.sector > self.save.best_sector {
            self.save.best_sector = self.state.sector;
            dirty = true;
        }
        if dirty {
            self.save.save_to_disk(SaveData::DEFAULT_PATH);
        }
    }

    fn spawn_burst(&mut self, x: f32, y: f32, color: Color, count: usize) {
        for i in 0..count {
            let angle = (i as f32 / count as f32) * std::f32::consts::TAU + (get_time() as f32);
            let speed = 45.0 + (i % 4) as f32 * 28.0;
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                life: 0.38,
                color,
            });
        }
    }

    fn update_timers(&mut self, dt: f32) {
        if self.shake_timer > 0.0 {
            self.shake_timer = (self.shake_timer - dt).max(0.0);
        }
        if let Some((_, ref mut t)) = self.status_flash {
            *t -= dt;
            if *t <= 0.0 {
                self.status_flash = None;
            }
        }
        for b in &mut self.beam_anims {
            b.timer -= dt;
        }
        self.beam_anims.retain(|b| b.timer > 0.0);

        for n in &mut self.note_anims {
            n.timer -= dt;
        }
        self.note_anims.retain(|n| n.timer > 0.0);

        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);

        for toast in &mut self.toasts {
            toast.timer -= dt;
        }
        self.toasts.retain(|t| t.timer > 0.0);
    }

    fn try_hack(&mut self, slot: usize, behavior: Behavior) {
        let lang = self.save.lang;
        match self.state.hack_rule(slot, behavior, lang) {
            Ok(()) => {
                self.save.total_hacks += 1;
                self.save.save_to_disk(SaveData::DEFAULT_PATH);
            }
            Err(code) => {
                let msg = match code {
                    "LOW_RAM" => lang.tr("RAM INSUFICIENTE!", "INSUFFICIENT RAM!"),
                    "SLOT_LOCKED" => lang.tr("REGLA BLOQUEADA POR JEFE!", "RULE LOCKED BY BOSS!"),
                    "SAME_RULE" => lang.tr("REGLA YA ACTIVA", "RULE ALREADY ACTIVE"),
                    _ => lang.tr("HACK NO DISPONIBLE", "HACK UNAVAILABLE"),
                };
                self.status_flash = Some((msg.to_string(), 1.4));
            }
        }
    }
}

fn col_bg() -> Color {
    Color::new(0.03, 0.04, 0.07, 1.0)
}
fn col_panel() -> Color {
    Color::new(0.06, 0.08, 0.13, 0.96)
}
fn col_cyan() -> Color {
    Color::new(0.15, 0.92, 0.98, 1.0)
}
fn col_emerald() -> Color {
    Color::new(0.18, 0.95, 0.55, 1.0)
}
fn col_crimson() -> Color {
    Color::new(0.98, 0.24, 0.38, 1.0)
}
fn col_amber() -> Color {
    Color::new(1.0, 0.74, 0.18, 1.0)
}
fn col_violet() -> Color {
    Color::new(0.76, 0.36, 0.98, 1.0)
}
fn col_muted() -> Color {
    Color::new(0.50, 0.58, 0.70, 1.0)
}

fn compute_layout() -> (Rect, Rect) {
    let sw = screen_width();
    let sh = screen_height();
    let pad = 16.0;
    let sidebar_w = (sw * 0.37).clamp(360.0, 470.0);
    let avail_w = (sw - sidebar_w - pad * 3.0).max(300.0);
    let avail_h = (sh - 96.0).max(300.0);
    let board_px = avail_w.min(avail_h);
    let bx = pad + (avail_w - board_px) * 0.5;
    let by = 64.0 + (avail_h - board_px) * 0.5;
    let board_rect = Rect::new(bx, by, board_px, board_px);
    let side_rect = Rect::new(sw - sidebar_w - pad, 56.0, sidebar_w, sh - 72.0);
    (board_rect, side_rect)
}

fn tile_center(board: Rect, pos: Pos) -> (f32, f32) {
    let cell = board.w / GRID_W as f32;
    (
        board.x + (pos.x as f32 + 0.5) * cell,
        board.y + (pos.y as f32 + 0.5) * cell,
    )
}

fn draw_button(rect: Rect, label: &str, accent: Color, active: bool) -> bool {
    let (mx, my) = mouse_position();
    let hovered = rect.contains(Vec2::new(mx, my));
    let bg = if active {
        Color::new(accent.r * 0.28, accent.g * 0.28, accent.b * 0.28, 0.95)
    } else if hovered {
        Color::new(accent.r * 0.18, accent.g * 0.18, accent.b * 0.18, 0.92)
    } else {
        Color::new(0.08, 0.11, 0.17, 0.92)
    };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, bg);
    draw_rectangle_lines(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        if active || hovered { 2.0 } else { 1.0 },
        if active || hovered {
            accent
        } else {
            Color::new(accent.r, accent.g, accent.b, 0.45)
        },
    );
    let font_size = 18.0;
    let dims = measure_text(label, None, font_size as u16, 1.0);
    let tx = rect.x + (rect.w - dims.width) * 0.5;
    let ty = rect.y + (rect.h + dims.height) * 0.5 - 2.0;
    draw_text(
        label,
        tx,
        ty,
        font_size,
        if active || hovered { WHITE } else { accent },
    );
    hovered && is_mouse_button_pressed(MouseButton::Left)
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut app = UiApp::new().await;

    loop {
        let dt = get_frame_time().min(0.05);
        app.update_timers(dt);

        // Global shortcuts
        if is_key_pressed(KeyCode::L) {
            app.save.lang = app.save.lang.toggle();
            app.save.save_to_disk(SaveData::DEFAULT_PATH);
        }
        if is_key_pressed(KeyCode::M) {
            app.save.muted = !app.save.muted;
            app.save.save_to_disk(SaveData::DEFAULT_PATH);
        }
        if is_key_pressed(KeyCode::F2) {
            app.save.low_spec_mode = !app.save.low_spec_mode;
            app.save.save_to_disk(SaveData::DEFAULT_PATH);
        }
        if is_key_pressed(KeyCode::H) || is_key_pressed(KeyCode::F1) {
            app.show_help = !app.show_help;
        }

        clear_background(col_bg());
        if !app.save.low_spec_mode {
            draw_background_scanlines();
        }

        if app.in_title {
            draw_title_screen(&mut app);
        } else {
            let (mut board_rect, side_rect) = compute_layout();
            if app.shake_timer > 0.0 && !app.save.low_spec_mode {
                let mag = app.shake_timer * 24.0;
                board_rect.x += ((get_time() * 73.0).sin() as f32) * mag;
                board_rect.y += ((get_time() * 91.0).cos() as f32) * mag;
            }

            handle_gameplay_input(&mut app, board_rect);
            app.sync_events(board_rect);

            draw_top_bar(&mut app);
            draw_tactical_board(&app, board_rect);
            draw_kernel_sidebar(&mut app, side_rect);

            match app.state.phase {
                RunPhase::UpgradeDraft => draw_upgrade_modal(&mut app),
                RunPhase::GameOver | RunPhase::Victory => draw_endgame_modal(&mut app),
                _ => {}
            }
        }

        if app.show_help {
            draw_help_overlay(&mut app);
        }

        draw_toast_banners(&app);

        next_frame().await;
    }
}

fn draw_background_scanlines() {
    let sw = screen_width();
    let sh = screen_height();
    let line_col = Color::new(0.10, 0.16, 0.25, 0.16);
    let mut y = 0.0;
    while y < sh {
        draw_line(0.0, y, sw, y, 1.0, line_col);
        y += 6.0;
    }
}

fn draw_title_screen(app: &mut UiApp) {
    let sw = screen_width();
    let sh = screen_height();
    let lang = app.save.lang;
    let t = get_time() as f32;

    // Animated cyber grid lines
    if !app.save.low_spec_mode {
        let grid_col = Color::new(0.12, 0.55, 0.72, 0.14);
        let step = 48.0;
        let offset = (t * 18.0) % step;
        let mut x = offset;
        while x < sw {
            draw_line(x, 0.0, x, sh, 1.0, grid_col);
            x += step;
        }
        let mut y = offset;
        while y < sh {
            draw_line(0.0, y, sw, y, 1.0, grid_col);
            y += step;
        }
    }

    let card_w = 640.0f32.min(sw - 40.0);
    let card_h = 520.0f32.min(sh - 40.0);
    let cx = (sw - card_w) * 0.5;
    let cy = (sh - card_h) * 0.5;

    draw_rectangle(cx, cy, card_w, card_h, col_panel());
    draw_rectangle_lines(cx, cy, card_w, card_h, 2.0, col_cyan());

    let title = "RULE // BREAKER";
    let tdims = measure_text(title, None, 52, 1.0);
    draw_text(
        title,
        cx + (card_w - tdims.width) * 0.5,
        cy + 72.0,
        52.0,
        col_cyan(),
    );

    let sub = lang.tr(
        "ROGUELIKE TACTICO DE HACKEO DE REGLAS EN TIEMPO REAL",
        "REAL-TIME RULE-HACKING TACTICAL ROGUELIKE",
    );
    let sdims = measure_text(sub, None, 19, 1.0);
    draw_text(
        sub,
        cx + (card_w - sdims.width) * 0.5,
        cy + 104.0,
        19.0,
        col_emerald(),
    );

    let stats = format!(
        "{}: {}   |   {}: {}/{}   |   {}: {}/{}",
        lang.tr("RECORD", "HIGH SCORE"),
        app.save.high_score,
        lang.tr("MEJOR SECTOR", "BEST SECTOR"),
        app.save.best_sector,
        MAX_SECTORS,
        lang.tr("LOGROS STEAM", "STEAM ACHIEVEMENTS"),
        app.save.unlocked_achievements.len(),
        AchievementId::ALL.len()
    );
    let stdims = measure_text(&stats, None, 17, 1.0);
    draw_text(
        &stats,
        cx + (card_w - stdims.width) * 0.5,
        cy + 145.0,
        17.0,
        col_amber(),
    );

    let btn_w = 340.0f32.min(card_w - 60.0);
    let bx = cx + (card_w - btn_w) * 0.5;

    if draw_button(
        Rect::new(bx, cy + 185.0, btn_w, 48.0),
        lang.tr(">> INICIAR INTRUSION [ENTER]", ">> START INTRUSION [ENTER]"),
        col_cyan(),
        true,
    ) || is_key_pressed(KeyCode::Enter)
    {
        app.start_new_run();
    }

    if draw_button(
        Rect::new(bx, cy + 248.0, btn_w, 40.0),
        lang.tr("MANUAL TACTICO [H]", "TACTICAL MANUAL [H]"),
        col_emerald(),
        false,
    ) {
        app.show_help = true;
    }

    let lang_lbl = format!(
        "{}: {} [L]",
        lang.tr("IDIOMA", "LANGUAGE"),
        app.save.lang.code()
    );
    if draw_button(
        Rect::new(bx, cy + 300.0, btn_w, 40.0),
        &lang_lbl,
        col_violet(),
        false,
    ) {
        app.save.lang = app.save.lang.toggle();
        app.save.save_to_disk(SaveData::DEFAULT_PATH);
    }

    let spec_lbl = format!(
        "{}: {} [F2]",
        lang.tr("MODO BAJO HARDWARE", "LOW-SPEC MODE"),
        if app.save.low_spec_mode { "ON" } else { "OFF" }
    );
    if draw_button(
        Rect::new(bx, cy + 352.0, btn_w, 40.0),
        &spec_lbl,
        col_amber(),
        app.save.low_spec_mode,
    ) {
        app.save.low_spec_mode = !app.save.low_spec_mode;
        app.save.save_to_disk(SaveData::DEFAULT_PATH);
    }

    let audio_lbl = format!(
        "{}: {} [M]",
        lang.tr("AUDIO SINTETIZADO", "SYNTH AUDIO"),
        if app.save.muted { "OFF" } else { "ON" }
    );
    if draw_button(
        Rect::new(bx, cy + 404.0, btn_w, 40.0),
        &audio_lbl,
        col_muted(),
        !app.save.muted,
    ) {
        app.save.muted = !app.save.muted;
        app.save.save_to_disk(SaveData::DEFAULT_PATH);
    }

    let footer = format!(
        "RUST + MACROQUAD // {} FPS // <30MB RAM // STEAM PC & MAC READY",
        get_fps()
    );
    let fdims = measure_text(&footer, None, 15, 1.0);
    draw_text(
        &footer,
        cx + (card_w - fdims.width) * 0.5,
        cy + card_h - 20.0,
        15.0,
        col_muted(),
    );
}

fn handle_gameplay_input(app: &mut UiApp, board_rect: Rect) {
    if app.show_help {
        if is_key_pressed(KeyCode::Escape) {
            app.show_help = false;
        }
        return;
    }

    if is_key_pressed(KeyCode::Escape) {
        app.in_title = true;
        return;
    }
    if is_key_pressed(KeyCode::R) {
        app.start_new_run();
        return;
    }

    let lang = app.save.lang;

    if app.state.phase == RunPhase::UpgradeDraft {
        if is_key_pressed(KeyCode::Key1) {
            app.state.choose_upgrade(0, lang);
        } else if is_key_pressed(KeyCode::Key2) {
            app.state.choose_upgrade(1, lang);
        } else if is_key_pressed(KeyCode::Key3) {
            app.state.choose_upgrade(2, lang);
        }
        return;
    }

    if app.state.phase != RunPhase::Playing {
        if is_key_pressed(KeyCode::Enter) {
            app.start_new_run();
        }
        return;
    }

    // Kernel slot selection shortcuts 1..5
    let slot_keys = [
        KeyCode::Key1,
        KeyCode::Key2,
        KeyCode::Key3,
        KeyCode::Key4,
        KeyCode::Key5,
    ];
    for (i, &k) in slot_keys.iter().enumerate() {
        if is_key_pressed(k) {
            app.selected_slot = i;
        }
    }

    // Cycle behavior chip on selected slot with Q / E / Tab
    if is_key_pressed(KeyCode::E) || is_key_pressed(KeyCode::Tab) {
        let subj = app.state.kernel.slots[app.selected_slot].subject;
        let cur = app.state.kernel.slots[app.selected_slot].behavior;
        let avail = app.state.kernel.available_for(subj);
        if avail.len() > 1 {
            let idx = avail.iter().position(|&b| b == cur).unwrap_or(0);
            let next = avail[(idx + 1) % avail.len()];
            app.try_hack(app.selected_slot, next);
        }
    } else if is_key_pressed(KeyCode::Q) {
        let subj = app.state.kernel.slots[app.selected_slot].subject;
        let cur = app.state.kernel.slots[app.selected_slot].behavior;
        let avail = app.state.kernel.available_for(subj);
        if avail.len() > 1 {
            let idx = avail.iter().position(|&b| b == cur).unwrap_or(0);
            let prev = avail[(idx + avail.len() - 1) % avail.len()];
            app.try_hack(app.selected_slot, prev);
        }
    }

    let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
    let mut dir = None;
    if is_key_pressed(KeyCode::W) || is_key_pressed(KeyCode::Up) {
        dir = Some((0, -1));
    } else if is_key_pressed(KeyCode::S) || is_key_pressed(KeyCode::Down) {
        dir = Some((0, 1));
    } else if is_key_pressed(KeyCode::A) || is_key_pressed(KeyCode::Left) {
        dir = Some((-1, 0));
    } else if is_key_pressed(KeyCode::D) || is_key_pressed(KeyCode::Right) {
        dir = Some((1, 0));
    }

    if let Some((dx, dy)) = dir {
        if shift {
            app.state.perform_action(PlayerAction::Shoot(dx, dy), lang);
        } else {
            app.state.perform_action(PlayerAction::Move(dx, dy), lang);
        }
        return;
    }

    if is_key_pressed(KeyCode::F) {
        let (fx, fy) = app.state.player.facing;
        app.state.perform_action(PlayerAction::Shoot(fx, fy), lang);
        return;
    }

    if is_key_pressed(KeyCode::Space) {
        app.state.perform_action(PlayerAction::Wait, lang);
        return;
    }

    // Mouse interaction on tactical board:
    // Left-click adjacent tile -> Move/Melee; Right-click cardinal line -> Shoot Laser!
    let (mx, my) = mouse_position();
    if board_rect.contains(Vec2::new(mx, my)) {
        let cell = board_rect.w / GRID_W as f32;
        let gx = ((mx - board_rect.x) / cell).floor() as i32;
        let gy = ((my - board_rect.y) / cell).floor() as i32;
        let clicked = Pos::new(gx, gy);
        let ppos = app.state.player.pos;
        let dx = clicked.x - ppos.x;
        let dy = clicked.y - ppos.y;

        if is_mouse_button_pressed(MouseButton::Left) {
            if clicked == ppos {
                app.state.perform_action(PlayerAction::Wait, lang);
            } else if dx.abs() + dy.abs() == 1 {
                app.state.perform_action(PlayerAction::Move(dx, dy), lang);
            } else if (dx == 0 || dy == 0) && (dx != 0 || dy != 0) {
                // Clicking an enemy or volatile wall in cardinal line fires laser automatically!
                let shoot_target = app.state.enemy_index_at(clicked).is_some()
                    || (app.state.tile_at(clicked) == Tile::Wall
                        && app.state.kernel.behavior_of(Subject::Walls) == Behavior::VolatileBomb);
                if shoot_target {
                    app.state
                        .perform_action(PlayerAction::Shoot(dx.signum(), dy.signum()), lang);
                }
            }
        } else if is_mouse_button_pressed(MouseButton::Right)
            && (dx == 0 || dy == 0)
            && (dx != 0 || dy != 0)
        {
            app.state
                .perform_action(PlayerAction::Shoot(dx.signum(), dy.signum()), lang);
        }
    }
}

fn draw_top_bar(app: &mut UiApp) {
    let sw = screen_width();
    let lang = app.save.lang;

    draw_rectangle(0.0, 0.0, sw, 44.0, col_panel());
    draw_line(0.0, 44.0, sw, 44.0, 1.5, col_cyan());

    draw_text("RULE//BREAKER", 18.0, 28.0, 26.0, col_cyan());

    let info = format!(
        "SECTOR {}/{}   |   {}: {}   |   SCORE: {}   |   FPS: {}",
        app.state.sector,
        MAX_SECTORS,
        lang.tr("TURNO", "TURN"),
        app.state.turn,
        app.state.score,
        get_fps()
    );
    draw_text(&info, 225.0, 27.0, 19.0, WHITE);

    if draw_button(
        Rect::new(sw - 310.0, 7.0, 92.0, 30.0),
        lang.tr("AYUDA [H]", "HELP [H]"),
        col_emerald(),
        app.show_help,
    ) {
        app.show_help = !app.show_help;
    }
    let lang_btn = format!("{} [L]", app.save.lang.code());
    if draw_button(
        Rect::new(sw - 208.0, 7.0, 86.0, 30.0),
        &lang_btn,
        col_violet(),
        false,
    ) {
        app.save.lang = app.save.lang.toggle();
        app.save.save_to_disk(SaveData::DEFAULT_PATH);
    }
    if draw_button(
        Rect::new(sw - 112.0, 7.0, 96.0, 30.0),
        "MENU [ESC]",
        col_amber(),
        false,
    ) {
        app.in_title = true;
    }
}

fn draw_tactical_board(app: &UiApp, board: Rect) {
    let cell = board.w / GRID_W as f32;
    let t = get_time() as f32;
    let wall_rule = app.state.kernel.behavior_of(Subject::Walls);
    let plasma_rule = app.state.kernel.behavior_of(Subject::Plasma);
    let laser_rule = app.state.kernel.behavior_of(Subject::Lasers);

    draw_rectangle(board.x - 4.0, board.y - 4.0, board.w + 8.0, board.h + 8.0, col_panel());
    draw_rectangle_lines(
        board.x - 4.0,
        board.y - 4.0,
        board.w + 8.0,
        board.h + 8.0,
        2.0,
        col_cyan(),
    );

    // 1. Draw Grid Tiles
    for y in 0..GRID_H {
        for x in 0..GRID_W {
            let rx = board.x + x as f32 * cell;
            let ry = board.y + y as f32 * cell;
            let pos = Pos::new(x as i32, y as i32);
            let tile = app.state.tile_at(pos);

            draw_rectangle(
                rx + 1.0,
                ry + 1.0,
                cell - 2.0,
                cell - 2.0,
                Color::new(0.05, 0.07, 0.11, 1.0),
            );
            draw_rectangle_lines(
                rx,
                ry,
                cell,
                cell,
                1.0,
                Color::new(0.12, 0.18, 0.28, 0.65),
            );

            match tile {
                Tile::Floor => {}
                Tile::Wall => {
                    let pad = cell * 0.08;
                    match wall_rule {
                        Behavior::PhaseGhost => {
                            draw_rectangle_lines(
                                rx + pad,
                                ry + pad,
                                cell - pad * 2.0,
                                cell - pad * 2.0,
                                2.0,
                                Color::new(0.2, 0.9, 1.0, 0.45),
                            );
                            draw_text(
                                "GHOST",
                                rx + cell * 0.16,
                                ry + cell * 0.56,
                                (cell * 0.24).max(12.0),
                                Color::new(0.2, 0.9, 1.0, 0.65),
                            );
                        }
                        Behavior::VolatileBomb => {
                            let pulse = 0.65 + 0.35 * (t * 6.0).sin();
                            draw_rectangle(
                                rx + pad,
                                ry + pad,
                                cell - pad * 2.0,
                                cell - pad * 2.0,
                                Color::new(0.45 * pulse, 0.18, 0.05, 0.95),
                            );
                            draw_rectangle_lines(
                                rx + pad,
                                ry + pad,
                                cell - pad * 2.0,
                                cell - pad * 2.0,
                                2.0,
                                col_amber(),
                            );
                            draw_text(
                                "TNT",
                                rx + cell * 0.25,
                                ry + cell * 0.58,
                                (cell * 0.30).max(14.0),
                                col_amber(),
                            );
                        }
                        Behavior::HealPulse => {
                            draw_rectangle(
                                rx + pad,
                                ry + pad,
                                cell - pad * 2.0,
                                cell - pad * 2.0,
                                Color::new(0.06, 0.26, 0.16, 0.95),
                            );
                            draw_rectangle_lines(
                                rx + pad,
                                ry + pad,
                                cell - pad * 2.0,
                                cell - pad * 2.0,
                                2.0,
                                col_emerald(),
                            );
                            draw_text(
                                "+HP",
                                rx + cell * 0.22,
                                ry + cell * 0.58,
                                (cell * 0.30).max(14.0),
                                col_emerald(),
                            );
                        }
                        _ => {
                            draw_rectangle(
                                rx + pad,
                                ry + pad,
                                cell - pad * 2.0,
                                cell - pad * 2.0,
                                Color::new(0.16, 0.22, 0.32, 1.0),
                            );
                            draw_rectangle_lines(
                                rx + pad,
                                ry + pad,
                                cell - pad * 2.0,
                                cell - pad * 2.0,
                                2.0,
                                Color::new(0.32, 0.44, 0.62, 1.0),
                            );
                        }
                    }
                }
                Tile::Plasma => {
                    let (pcol, lbl) = match plasma_rule {
                        Behavior::HealPulse => (col_emerald(), "+2HP"),
                        Behavior::GravityPull => (col_violet(), "PULL"),
                        Behavior::FreezeStun => (col_cyan(), "STUN"),
                        _ => (col_crimson(), "2DMG"),
                    };
                    let pulse = 0.20 + 0.08 * (t * 4.0 + (x + y) as f32).sin();
                    draw_rectangle(
                        rx + 3.0,
                        ry + 3.0,
                        cell - 6.0,
                        cell - 6.0,
                        Color::new(pcol.r, pcol.g, pcol.b, pulse),
                    );
                    draw_rectangle_lines(
                        rx + 4.0,
                        ry + 4.0,
                        cell - 8.0,
                        cell - 8.0,
                        1.5,
                        Color::new(pcol.r, pcol.g, pcol.b, 0.75),
                    );
                    draw_text(
                        lbl,
                        rx + cell * 0.16,
                        ry + cell * 0.86,
                        (cell * 0.22).max(12.0),
                        pcol,
                    );
                }
                Tile::ExitLocked => {
                    let (cx, cy) = (rx + cell * 0.5, ry + cell * 0.5);
                    draw_poly_lines(cx, cy, 6, cell * 0.34, t * 20.0, 2.0, col_muted());
                    draw_text(
                        "LOCK",
                        rx + cell * 0.18,
                        ry + cell * 0.56,
                        (cell * 0.22).max(12.0),
                        col_muted(),
                    );
                }
                Tile::ExitOpen => {
                    let (cx, cy) = (rx + cell * 0.5, ry + cell * 0.5);
                    draw_poly_lines(cx, cy, 6, cell * 0.38, t * 55.0, 3.0, col_emerald());
                    draw_circle(cx, cy, cell * 0.14, col_emerald());
                    draw_text(
                        "EXIT",
                        rx + cell * 0.20,
                        ry + cell * 0.90,
                        (cell * 0.22).max(12.0),
                        col_emerald(),
                    );
                }
            }
        }
    }

    // 2. Draw Pickups
    for pk in &app.state.pickups {
        let (cx, cy) = tile_center(board, pk.pos);
        match pk.kind {
            PickupKind::DataCore => {
                draw_poly(cx, cy, 4, cell * 0.20, 45.0 + t * 40.0, col_cyan());
                draw_text("RAM", cx - cell * 0.22, cy + cell * 0.38, 13.0, col_cyan());
            }
            PickupKind::MedPatch => {
                draw_rectangle(cx - cell * 0.18, cy - 4.0, cell * 0.36, 8.0, col_emerald());
                draw_rectangle(cx - 4.0, cy - cell * 0.18, 8.0, cell * 0.36, col_emerald());
            }
            PickupKind::ExploitChip(_) => {
                draw_rectangle(
                    cx - cell * 0.20,
                    cy - cell * 0.20,
                    cell * 0.40,
                    cell * 0.40,
                    col_amber(),
                );
                draw_text("CHIP", cx - cell * 0.24, cy + cell * 0.38, 13.0, col_amber());
            }
        }
    }

    // 3. Draw Live Enemy Telegraphs (recalculated in real time as rules change!)
    let intents = app.state.compute_enemy_intents();
    for ei in &intents {
        let (fx, fy) = tile_center(board, ei.from);
        let line_col = if ei.betrayed {
            col_emerald()
        } else if laser_rule == Behavior::HealPulse && matches!(ei.intent, Intent::LaserLine { .. })
        {
            col_emerald()
        } else {
            Color::new(1.0, 0.30, 0.38, 0.65)
        };

        match ei.intent {
            Intent::MoveTo(dest) => {
                let (tx, ty) = tile_center(board, dest);
                draw_line(fx, fy, tx, ty, 2.0, line_col);
                draw_circle(tx, ty, 4.5, line_col);
            }
            Intent::MeleeAttack(dest) => {
                let (tx, ty) = tile_center(board, dest);
                draw_line(fx, fy, tx, ty, 3.0, line_col);
                draw_circle_lines(tx, ty, cell * 0.28, 2.0, line_col);
            }
            Intent::LaserLine { end, .. } => {
                let (tx, ty) = tile_center(board, end);
                draw_line(fx, fy, tx, ty, 2.0, line_col);
                draw_circle_lines(tx, ty, cell * 0.24, 1.8, line_col);
            }
            Intent::SelfOverload => {
                draw_circle_lines(fx, fy, cell * 0.38, 2.0, col_amber());
            }
            Intent::Stunned | Intent::Idle => {}
        }
    }

    // 4. Draw Enemies
    for enemy in &app.state.enemies {
        let (cx, cy) = tile_center(board, enemy.pos);
        let (ecol, sides) = match enemy.kind {
            EnemyKind::Sentinel => (col_crimson(), 3),
            EnemyKind::Turret => (col_amber(), 6),
            EnemyKind::Warden => (col_violet(), 8),
            EnemyKind::Overlord => (Color::new(1.0, 0.20, 0.75, 1.0), 5),
        };
        let radius = if enemy.kind == EnemyKind::Overlord {
            cell * 0.36
        } else {
            cell * 0.28
        };
        draw_poly(cx, cy, sides, radius, t * 25.0, ecol);
        draw_poly_lines(cx, cy, sides, radius + 3.0, -t * 25.0, 1.5, WHITE);

        let glyph = enemy.kind.glyph();
        draw_text(glyph, cx - 5.0, cy + 5.0, 18.0, BLACK);

        // HP bar
        let bw = cell * 0.70;
        let bx = cx - bw * 0.5;
        let by = cy - cell * 0.40;
        let ratio = (enemy.hp.max(0) as f32 / enemy.max_hp.max(1) as f32).clamp(0.0, 1.0);
        draw_rectangle(bx, by, bw, 5.0, Color::new(0.15, 0.15, 0.20, 0.9));
        draw_rectangle(bx, by, bw * ratio, 5.0, ecol);
    }

    // 5. Draw Player (ZERO-DAY)
    let (px, py) = tile_center(board, app.state.player.pos);
    draw_poly(px, py, 4, cell * 0.30, 0.0, col_cyan());
    draw_poly_lines(px, py, 4, cell * 0.36, 0.0, 2.0, WHITE);
    let (fdx, fdy) = app.state.player.facing;
    draw_circle(
        px + fdx as f32 * cell * 0.22,
        py + fdy as f32 * cell * 0.22,
        4.0,
        WHITE,
    );

    // 6. Active Laser Beams, Particles, and Floating Combat Notes
    for anim in &app.beam_anims {
        let (fx, fy) = tile_center(board, anim.beam.from);
        let (tx, ty) = tile_center(board, anim.beam.to);
        let alpha = (anim.timer / 0.28).clamp(0.0, 1.0);
        let bcol = if anim.beam.heal {
            Color::new(0.2, 1.0, 0.6, alpha)
        } else if anim.beam.friendly {
            Color::new(0.2, 0.95, 1.0, alpha)
        } else {
            Color::new(1.0, 0.25, 0.40, alpha)
        };
        draw_line(fx, fy, tx, ty, 6.0 * alpha + 2.0, bcol);
    }

    for p in &app.particles {
        let a = (p.life / 0.38).clamp(0.0, 1.0);
        draw_circle(
            p.x,
            p.y,
            2.5,
            Color::new(p.color.r, p.color.g, p.color.b, a),
        );
    }

    for note in &app.note_anims {
        let (nx, ny) = tile_center(board, note.pos);
        let progress = 1.0 - (note.timer / 0.85).clamp(0.0, 1.0);
        let ncol = if note.is_good {
            col_emerald()
        } else {
            col_crimson()
        };
        draw_text(&note.text, nx - 22.0, ny - 16.0 - progress * 24.0, 18.0, ncol);
    }

    // Bottom hint under board
    let hint = app.save.lang.tr(
        "MOVER: WASD/Flechas/Click  |  LASER: Shift+Dir / Click-Der / [F]  |  RECARGAR +2 RAM: Espacio",
        "MOVE: WASD/Arrows/Click  |  LASER: Shift+Dir / Right-Click / [F]  |  RECHARGE +2 RAM: Space",
    );
    draw_text(hint, board.x, board.y + board.h + 22.0, 15.0, col_muted());
}

fn draw_kernel_sidebar(app: &mut UiApp, side: Rect) {
    let lang = app.save.lang;
    draw_rectangle(side.x, side.y, side.w, side.h, col_panel());
    draw_rectangle_lines(side.x, side.y, side.w, side.h, 1.5, col_cyan());

    let x0 = side.x + 14.0;
    let mut y = side.y + 24.0;
    let inner_w = side.w - 28.0;

    // Player Vitals (HP & RAM)
    let hp_txt = format!(
        "HP: {}/{}   |   LASER: {} DMG",
        app.state.player.hp, app.state.player.max_hp, app.state.player.weapon_dmg
    );
    draw_text(&hp_txt, x0, y, 19.0, col_emerald());
    y += 8.0;
    let hp_ratio =
        (app.state.player.hp.max(0) as f32 / app.state.player.max_hp.max(1) as f32).clamp(0.0, 1.0);
    draw_rectangle(x0, y, inner_w, 8.0, Color::new(0.14, 0.18, 0.24, 1.0));
    draw_rectangle(x0, y, inner_w * hp_ratio, 8.0, col_emerald());
    y += 24.0;

    let ram_txt = format!(
        "KERNEL RAM: {}/{}  {}",
        app.state.player.ram,
        app.state.player.max_ram,
        lang.tr("(0 TURNOS POR HACK!)", "(0 TURNS PER HACK!)")
    );
    draw_text(&ram_txt, x0, y, 18.0, col_cyan());
    y += 8.0;
    let seg_w = (inner_w - (app.state.player.max_ram - 1).max(0) as f32 * 4.0)
        / app.state.player.max_ram.max(1) as f32;
    for i in 0..app.state.player.max_ram {
        let sx = x0 + i as f32 * (seg_w + 4.0);
        let filled = i < app.state.player.ram;
        draw_rectangle(
            sx,
            y,
            seg_w,
            9.0,
            if filled {
                col_cyan()
            } else {
                Color::new(0.14, 0.18, 0.25, 1.0)
            },
        );
    }
    y += 24.0;

    // Quick Tactical Action Strip (Mouse friendly!)
    let btn_w = (inner_w - 8.0) * 0.5;
    if draw_button(
        Rect::new(x0, y, btn_w, 28.0),
        lang.tr("DISPARAR [F]", "FIRE LASER [F]"),
        col_crimson(),
        false,
    ) {
        let (fx, fy) = app.state.player.facing;
        app.state.perform_action(PlayerAction::Shoot(fx, fy), lang);
    }
    if draw_button(
        Rect::new(x0 + btn_w + 8.0, y, btn_w, 28.0),
        lang.tr("+2 RAM [ESPACIO]", "+2 RAM [SPACE]"),
        col_cyan(),
        false,
    ) {
        app.state.perform_action(PlayerAction::Wait, lang);
    }
    y += 40.0;

    // Live Kernel Rule Matrix Header
    draw_text(
        lang.tr(
            "MATRIZ DEL KERNEL [1-5 / CLICK]",
            "LIVE KERNEL MATRIX [1-5 / CLICK]",
        ),
        x0,
        y,
        19.0,
        col_amber(),
    );
    y += 10.0;

    if let Some((ref flash, _)) = app.status_flash {
        draw_text(flash, x0, y + 14.0, 16.0, col_crimson());
        y += 18.0;
    }

    // 5 Rule Slots
    let mut pending_hack: Option<(usize, Behavior)> = None;
    for idx in 0..app.state.kernel.slots.len() {
        let slot = app.state.kernel.slots[idx];
        let is_sel = app.selected_slot == idx;
        let row_h = if is_sel { 86.0 } else { 38.0 };
        let r = Rect::new(x0, y, inner_w, row_h);

        let accent = if slot.locked_turns > 0 {
            col_crimson()
        } else if slot.behavior.is_beneficial_hack() {
            col_emerald()
        } else {
            col_cyan()
        };

        draw_rectangle(
            r.x,
            r.y,
            r.w,
            r.h,
            if is_sel {
                Color::new(0.10, 0.15, 0.24, 0.98)
            } else {
                Color::new(0.07, 0.10, 0.16, 0.92)
            },
        );
        draw_rectangle_lines(
            r.x,
            r.y,
            r.w,
            r.h,
            if is_sel { 2.0 } else { 1.0 },
            accent,
        );

        let header = if slot.locked_turns > 0 {
            format!(
                "[{}] {} => {} (LOCK {}T)",
                idx + 1,
                slot.subject.label(lang),
                slot.behavior.label(lang),
                slot.locked_turns
            )
        } else {
            format!(
                "[{}] {}  ==>  {}",
                idx + 1,
                slot.subject.label(lang),
                slot.behavior.label(lang)
            )
        };
        draw_text(&header, r.x + 8.0, r.y + 23.0, 17.0, accent);

        // Clicking header selects slot
        let (mx, my) = mouse_position();
        if Rect::new(r.x, r.y, r.w, 34.0).contains(Vec2::new(mx, my))
            && is_mouse_button_pressed(MouseButton::Left)
        {
            app.selected_slot = idx;
        }

        // Expanded Behavior Chips for selected slot
        if is_sel {
            let chips = app.state.kernel.available_for(slot.subject);
            let chip_w = ((inner_w - 16.0) / chips.len().max(1) as f32) - 4.0;
            for (ci, &b) in chips.iter().enumerate() {
                let cx = r.x + 8.0 + ci as f32 * (chip_w + 4.0);
                let cy = r.y + 34.0;
                let cost = app.state.effective_hack_cost(b);
                let active = b == slot.behavior;
                let lbl = if active {
                    format!("*{}", short_chip_name(b, lang))
                } else {
                    format!("{}({}R)", short_chip_name(b, lang), cost)
                };
                if draw_button(
                    Rect::new(cx, cy, chip_w, 26.0),
                    &lbl,
                    if active { col_emerald() } else { col_amber() },
                    active,
                ) && !active
                {
                    pending_hack = Some((idx, b));
                }
            }
            draw_text(
                slot.behavior.description(lang),
                r.x + 8.0,
                r.y + 77.0,
                14.5,
                col_muted(),
            );
        }

        y += row_h + 6.0;
    }

    if let Some((slot_i, beh)) = pending_hack {
        app.try_hack(slot_i, beh);
    }

    // Console Log at bottom of sidebar
    y += 8.0;
    draw_line(x0, y, x0 + inner_w, y, 1.0, Color::new(0.2, 0.3, 0.45, 0.7));
    y += 18.0;
    draw_text("SYSTEM_LOG://", x0, y, 15.0, col_muted());
    y += 18.0;
    let max_lines = ((side.y + side.h - y) / 17.0).floor().max(1.0) as usize;
    let start = app.state.logs.len().saturating_sub(max_lines);
    for line in &app.state.logs[start..] {
        draw_text(line, x0, y, 14.5, Color::new(0.75, 0.84, 0.95, 1.0));
        y += 17.0;
    }
}

fn short_chip_name(b: Behavior, lang: Lang) -> &'static str {
    match b {
        Behavior::SolidBlock => lang.tr("SOLIDO", "SOLID"),
        Behavior::PhaseGhost => lang.tr("FANTASMA", "GHOST"),
        Behavior::VolatileBomb => lang.tr("BOMBA", "BOMB"),
        Behavior::BurnDamage => lang.tr("QUEMAR", "BURN"),
        Behavior::GravityPull => lang.tr("ATRAER", "PULL"),
        Behavior::HuntPlayer => lang.tr("CAZAR_TU", "HUNT_YOU"),
        Behavior::HuntEnemies => lang.tr("TRAICION", "BETRAY"),
        Behavior::FleePanic => lang.tr("HUIR", "FLEE"),
        Behavior::FireLasers => lang.tr("LASER", "LASER"),
        Behavior::SelfDamage => lang.tr("AUTODANO", "OVERLOAD"),
        Behavior::LethalHit => lang.tr("LETAL", "LETHAL"),
        Behavior::HealPulse => lang.tr("CURAR", "HEAL"),
        Behavior::SwapPlaces => lang.tr("SWAP", "SWAP"),
        Behavior::Knockback => lang.tr("EMPUJE", "PUSH"),
        Behavior::FreezeStun => lang.tr("STUN", "STUN"),
    }
}

fn draw_upgrade_modal(app: &mut UiApp) {
    let sw = screen_width();
    let sh = screen_height();
    let lang = app.save.lang;

    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.01, 0.02, 0.05, 0.82));
    let mw = 620.0f32.min(sw - 40.0);
    let mh = 360.0;
    let mx = (sw - mw) * 0.5;
    let my = (sh - mh) * 0.5;

    draw_rectangle(mx, my, mw, mh, col_panel());
    draw_rectangle_lines(mx, my, mw, mh, 2.0, col_emerald());

    let title = lang.tr(
        "SECTOR COMPLETADO // ELIGE UN MODULO EXPLOIT",
        "SECTOR CLEARED // SELECT AN EXPLOIT UPGRADE",
    );
    draw_text(title, mx + 24.0, my + 42.0, 24.0, col_emerald());

    let choices = app.state.upgrade_choices.clone();
    let mut picked = None;
    for (i, choice) in choices.iter().enumerate() {
        let ry = my + 74.0 + i as f32 * 86.0;
        let rect = Rect::new(mx + 24.0, ry, mw - 48.0, 72.0);
        let label = format!(
            "[{}] {}  --  {}",
            i + 1,
            choice.title(lang),
            choice.subtitle(lang)
        );
        if draw_button(rect, &label, col_cyan(), false) {
            picked = Some(i);
        }
    }
    if let Some(idx) = picked {
        app.state.choose_upgrade(idx, lang);
    }
}

fn draw_endgame_modal(app: &mut UiApp) {
    let sw = screen_width();
    let sh = screen_height();
    let lang = app.save.lang;
    let won = app.state.phase == RunPhase::Victory;

    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.01, 0.02, 0.05, 0.84));
    let mw = 520.0f32.min(sw - 40.0);
    let mh = 290.0;
    let mx = (sw - mw) * 0.5;
    let my = (sh - mh) * 0.5;
    let accent = if won { col_emerald() } else { col_crimson() };

    draw_rectangle(mx, my, mw, mh, col_panel());
    draw_rectangle_lines(mx, my, mw, mh, 2.5, accent);

    let headline = if won {
        lang.tr(
            "VICTORIA // MAINFRAME AEGIS-9 HACKEADO!",
            "VICTORY // AEGIS-9 MAINFRAME BREACHED!",
        )
    } else {
        lang.tr(
            "SENAL PERDIDA // PROCESO ELIMINADO",
            "SIGNAL LOST // PROCESS TERMINATED",
        )
    };
    draw_text(headline, mx + 26.0, my + 52.0, 24.0, accent);

    let summary = format!(
        "SCORE: {}   |   SECTOR: {}/{}   |   HACKS: {}",
        app.state.score, app.state.sector, MAX_SECTORS, app.state.hacks_used_this_run
    );
    draw_text(&summary, mx + 26.0, my + 104.0, 20.0, WHITE);

    let best = format!(
        "{}: {}   |   {}: {}/{}",
        lang.tr("RECORD", "HIGH SCORE"),
        app.save.high_score,
        lang.tr("LOGROS", "ACHIEVEMENTS"),
        app.save.unlocked_achievements.len(),
        AchievementId::ALL.len()
    );
    draw_text(&best, mx + 26.0, my + 138.0, 18.0, col_amber());

    if draw_button(
        Rect::new(mx + 26.0, my + 185.0, mw - 52.0, 44.0),
        lang.tr("NUEVA INTRUSION [ENTER / R]", "NEW INTRUSION [ENTER / R]"),
        accent,
        true,
    ) {
        app.start_new_run();
    }
}

fn draw_help_overlay(app: &mut UiApp) {
    let sw = screen_width();
    let sh = screen_height();
    let lang = app.save.lang;

    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.01, 0.02, 0.05, 0.88));
    let mw = 680.0f32.min(sw - 40.0);
    let mh = 430.0f32.min(sh - 40.0);
    let mx = (sw - mw) * 0.5;
    let my = (sh - mh) * 0.5;

    draw_rectangle(mx, my, mw, mh, col_panel());
    draw_rectangle_lines(mx, my, mw, mh, 2.0, col_cyan());

    draw_text(
        lang.tr(
            "MANUAL DE INTRUSION // RULE//BREAKER",
            "INTRUSION MANUAL // RULE//BREAKER",
        ),
        mx + 24.0,
        my + 40.0,
        25.0,
        col_cyan(),
    );

    let lines = if lang == Lang::Es {
        [
            "1. INNOVACION: Las leyes fisicas y la IA enemiga son REGLAS VIVAS en el panel derecho.",
            "2. HACKEAR CUESTA 0 TURNOS: Gasta RAM haciendo click en [1-5] o pulsando Q/E/Tab.",
            "3. COMBOS EMERGENTES:",
            "   - [PLASMA => CURAR]: Pisa charcos de plasma para curarte +2 HP por turno!",
            "   - [CENTINELAS => TRAICION]: Los enemigos se atacan y destruyen entre si!",
            "   - [MUROS => FANTASMA]: Atraviesa paredes; restaura SOLIDO para aplastar enemigos!",
            "   - [LASERES => SWAP]: Dispara a un enemigo desde el plasma para intercambiar lugar!",
            "   - [MUROS => BOMBA]: Dispara a cualquier pared para detonar un area 3x3!",
            "4. CONTROLES: WASD/Flechas o Click para mover/golpear | Shift+Dir, Click-Der o [F] Laser.",
            "   Espacio = Esperar (+2 RAM) | [F2] Modo Bajo Hardware | [L] Idioma | [M] Audio.",
        ]
    } else {
        [
            "1. CORE MECHANIC: Physics and Enemy AI run on LIVE RULES in the right-hand Kernel Matrix.",
            "2. HACKING TAKES 0 TURNS: Spend RAM by clicking slots [1-5] or pressing Q/E/Tab.",
            "3. EMERGENT COMBOS:",
            "   - [PLASMA => HEAL]: Stand in hazardous plasma pools to heal +2 HP!",
            "   - [SENTINELS => BETRAY]: Watch enemies turn on each other in an AI civil war!",
            "   - [WALLS => GHOST]: Phase through walls; restore SOLID to crush phased enemies!",
            "   - [LASERS => SWAP]: Stand on plasma and shoot an enemy to swap places with them!",
            "   - [WALLS => BOMB]: Shoot any wall to trigger a devastating 3x3 explosion!",
            "4. CONTROLS: WASD/Arrows or Click to move/melee | Shift+Dir, Right-Click or [F] Laser.",
            "   Space = Wait (+2 RAM) | [F2] Low-Spec Mode | [L] Language | [M] Mute Audio.",
        ]
    };

    let mut y = my + 78.0;
    for l in lines {
        draw_text(l, mx + 24.0, y, 16.5, WHITE);
        y += 27.0;
    }

    if draw_button(
        Rect::new(mx + mw - 180.0, my + mh - 54.0, 156.0, 38.0),
        lang.tr("CERRAR [H/ESC]", "CLOSE [H/ESC]"),
        col_emerald(),
        true,
    ) {
        app.show_help = false;
    }
}

fn draw_toast_banners(app: &UiApp) {
    let sw = screen_width();
    let lang = app.save.lang;
    for (i, toast) in app.toasts.iter().enumerate() {
        let tw = 340.0;
        let th = 62.0;
        let tx = sw - tw - 18.0;
        let ty = 56.0 + i as f32 * 70.0;
        draw_rectangle(tx, ty, tw, th, Color::new(0.05, 0.14, 0.12, 0.96));
        draw_rectangle_lines(tx, ty, tw, th, 2.0, col_emerald());
        draw_text(
            lang.tr("LOGRO STEAM DESBLOQUEADO!", "STEAM ACHIEVEMENT UNLOCKED!"),
            tx + 12.0,
            ty + 22.0,
            15.0,
            col_amber(),
        );
        draw_text(
            toast.achievement.title(lang),
            tx + 12.0,
            ty + 46.0,
            19.0,
            col_emerald(),
        );
    }
}
