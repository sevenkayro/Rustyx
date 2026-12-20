use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    // Gradient
    pub gradient_enabled: bool,
    pub grad_color1: String,
    pub grad_color2: String,
    pub grad_angle: u32,
    pub apply_to_chrome: bool,

    // Tiny twinkling stars
    pub stars_enabled: bool,
    pub stars_count: u32,
    pub stars_size: f32,
    pub stars_twinkle: bool,
    pub stars_opacity: f32,
    pub stars_color: String,

    // Tiny drifting snowflakes
    pub snow_enabled: bool,
    pub snow_count: u32,
    pub snow_size: f32,
    pub snow_speed: f32,
    pub snow_drift: f32,
    pub snow_opacity: f32,
    pub snow_color: String,

    // New tab elements
    pub newtab_clock: bool,
    pub newtab_search: bool,
    pub newtab_links: bool,

    // UI accent color (restrained, non-AI-slop default: warm muted amber/stone)
    pub accent_color: String,
    pub preset_name: String,
    /// Toolbar position: "top" | "bottom" | "left" | "right"
    pub toolbar_position: String,

    // 5 extra atmosphere effects (in addition to stars & snow)
    pub rain_enabled: bool,
    pub rain_count: u32,
    pub rain_size: f32,
    pub rain_speed: f32,
    pub rain_opacity: f32,
    pub rain_color: String,

    pub fireflies_enabled: bool,
    pub fireflies_count: u32,
    pub fireflies_size: f32,
    pub fireflies_speed: f32,
    pub fireflies_opacity: f32,
    pub fireflies_color: String,

    pub embers_enabled: bool,
    pub embers_count: u32,
    pub embers_size: f32,
    pub embers_speed: f32,
    pub embers_opacity: f32,
    pub embers_color: String,

    pub petals_enabled: bool,
    pub petals_count: u32,
    pub petals_size: f32,
    pub petals_speed: f32,
    pub petals_opacity: f32,
    pub petals_color: String,

    pub sparks_enabled: bool,
    pub sparks_count: u32,
    pub sparks_size: f32,
    pub sparks_speed: f32,
    pub sparks_opacity: f32,
    pub sparks_color: String,

    // Aurora Borealis flowing background effect (matches user's uploaded Aurora theme)
    pub aurora_enabled: bool,
    pub aurora_color1: String,
    pub aurora_color2: String,
    pub aurora_color3: String,
    pub aurora_intensity: f32,

    // Tab & bookmarks bar display mode: "both" | "icon" | "text"
    pub tab_display_mode: String,
    pub bookmarks_display_mode: String,

    // Smart Tab Suspension
    pub suspend_after_secs: u64,
    pub discard_after_secs: u64,

    // Bookmarks bar & Google Search Rustyx styling
    pub bookmarks_bar_enabled: bool,
    pub google_rustyx_style: bool,

    // Dark Web Pages
    pub dark_pages_enabled: bool,

    // Notification Control ("block_all" | "ask")
    pub notifications_mode: String,
    pub notifications_paused_until: u64,

    // Minimalist floating Toast Notifications
    pub toast_enabled: bool,
    pub toast_position: String,
    pub toast_bg_color: String,
    pub toast_opacity: f32,
    pub toast_neon_enabled: bool,
    pub toast_neon_color1: String,
    pub toast_neon_color2: String,
    pub toast_duration_ms: u32,
    pub toast_fade_in_ms: u32,
    pub toast_fade_out_ms: u32,
    pub toast_radius: u32,

    // Google Account & Bookmarks Sync
    pub google_sync_accepted: bool,
    pub google_signed_in: bool,

    // Customizable keyboard shortcuts (action -> combo string like "Ctrl+T")
    pub shortcuts: BTreeMap<String, String>,
}

