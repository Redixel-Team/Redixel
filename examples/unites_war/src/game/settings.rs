//! The settings screen: a window with a title bar, a close button and one tab
//! per group of options (game, video, controls, audio, effects, other).
//!
//! Every tab is a list of rows, a label on the left and its control on the
//! right, so the drawing and the clicks share one layout.

use super::{volume::Bus, *};

/// The window at the base resolution; it scales with the HUD.
const PANEL: Vec2 = Vec2::new(760.0, 460.0);
const TITLE_HEIGHT: f32 = 52.0;
const TAB_Y: f32 = 60.0;
const TAB_HEIGHT: f32 = 36.0;
const TAB_GAP: f32 = 4.0;
const MARGIN: f32 = 16.0;
const CONTENT_Y: f32 = 104.0;
const ROW_Y: f32 = 50.0;
const ROW_STEP: f32 = 44.0;
const ROW_HEIGHT: f32 = 32.0;
/// Where the controls start, from the content's left edge.
const CONTROL_X: f32 = 316.0;
const CHOICE_GAP: f32 = 6.0;

fn cyan() -> Color {
    Color::from_rgba8(92, 210, 222, 255)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SettingsTab {
    #[default]
    Game,
    Video,
    Controls,
    Audio,
    Effects,
    Other,
}

impl SettingsTab {
    pub(super) const ALL: [Self; 6] = [
        Self::Game,
        Self::Video,
        Self::Controls,
        Self::Audio,
        Self::Effects,
        Self::Other,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Game => "JOGO",
            Self::Video => "VÍDEO",
            Self::Controls => "CONTROLES",
            Self::Audio => "ÁUDIO",
            Self::Effects => "EFEITOS",
            Self::Other => "OUTRO",
        }
    }

    /// The cyan heading over the tab's rows.
    fn heading(self) -> &'static str {
        match self {
            Self::Game => "CÂMERA DA BATALHA",
            Self::Video => "JANELA",
            Self::Controls => "TECLAS",
            Self::Audio => "VOLUME",
            Self::Effects => "EFEITOS DE COMBATE",
            Self::Other => "OUTRO",
        }
    }

    pub(super) fn settings(self) -> &'static [Setting] {
        match self {
            Self::Game => &[Setting::EdgeScroll, Setting::CameraSpeed],
            Self::Video => &[Setting::WindowMode, Setting::Resolution],
            Self::Controls => &[],
            Self::Audio => &[Setting::MasterVolume, Setting::MusicVolume, Setting::EffectsVolume],
            Self::Effects => &[
                Setting::ScreenShake,
                Setting::HitPause,
                Setting::Numbers,
                Setting::FlyingCoins,
            ],
            Self::Other => &[Setting::ShowFps, Setting::RestoreDefaults],
        }
    }

    fn step(self, by: isize) -> Self {
        let index = Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0) as isize;
        Self::ALL[(index + by).rem_euclid(Self::ALL.len() as isize) as usize]
    }
}

const TOGGLE: &[&str] = &["DESLIGADO", "LIGADO"];