pub fn default_shortcuts() -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    m.insert("new_tab".to_string(), "Ctrl+T".to_string());
    m.insert("close_tab".to_string(), "Ctrl+W".to_string());
    m.insert("focus_omnibox".to_string(), "Ctrl+L".to_string());
    m.insert("reload".to_string(), "Ctrl+R".to_string());
    m.insert("bookmark".to_string(), "Ctrl+D".to_string());
    m.insert("next_tab".to_string(), "Ctrl+Tab".to_string());
    m.insert("devtools".to_string(), "F12".to_string());
    m.insert("settings".to_string(), "Ctrl+,".to_string());
    m
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            gradient_enabled: true,
            grad_color1: "#161614".to_string(),
            grad_color2: "#222426".to_string(),
            grad_angle: 135,
            apply_to_chrome: true,

            stars_enabled: false,
            stars_count: 65,
            stars_size: 1.5,
            stars_twinkle: true,
            stars_opacity: 0.72,
            stars_color: "#f2efe6".to_string(),

            snow_enabled: false,
            snow_count: 48,
            snow_size: 2.0,
            snow_speed: 0.65,
            snow_drift: 0.35,
            snow_opacity: 0.68,
            snow_color: "#eaf2f8".to_string(),

            newtab_clock: true,
            newtab_search: true,
            newtab_links: true,

            accent_color: "#c8a26d".to_string(),
            preset_name: "graphite".to_string(),
            toolbar_position: "top".to_string(),

            rain_enabled: false,
            rain_count: 55,
            rain_size: 1.0,
            rain_speed: 1.0,
            rain_opacity: 0.32,
            rain_color: "#aacdeb".to_string(),

            fireflies_enabled: false,
            fireflies_count: 28,
            fireflies_size: 1.8,
            fireflies_speed: 1.0,
            fireflies_opacity: 0.72,
            fireflies_color: "#d7e691".to_string(),

            embers_enabled: false,
            embers_count: 35,
            embers_size: 1.4,
            embers_speed: 1.0,
            embers_opacity: 0.65,
            embers_color: "#e88a48".to_string(),

            petals_enabled: false,
            petals_count: 24,
            petals_size: 2.0,
            petals_speed: 1.0,
            petals_opacity: 0.55,
            petals_color: "#e8afbe".to_string(),

            sparks_enabled: false,
            sparks_count: 30,
            sparks_size: 1.5,
            sparks_speed: 1.0,
            sparks_opacity: 0.75,
            sparks_color: "#ffd078".to_string(),

            aurora_enabled: false,
            aurora_color1: "#00E6B0".to_string(),
            aurora_color2: "#00FFC3".to_string(),
            aurora_color3: "#A000FF".to_string(),
            aurora_intensity: 0.52,

            tab_display_mode: "both".to_string(),
            bookmarks_display_mode: "icon".to_string(),

            suspend_after_secs: 120,
            discard_after_secs: 600,

            bookmarks_bar_enabled: true,
            google_rustyx_style: true,

            dark_pages_enabled: false,

            notifications_mode: "block_all".to_string(),
            notifications_paused_until: 0,

            toast_enabled: true,
            toast_position: "bottom_right".to_string(),
            toast_bg_color: "#080B12".to_string(),
            toast_opacity: 0.88,
            toast_neon_enabled: true,
            toast_neon_color1: "#00E5FF".to_string(),
            toast_neon_color2: "#00FF85".to_string(),
            toast_duration_ms: 2000,
            toast_fade_in_ms: 180,
            toast_fade_out_ms: 260,
            toast_radius: 8,

            google_sync_accepted: false,
            google_signed_in: false,
            shortcuts: default_shortcuts(),
        }
    }
}

impl AppearanceSettings {
    pub fn from_json(json: &str) -> Self {
        serde_json::from_str::<AppearanceSettings>(json)
            .unwrap_or_default()
            .sanitized()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn sanitized(mut self) -> Self {
        self.grad_angle %= 360;
        self.stars_count = self.stars_count.clamp(10, 220);
        self.stars_size = self.stars_size.clamp(0.7, 3.0);
        self.stars_opacity = self.stars_opacity.clamp(0.1, 1.0);
        self.snow_count = self.snow_count.clamp(10, 180);
        self.snow_size = self.snow_size.clamp(1.0, 4.0);
        self.snow_speed = self.snow_speed.clamp(0.15, 2.5);
        self.snow_drift = self.snow_drift.clamp(0.0, 1.6);
        self.snow_opacity = self.snow_opacity.clamp(0.1, 1.0);
        if parse_hex_rgb(&self.grad_color1).is_none() {
            self.grad_color1 = "#161614".to_string();
        }
        if parse_hex_rgb(&self.grad_color2).is_none() {
            self.grad_color2 = "#222426".to_string();
        }
        if parse_hex_rgb(&self.stars_color).is_none() {
            self.stars_color = "#f2efe6".to_string();
        }
        if parse_hex_rgb(&self.snow_color).is_none() {
            self.snow_color = "#eaf2f8".to_string();
        }
        if parse_hex_rgb(&self.accent_color).is_none() {
            self.accent_color = "#c8a26d".to_string();
        }
        if !matches!(
            self.toolbar_position.as_str(),
            "top" | "bottom" | "left" | "right"
        ) {
            self.toolbar_position = "top".to_string();
        }
        self.rain_count = self.rain_count.clamp(10, 180);
        self.rain_size = self.rain_size.clamp(0.4, 3.0);
        self.rain_speed = self.rain_speed.clamp(0.2, 3.0);
        self.rain_opacity = self.rain_opacity.clamp(0.1, 1.0);

        self.fireflies_count = self.fireflies_count.clamp(6, 100);
        self.fireflies_size = self.fireflies_size.clamp(0.8, 4.0);
        self.fireflies_speed = self.fireflies_speed.clamp(0.2, 3.0);
        self.fireflies_opacity = self.fireflies_opacity.clamp(0.1, 1.0);

        self.embers_count = self.embers_count.clamp(8, 120);
        self.embers_size = self.embers_size.clamp(0.6, 4.0);
        self.embers_speed = self.embers_speed.clamp(0.2, 3.0);
        self.embers_opacity = self.embers_opacity.clamp(0.1, 1.0);

        self.petals_count = self.petals_count.clamp(6, 90);
        self.petals_size = self.petals_size.clamp(0.8, 4.5);
        self.petals_speed = self.petals_speed.clamp(0.2, 3.0);
        self.petals_opacity = self.petals_opacity.clamp(0.1, 1.0);

        self.sparks_count = self.sparks_count.clamp(8, 120);
        self.sparks_size = self.sparks_size.clamp(0.6, 4.0);
        self.sparks_speed = self.sparks_speed.clamp(0.2, 3.0);
        self.sparks_opacity = self.sparks_opacity.clamp(0.1, 1.0);
        self.aurora_intensity = self.aurora_intensity.clamp(0.1, 1.0);
        if parse_hex_rgb(&self.aurora_color1).is_none() {
            self.aurora_color1 = "#00ff85".to_string();
        }
        if parse_hex_rgb(&self.aurora_color2).is_none() {
            self.aurora_color2 = "#00e5ff".to_string();
        }
        if parse_hex_rgb(&self.aurora_color3).is_none() {
            self.aurora_color3 = "#9c4dff".to_string();
        }

        if !matches!(self.tab_display_mode.as_str(), "both" | "icon" | "text") {
            self.tab_display_mode = "both".to_string();
        }
        if !matches!(self.bookmarks_display_mode.as_str(), "both" | "icon" | "text") {
            self.bookmarks_display_mode = "icon".to_string();
        }
        if !matches!(
            self.toast_position.as_str(),
            "bottom_right" | "bottom_left" | "top_right" | "top_left"
        ) {
            self.toast_position = "bottom_right".to_string();
        }
        if parse_hex_rgb(&self.toast_bg_color).is_none() {
            self.toast_bg_color = "#080B12".to_string();
        }
        if parse_hex_rgb(&self.toast_neon_color1).is_none() {
            self.toast_neon_color1 = "#00E5FF".to_string();
        }
        if parse_hex_rgb(&self.toast_neon_color2).is_none() {
            self.toast_neon_color2 = "#00FF85".to_string();
        }
        self.toast_opacity = self.toast_opacity.clamp(0.35, 1.0);
        self.toast_duration_ms = self.toast_duration_ms.clamp(800, 10000);
        self.toast_fade_in_ms = self.toast_fade_in_ms.clamp(60, 1000);
        self.toast_fade_out_ms = self.toast_fade_out_ms.clamp(80, 1200);
        self.toast_radius = self.toast_radius.clamp(0, 18);
        self.suspend_after_secs = self.suspend_after_secs.clamp(30, 3600);
        self.discard_after_secs = self.discard_after_secs.clamp(60, 7200);
        if !matches!(self.notifications_mode.as_str(), "block_all" | "ask") {
            self.notifications_mode = "block_all".to_string();
        }
        for (k, v) in default_shortcuts() {
            self.shortcuts.entry(k).or_insert(v);
        }
        self
    }

    pub fn needs_chrome_animation(&self) -> bool {
        self.apply_to_chrome
            && (self.snow_enabled
                || self.aurora_enabled
                || (self.stars_enabled && self.stars_twinkle))
    }
}

/// Parse `#RRGGBB` into `(r, g, b)`.
pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

pub fn lerp_rgb(c1: (u8, u8, u8), c2: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let t = t.clamp(0.0, 1.0);
    let r = c1.0 as f32 + (c2.0 as f32 - c1.0 as f32) * t;
    let g = c1.1 as f32 + (c2.1 as f32 - c1.1 as f32) * t;
    let b = c1.2 as f32 + (c2.2 as f32 - c1.2 as f32) * t;
    (r.round() as u8, g.round() as u8, b.round() as u8)
}

/// Blend foreground `fg` over background `bg` with `alpha` in `[0, 1]`.
pub fn blend_rgb(bg: (u8, u8, u8), fg: (u8, u8, u8), alpha: f32) -> (u8, u8, u8) {
    lerp_rgb(bg, fg, alpha)
}

pub fn rgb_luminance(c: (u8, u8, u8)) -> f32 {
    (0.2126 * c.0 as f32 + 0.7152 * c.1 as f32 + 0.0722 * c.2 as f32) / 255.0
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub x: f32, // normalized 0..1
    pub y: f32, // normalized 0..1
    pub size: f32,
    pub speed: f32,
    pub phase: f32,
    pub drift_phase: f32,
}

/// Deterministic fast PRNG (xorshift32) for lightweight particle fields.
fn next_f32(state: &mut u32) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    (x as f32) / (u32::MAX as f32)
}