/// What the controls tab lists: keys and what they do.
const KEYS: [(&str, &str); 12] = [
    ("1 2 3 4 6", "RECRUTAR TROPAS"),
    ("5", "CONVOCAR O CHEFE"),
    ("W", "FÚRIA DO CHEFE"),
    ("Q", "RAIO"),
    ("E", "METEORO"),
    ("S", "ARANHA"),
    ("ESPAÇO", "PAUSAR"),
    ("A D SETAS", "MOVER A CÂMERA"),
    ("HOME", "VOLTAR À BASE"),
    ("R", "REINICIAR A BATALHA"),
    ("ENTER", "CONFIRMAR"),
    ("ESC", "MENU DA PARTIDA OU VOLTAR"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Setting {
    EdgeScroll,
    CameraSpeed,
    WindowMode,
    Resolution,
    MasterVolume,
    MusicVolume,
    EffectsVolume,
    ScreenShake,
    HitPause,
    Numbers,
    FlyingCoins,
    ShowFps,
    RestoreDefaults,
}

enum Control {
    /// Side-by-side buttons, one of them lit.
    Choice(&'static [&'static str]),
    Volume(Bus),
    /// A single button that does something once.
    Button(&'static str),
}

impl Setting {
    fn label(self) -> &'static str {
        match self {
            Self::EdgeScroll => "MOVER PELA BORDA",
            Self::CameraSpeed => "VELOCIDADE",
            Self::WindowMode => "MODO",
            Self::Resolution => "RESOLUÇÃO",
            Self::MasterVolume => "GERAL",
            Self::MusicVolume => "MÚSICA",
            Self::EffectsVolume => "SONS DO JOGO",
            Self::ScreenShake => "TREMOR DA TELA",
            Self::HitPause => "PAUSA NOS GOLPES",
            Self::Numbers => "NÚMEROS DE DANO",
            Self::FlyingCoins => "MOEDAS VOANDO",
            Self::ShowFps => "MOSTRAR FPS",
            Self::RestoreDefaults => "OPÇÕES PADRÃO",
        }
    }

    fn control(self) -> Control {
        match self {
            Self::CameraSpeed => Control::Choice(&["LENTA", "NORMAL", "RÁPIDA"]),
            Self::WindowMode => Control::Choice(&["JANELA", "TELA CHEIA"]),
            Self::Resolution => Control::Choice(&["960X540", "1280X720", "1366X768", "1600X900", "1920X1080"]),
            Self::MasterVolume => Control::Volume(Bus::Master),
            Self::MusicVolume => Control::Volume(Bus::Channel(AudioChannel::Music)),
            Self::EffectsVolume => Control::Volume(Bus::Channel(AudioChannel::Sfx)),
            Self::RestoreDefaults => Control::Button("RESTAURAR"),
            _ => Control::Choice(TOGGLE),
        }
    }
}

impl UnitesWar {
    pub(super) fn settings_panel_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        let size = PANEL * Self::view_scale(width, height);
        ((Vec2::new(width, height) - size) * 0.5, size)
    }

    /// A rectangle given in base pixels from the window's corner.
    fn settings_rect(pos: Vec2, size: Vec2, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (panel, _) = Self::settings_panel_rect(width, height);
        (panel + pos * s, size * s)
    }

    pub(super) fn settings_close_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        Self::settings_rect(Vec2::new(PANEL.x - 48.0, 9.0), Vec2::splat(34.0), width, height)
    }

    pub(super) fn settings_tab_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let count = SettingsTab::ALL.len() as f32;
        let tab_width = (PANEL.x - MARGIN * 2.0 - TAB_GAP * (count - 1.0)) / count;
        Self::settings_rect(
            Vec2::new(MARGIN + index as f32 * (tab_width + TAB_GAP), TAB_Y),
            Vec2::new(tab_width, TAB_HEIGHT),
            width,
            height,
        )
    }

    fn settings_content_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        Self::settings_rect(
            Vec2::new(MARGIN, CONTENT_Y),
            Vec2::new(PANEL.x - MARGIN * 2.0, PANEL.y - CONTENT_Y - MARGIN),
            width,
            height,
        )
    }

    /// The whole of a row, label and control.
    fn settings_row_rect(row: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        Self::settings_rect(
            Vec2::new(MARGIN + 8.0, CONTENT_Y + ROW_Y + row as f32 * ROW_STEP),
            Vec2::new(PANEL.x - MARGIN * 2.0 - 16.0, ROW_HEIGHT),
            width,
            height,
        )
    }

    pub(super) fn settings_control_rect(row: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        Self::settings_rect(
            Vec2::new(MARGIN + CONTROL_X, CONTENT_Y + ROW_Y + row as f32 * ROW_STEP),
            Vec2::new(PANEL.x - MARGIN * 2.0 - CONTROL_X - 16.0, ROW_HEIGHT),
            width,
            height,
        )
    }

    /// One of `count` side-by-side buttons in a row's control area.
    pub(super) fn settings_choice_rect(
        row: usize,
        option: usize,
        count: usize,
        width: f32,
        height: f32,
    ) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (pos, size) = Self::settings_control_rect(row, width, height);
        let gap = CHOICE_GAP * s;
        let button = (size.x - gap * (count.max(1) - 1) as f32) / count.max(1) as f32;
        (pos + Vec2::new(option as f32 * (button + gap), 0.0), Vec2::new(button, size.y))
    }

    fn settings_button_rect(row: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (pos, size) = Self::settings_control_rect(row, width, height);
        (pos, Vec2::new(180.0 * s, size.y))
    }

    /// The option a choice row shows lit, if any.
    fn setting_choice(&self, setting: Setting, ctx: &dyn GameContext<Action>) -> Option<usize> {
        match setting {
            Setting::WindowMode => Some(ctx.is_fullscreen() as usize),
            // Full screen takes the monitor's size, whatever is chosen here.
            Setting::Resolution => (!ctx.is_fullscreen()).then_some(self.selected_resolution),
            _ => self.setting_option(setting),
        }
    }

    /// The lit option of a setting kept in `opcoes.txt`.
    fn setting_option(&self, setting: Setting) -> Option<usize> {
        let options = &self.options;
        let toggle = |on: bool| Some(on as usize);
        match setting {
            Setting::EdgeScroll => toggle(options.edge_scroll),
            Setting::CameraSpeed => CameraSpeed::ALL.iter().position(|speed| *speed == options.camera_speed),
            Setting::ScreenShake => toggle(options.screen_shake),
            Setting::HitPause => toggle(options.hit_pause),
            Setting::Numbers => toggle(options.numbers),
            Setting::FlyingCoins => toggle(options.flying_coins),
            Setting::ShowFps => toggle(options.show_fps),
            Setting::WindowMode
            | Setting::Resolution
            | Setting::MasterVolume
            | Setting::MusicVolume
            | Setting::EffectsVolume
            | Setting::RestoreDefaults => None,
        }
    }

    pub(super) fn apply_setting(&mut self, setting: Setting, option: usize, ctx: &mut dyn GameContext<Action>) {
        match setting {
            Setting::WindowMode => self.apply_window_mode(option == 1, ctx),
            Setting::Resolution => self.apply_resolution(option, ctx),
            _ => self.apply_option(setting, option),
        }
    }

    /// The settings kept in `opcoes.txt`; saves them at once.
    fn apply_option(&mut self, setting: Setting, option: usize) {
        let on = option == 1;
        let options = &mut self.options;
        match setting {
            Setting::EdgeScroll => options.edge_scroll = on,
            Setting::CameraSpeed => options.camera_speed = CameraSpeed::ALL[option.min(CameraSpeed::ALL.len() - 1)],
            Setting::ScreenShake => options.screen_shake = on,
            Setting::HitPause => options.hit_pause = on,
            Setting::Numbers => options.numbers = on,
            Setting::FlyingCoins => options.flying_coins = on,
            Setting::ShowFps => options.show_fps = on,
            Setting::RestoreDefaults => options.restore_defaults(),
            Setting::WindowMode
            | Setting::Resolution
            | Setting::MasterVolume
            | Setting::MusicVolume
            | Setting::EffectsVolume => return,
        }
        options.save();
    }

    /// Back where the settings were opened from: the title menu, or the
    /// battle's Esc menu.
    pub(super) fn close_settings(&mut self) {
        self.screen = self.settings_return;
    }

    /// Keys on the settings screen: Esc closes it, the arrows change tab.
    pub(super) fn handle_settings_keys(&mut self, ctx: &dyn GameContext<Action>) {
        if ctx.input().just_pressed(Action::Exit) {
            self.close_settings();
        } else if ctx.input().just_pressed(Action::CameraRight) {
            self.settings_tab = self.settings_tab.step(1);
            self.click();
        } else if ctx.input().just_pressed(Action::CameraLeft) {
            self.settings_tab = self.settings_tab.step(-1);
            self.click();
        }
    }

    pub(super) fn handle_settings_click(
        &mut self,
        mouse: Vec2,
        width: f32,
        height: f32,
        ctx: &mut dyn GameContext<Action>,
    ) {
        let hit = |(pos, size): (Vec2, Vec2)| Self::point_in_rect(mouse, pos, size);
        if hit(Self::settings_close_rect(width, height)) {
            self.click();
            self.close_settings();
            return;
        }
        for (index, tab) in SettingsTab::ALL.into_iter().enumerate() {
            if hit(Self::settings_tab_rect(index, width, height)) {
                self.click();
                self.settings_tab = tab;
                return;
            }
        }
        let s = Self::view_scale(width, height);
        for (row, setting) in self.settings_tab.settings().iter().copied().enumerate() {
            match setting.control() {
                Control::Choice(labels) => {
                    for option in 0..labels.len() {
                        if hit(Self::settings_choice_rect(row, option, labels.len(), width, height)) {
                            self.click();
                            self.apply_setting(setting, option, ctx);
                            return;
                        }
                    }
                }
                Control::Volume(bus) => {
                    let control = Self::settings_control_rect(row, width, height);
                    if self.handle_volume_click(bus, control, mouse, s, ctx) {
                        return;
                    }
                }
                Control::Button(_) => {
                    if hit(Self::settings_button_rect(row, width, height)) {
                        self.click();
                        self.apply_setting(setting, 0, ctx);
                        return;
                    }
                }
            }
        }
    }

    pub(super) fn draw_settings(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        self.draw_forest_world(ctx, width, height);
        ctx.draw_rect(Vec2::ZERO, Vec2::new(width, height), Color::from_rgba8(8, 14, 12, 150));
        let s = Self::view_scale(width, height);
        let mouse = ctx.input().mouse_position();
        let hovered = |(pos, size): (Vec2, Vec2)| mouse.is_some_and(|m| Self::point_in_rect(m, pos, size));

        // The window and its title bar.
        let (panel, panel_size) = Self::settings_panel_rect(width, height);
        ctx.draw_rect(panel + Vec2::new(6.0, 8.0) * s, panel_size, Color::from_rgba8(0, 0, 0, 90));
        ctx.draw_rect(panel, panel_size, Color::from_rgba8(12, 26, 20, 255));
        ctx.draw_rect(
            panel + Vec2::splat(2.0 * s),
            panel_size - Vec2::splat(4.0 * s),
            Color::from_rgba8(27, 52, 42, 255),
        );
        ctx.draw_rect(
            panel + Vec2::splat(2.0 * s),
            Vec2::new(panel_size.x - 4.0 * s, TITLE_HEIGHT * s),
            Color::from_rgba8(20, 40, 32, 255),
        );
        Self::draw_text(
            ctx,
            "CONFIGURAÇÕES",
            panel + Vec2::new(22.0, 19.0) * s,
            2.4 * s,
            Color::from_rgba8(238, 242, 232, 255),
        );

        let close = Self::settings_close_rect(width, height);
        Self::draw_close_button(ctx, close, hovered(close), s);

        for (index, tab) in SettingsTab::ALL.into_iter().enumerate() {
            let rect = Self::settings_tab_rect(index, width, height);
            let selected = tab == self.settings_tab;
            Self::draw_settings_tab(ctx, rect, tab.title(), selected, hovered(rect), s);
        }

        // The tab's page.
        let (content, content_size) = Self::settings_content_rect(width, height);
        ctx.draw_rect(content, content_size, Color::from_rgba8(18, 37, 30, 255));
        Self::draw_text(
            ctx,
            self.settings_tab.heading(),
            content + Vec2::new(20.0, 16.0) * s,
            1.6 * s,
            cyan(),
        );
        ctx.draw_rect(
            content + Vec2::new(20.0, 34.0) * s,
            Vec2::new(content_size.x - 40.0 * s, 1.0 * s.max(1.0)),
            cyan().with_alpha(0.35),
        );

        match self.settings_tab {
            SettingsTab::Controls => Self::draw_key_list(ctx, content, content_size, s),
            tab => {
                for (row, setting) in tab.settings().iter().copied().enumerate() {
                    self.draw_setting_row(ctx, row, setting, width, height);
                }
            }
        }
        match self.settings_tab {
            SettingsTab::Video => {
                let current = format!(
                    "ATUAL: {} X {}  {}",
                    width as u32,
                    height as u32,
                    if ctx.is_fullscreen() { "TELA CHEIA" } else { "JANELA" }
                );
                let (row, _) = Self::settings_row_rect(2, width, height);
                Self::draw_text(ctx, &current, row + Vec2::new(8.0, 12.0) * s, 1.3 * s, Self::settings_note());
            }
            SettingsTab::Other => {
                let (row, _) = Self::settings_row_rect(3, width, height);
                for (line, text) in [
                    "UNITES WAR, FEITO COM A ENGINE REDIXEL.",
                    "MÚSICA E SONS SÃO GERADOS PELO PRÓPRIO JOGO.",
                    "AS OPÇÕES FICAM SALVAS PARA A PRÓXIMA VEZ.",
                ]
                .into_iter()
                .enumerate()
                {
                    let at = row + Vec2::new(8.0, line as f32 * 22.0) * s;
                    Self::draw_text(ctx, text, at, 1.25 * s, Self::settings_note());
                }
            }
            _ => {}
        }
    }

    fn settings_note() -> Color {
        Color::from_rgba8(140, 165, 152, 255)
    }

    fn draw_close_button(ctx: &mut dyn GameContext<Action>, (pos, size): (Vec2, Vec2), hovered: bool, s: f32) {
        ctx.draw_rect(pos, size, Color::from_rgba8(96, 24, 22, 255));
        ctx.draw_rect(
            pos + Vec2::splat(2.0 * s),
            size - Vec2::splat(4.0 * s),
            if hovered {
                Color::from_rgba8(218, 74, 62, 255)
            } else {
                Color::from_rgba8(178, 52, 46, 255)
            },
        );
        let inset = 10.0 * s;
        let (a, b) = (pos + Vec2::splat(inset), pos + size - Vec2::splat(inset));
        Self::draw_line(ctx, a, b, 3.0 * s, Color::WHITE);
        Self::draw_line(ctx, Vec2::new(b.x, a.y), Vec2::new(a.x, b.y), 3.0 * s, Color::WHITE);
    }

    fn draw_settings_tab(
        ctx: &mut dyn GameContext<Action>,
        (pos, size): (Vec2, Vec2),
        title: &str,
        selected: bool,
        hovered: bool,
        s: f32,
    ) {
        let fill = match (selected, hovered) {
            (true, _) => Color::from_rgba8(66, 108, 88, 255),
            (false, true) => Color::from_rgba8(44, 80, 65, 255),
            (false, false) => Color::from_rgba8(32, 61, 50, 255),
        };
        ctx.draw_rect(pos, size, fill);
        if selected {
            // White corner brackets mark the open tab.
            let (long, thick) = (9.0 * s, 2.0 * s);
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                let across = pos + Vec2::new(x * (size.x - long), y * (size.y - thick));
                let down = pos + Vec2::new(x * (size.x - thick), y * (size.y - long));
                ctx.draw_rect(across, Vec2::new(long, thick), Color::WHITE);
                ctx.draw_rect(down, Vec2::new(thick, long), Color::WHITE);
            }
        }
        let color = if selected {
            Color::WHITE
        } else {
            Color::from_rgba8(176, 200, 186, 255)
        };
        Self::draw_text_centered(ctx, title, pos.x + size.x * 0.5, pos.y + size.y * 0.5 - 4.5 * s, 1.4 * s, color);
    }

    fn draw_setting_row(
        &self,
        ctx: &mut dyn GameContext<Action>,
        row: usize,
        setting: Setting,
        width: f32,
        height: f32,
    ) {
        let s = Self::view_scale(width, height);
        let mouse = ctx.input().mouse_position();
        let hovered = |(pos, size): (Vec2, Vec2)| mouse.is_some_and(|m| Self::point_in_rect(m, pos, size));
        let (row_pos, row_size) = Self::settings_row_rect(row, width, height);
        if hovered((row_pos, row_size)) {
            ctx.draw_rect(row_pos, row_size, Color::from_rgba8(255, 255, 255, 12));
        }
        Self::draw_text(
            ctx,
            setting.label(),
            row_pos + Vec2::new(8.0 * s, row_size.y * 0.5 - 5.0 * s),
            1.45 * s,
            Color::from_rgba8(214, 226, 216, 255),
        );
        match setting.control() {
            Control::Choice(labels) => {
                let lit = self.setting_choice(setting, ctx);
                for (option, label) in labels.iter().enumerate() {
                    let rect = Self::settings_choice_rect(row, option, labels.len(), width, height);
                    let selected = lit == Some(option);
                    let color = match (selected, hovered(rect)) {
                        (true, true) => Color::from_rgba8(81, 157, 99, 255),
                        (true, false) => Color::from_rgba8(55, 116, 72, 255),
                        (false, true) => Color::from_rgba8(63, 104, 128, 255),
                        (false, false) => Color::from_rgba8(43, 64, 72, 255),
                    };
                    Self::draw_prism(ctx, rect.0, rect.1, Vec2::new(3.0, -3.0) * s, color);
                    let text = if selected {
                        Color::from_rgba8(249, 220, 137, 255)
                    } else {
                        Color::WHITE
                    };
                    // Narrow buttons, like the five resolutions, get smaller text.
                    let scale = (1.3 * s).min((rect.1.x - 8.0 * s) / Self::text_width(label, 1.0));
                    Self::draw_text_centered(
                        ctx,
                        label,
                        rect.0.x + rect.1.x * 0.5,
                        rect.0.y + rect.1.y * 0.5 - 3.5 * scale,
                        scale,
                        text,
                    );
                }
            }
            Control::Volume(bus) => {
                Self::draw_volume_slider(ctx, bus, Self::settings_control_rect(row, width, height), s);
            }
            Control::Button(label) => {
                let rect = Self::settings_button_rect(row, width, height);
                let color = if hovered(rect) {
                    Color::from_rgba8(132, 72, 61, 255)
                } else {
                    Color::from_rgba8(91, 58, 54, 255)
                };
                Self::draw_prism(ctx, rect.0, rect.1, Vec2::new(3.0, -3.0) * s, color);
                Self::draw_text_centered(
                    ctx,
                    label,
                    rect.0.x + rect.1.x * 0.5,
                    rect.0.y + rect.1.y * 0.5 - 4.5 * s,
                    1.3 * s,
                    Color::WHITE,
                );
            }
        }
    }

    /// The keys in two columns, each a key cap and what it does.
    fn draw_key_list(ctx: &mut dyn GameContext<Action>, content: Vec2, content_size: Vec2, s: f32) {
        let per_column = KEYS.len().div_ceil(2);
        let column_width = (content_size.x - 40.0 * s) * 0.5;
        for (index, (key, action)) in KEYS.into_iter().enumerate() {
            let column = (index / per_column) as f32;
            let line = (index % per_column) as f32;
            let at = content + Vec2::new(20.0 * s + column * column_width, (48.0 + line * 30.0) * s);
            let cap = Vec2::new(78.0, 22.0) * s;
            Self::draw_prism(ctx, at, cap, Vec2::new(2.0, -2.0) * s, Color::from_rgba8(46, 70, 62, 255));
            Self::draw_text_centered(ctx, key, at.x + cap.x * 0.5, at.y + 7.0 * s, 1.15 * s, Color::WHITE);
            Self::draw_text(
                ctx,
                action,
                at + Vec2::new(cap.x + 12.0 * s, 7.0 * s),
                1.25 * s,
                Color::from_rgba8(214, 226, 216, 255),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(f32, f32); 3] = [(960.0, 540.0), (1366.0, 768.0), (1920.0, 1080.0)];

    fn inside((pos, size): (Vec2, Vec2), (outer, outer_size): (Vec2, Vec2)) -> bool {
        pos.x >= outer.x - 0.01
            && pos.y >= outer.y - 0.01
            && pos.x + size.x <= outer.x + outer_size.x + 0.01
            && pos.y + size.y <= outer.y + outer_size.y + 0.01
    }

    #[test]
    fn the_window_tabs_and_rows_fit_every_resolution() {
        for (width, height) in SIZES {
            let panel = UnitesWar::settings_panel_rect(width, height);
            assert!(inside(panel, (Vec2::ZERO, Vec2::new(width, height))));
            assert!(inside(UnitesWar::settings_close_rect(width, height), panel));
            let content = UnitesWar::settings_content_rect(width, height);
            let mut last_tab_end = panel.0.x;
            for index in 0..SettingsTab::ALL.len() {
                let tab = UnitesWar::settings_tab_rect(index, width, height);
                assert!(inside(tab, panel));
                assert!(tab.0.x >= last_tab_end, "tabs do not overlap");
                assert!(tab.0.y + tab.1.y < content.0.y);
                last_tab_end = tab.0.x + tab.1.x;
            }
            for tab in SettingsTab::ALL {
                for (row, setting) in tab.settings().iter().enumerate() {
                    assert!(inside(UnitesWar::settings_row_rect(row, width, height), content));
                    if let Control::Choice(labels) = setting.control() {
                        let last = UnitesWar::settings_choice_rect(row, labels.len() - 1, labels.len(), width, height);
                        assert!(inside(last, UnitesWar::settings_control_rect(row, width, height)));
                    }
                }
            }
        }
    }

    #[test]
    fn every_tab_title_and_label_has_a_glyph_for_each_letter() {
        let texts = SettingsTab::ALL
            .into_iter()
            .flat_map(|tab| [tab.title(), tab.heading()])
            .chain(
                SettingsTab::ALL
                    .into_iter()
                    .flat_map(|tab| tab.settings().iter().map(|s| s.label())),
            )
            .chain(KEYS.into_iter().flat_map(|(key, action)| [key, action]))
            .chain(["CONFIGURAÇÕES"]);
        for text in texts {
            for character in text.chars().filter(|c| *c != ' ') {
                assert!(UnitesWar::has_glyph(character), "no glyph for {character:?} in {text}");
            }
        }
    }

    #[test]
    fn the_resolution_buttons_name_the_resolutions_they_pick() {
        let Control::Choice(labels) = Setting::Resolution.control() else {
            panic!("the resolution is a choice");
        };
        assert_eq!(labels.len(), RESOLUTIONS.len());
        for (label, resolution) in labels.iter().zip(RESOLUTIONS) {
            assert_eq!(*label, format!("{}X{}", resolution.width, resolution.height));
        }
    }

    #[test]
    fn tabs_open_on_click_and_the_arrows_cycle_through_them() {
        assert_eq!(SettingsTab::Game.step(-1), SettingsTab::Other);
        assert_eq!(SettingsTab::Other.step(1), SettingsTab::Game);
        assert_eq!(SettingsTab::Video.step(1), SettingsTab::Controls);
        for tab in SettingsTab::ALL {
            assert!(tab.settings().len() <= 6, "{tab:?} rows stay on its page");
        }
    }

    #[test]
    fn choosing_an_option_changes_it() {
        let mut game = UnitesWar::new();
        game.apply_option(Setting::CameraSpeed, 2);
        assert_eq!(game.options.camera_speed, CameraSpeed::Fast);
        assert_eq!(game.setting_option(Setting::CameraSpeed), Some(2));
        game.apply_option(Setting::ScreenShake, 0);
        assert!(!game.options.screen_shake);
        assert_eq!(game.setting_option(Setting::ScreenShake), Some(0));
        game.apply_option(Setting::RestoreDefaults, 0);
        assert!(game.options.screen_shake);
        assert_eq!(game.options.camera_speed, CameraSpeed::Normal);
    }
}