pub struct ChromeParticles {
    pub stars: Vec<Particle>,
    pub snow: Vec<Particle>,
    pub time: f32,
}

impl ChromeParticles {
    pub fn new(star_count: u32, snow_count: u32) -> Self {
        let mut s_rng: u32 = 0x9E37_79B9;
        let mut stars = Vec::with_capacity(star_count as usize);
        for _ in 0..star_count {
            stars.push(Particle {
                x: next_f32(&mut s_rng),
                y: next_f32(&mut s_rng),
                size: 0.55 + next_f32(&mut s_rng) * 0.9,
                speed: 0.8 + next_f32(&mut s_rng) * 1.9,
                phase: next_f32(&mut s_rng) * std::f32::consts::TAU,
                drift_phase: 0.0,
            });
        }

        let mut n_rng: u32 = 0x7F4A_7C15;
        let mut snow = Vec::with_capacity(snow_count as usize);
        for _ in 0..snow_count {
            snow.push(Particle {
                x: next_f32(&mut n_rng),
                y: next_f32(&mut n_rng),
                size: 0.55 + next_f32(&mut n_rng) * 0.95,
                speed: 0.65 + next_f32(&mut n_rng) * 0.9,
                phase: next_f32(&mut n_rng) * std::f32::consts::TAU,
                drift_phase: next_f32(&mut n_rng) * std::f32::consts::TAU,
            });
        }

        Self {
            stars,
            snow,
            time: 0.0,
        }
    }

    pub fn sync_counts(&mut self, star_count: u32, snow_count: u32) {
        if self.stars.len() != star_count as usize {
            let old_time = self.time;
            let mut next = Self::new(star_count, self.snow.len() as u32);
            next.snow = std::mem::take(&mut self.snow);
            next.time = old_time;
            *self = next;
        }
        if self.snow.len() != snow_count as usize {
            let old_time = self.time;
            let mut next = Self::new(self.stars.len() as u32, snow_count);
            next.stars = std::mem::take(&mut self.stars);
            next.time = old_time;
            *self = next;
        }
    }

    pub fn step(&mut self, dt: f32, settings: &AppearanceSettings) {
        self.time += dt;
        if settings.snow_enabled {
            for f in &mut self.snow {
                // Normalized Y speed suited for the thin top chrome strip
                f.y += dt * 0.16 * settings.snow_speed * f.speed;
                f.x += dt * 0.015 * settings.snow_drift * (self.time * 0.9 + f.drift_phase).sin();
                if f.y > 1.08 {
                    f.y = -0.08;
                }
                if f.x > 1.02 {
                    f.x -= 1.04;
                } else if f.x < -0.02 {
                    f.x += 1.04;
                }
            }
        }
    }
}
