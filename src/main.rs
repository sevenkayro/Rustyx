#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adblock_engine;
mod chrome_import;
mod logger;
mod pages;
mod storage;
mod theme;
mod toast;
mod url_util;
mod webview_tab;

use adblock_engine::{extract_host, AdblockEngine};
use pages::{
    is_internal_url, render_newtab_html, render_settings_html, settings_tab_from_url,
    SettingsPageData, NEWTAB_URL, SETTINGS_URL,
};

fn is_settings_url(url: &str) -> bool {
    url == SETTINGS_URL || url.starts_with("rustyx://settings/")
}
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use storage::{Profile, SavedTab, Storage};
use theme::{blend_rgb, lerp_rgb, parse_hex_rgb, AppearanceSettings, ChromeParticles};
use url_util::{normalize_input, short_title_from_url, to_wide};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment;
use webview_tab::{attach_webview_to_tab, create_environment, BrowserTab, TabEvent, TabLifecycle};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
    CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect,
    GetTextExtentPoint32W, InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor,
    CLEARTYPE_QUALITY, DEFAULT_CHARSET, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, FONT_CHARSET, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FONT_QUALITY, FW_MEDIUM,
    FW_NORMAL, FW_SEMIBOLD, HBRUSH, HFONT, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::EM_SETMARGINS;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{w, PCWSTR};

// Layout metrics (pixels)
const TAB_BAR_H: i32 = 34;
const NAV_BAR_H: i32 = 40;
const BM_BAR_H: i32 = 26;
const CHROME_H: i32 = TAB_BAR_H + NAV_BAR_H;
const SIDEBAR_W: i32 = 240;
const SLEEP_TIMER_ID: usize = 1;
const ANIM_TIMER_ID: usize = 2;
const SLEEP_CHECK_INTERVAL_MS: u32 = 30_000;
const ANIM_INTERVAL_MS: u32 = 66; // ~15 FPS calm low-CPU animation for chrome stars/snow
const SUSPEND_AFTER: Duration = Duration::from_secs(120); // 2 min
const DISCARD_AFTER: Duration = Duration::from_secs(600); // 10 min

// Minimalist warm-charcoal palette (no indigo/purple AI clichés)
const COL_BG: u32 = 0x00141616; // BGR for #161614
const COL_TAB_ACTIVE: u32 = 0x00242423; // subtle lifted graphite
const COL_TAB_INACTIVE: u32 = 0x00131312;
const COL_TAB_SLEEP: u32 = 0x0010100F;
const COL_OMNIBOX: u32 = 0x00131312;
const COL_BORDER: u32 = 0x0032312E;
const COL_TEXT: u32 = 0x00E3EAEC; // bone-white #eceae3 in BGR
const COL_TEXT_DIM: u32 = 0x008A8E8F;
const COL_SHIELD_ON: u32 = 0x0083B588; // calm muted sage
const COL_SHIELD_OFF: u32 = 0x006666C4;
const COL_STAR_ON: u32 = 0x006DA2C8; // warm amber #c8a26d in BGR

// Menu command IDs
const ID_OMNIBOX: i32 = 1001;
const CMD_NEW_TAB: usize = 2001;
const CMD_CLOSE_TAB: usize = 2002;
const CMD_SLEEP_INACTIVE: usize = 2003;
const CMD_OPEN_SETTINGS: usize = 2004;
const CMD_SPLIT_VIEW: usize = 2005;
const CMD_SWAP_SPLIT: usize = 2006;
const CMD_CLOSE_SPLIT: usize = 2007;
const CMD_TOGGLE_DARK_SITE: usize = 2008;
const CMD_GOOGLE_AUTH: usize = 2009;
const CMD_GOOGLE_SIGNOUT: usize = 2013;
const CMD_TOGGLE_ADBLOCK_GLOBAL: usize = 2010;
const CMD_TOGGLE_ADBLOCK_SITE: usize = 2011;
const CMD_UPDATE_FILTERS: usize = 2012;
const CMD_CLEAR_HISTORY: usize = 2020;
const CMD_DEVTOOLS: usize = 2021;
const CMD_NEW_PROFILE: usize = 2030;
const CMD_BOOKMARK_BASE: usize = 3000;
const CMD_HISTORY_BASE: usize = 4000;
const CMD_PROFILE_BASE: usize = 5000;
const CMD_TAB_OVERFLOW_BASE: usize = 6000;
const CMD_CTX_PIN: usize = 7001;
const CMD_CTX_MUTE: usize = 7002;
const CMD_CTX_DUP: usize = 7003;
const CMD_CTX_SLEEP: usize = 7004;
const CMD_CTX_CLOSE: usize = 7005;
const CMD_CTX_GROUP_NONE: usize = 7010;
const CMD_CTX_GROUP_WORK: usize = 7011;
const CMD_CTX_GROUP_GAMES: usize = 7012;
const CMD_CTX_GROUP_SCHOOL: usize = 7013;
const CMD_CTX_GROUP_STAR: usize = 7014;
const CMD_CTX_GROUP_AURORA: usize = 7015;

const EC_LEFTMARGIN: usize = 1;
const EC_RIGHTMARGIN: usize = 2;
const EM_SETSEL: u32 = 0x00B1;

const HOME_URL: &str = NEWTAB_URL;

#[derive(Clone)]
struct HitRect {
    rect: RECT,
    action: HitAction,
}

#[derive(Clone)]
enum HitAction {
    SelectTab(u64),
    CloseTab(u64),
    NewTab,
    Back,
    Forward,
    Reload,
    BookmarkStar,
    AdblockShield,
    Settings,
    Menu,
    FocusOmnibox,
    OpenBookmark(String),
    AccountAvatar,
    TabOverflow,
}

struct AppState {
    hwnd: HWND,
    omnibox: HWND,
    omnibox_focused: bool,
    font_ui: HFONT,
    font_small: HFONT,
    font_bold: HFONT,
    storage: Storage,
    adblock: Rc<AdblockEngine>,
    appearance: AppearanceSettings,
    particles: ChromeParticles,
    anim_timer_active: bool,
    profiles: Vec<Profile>,
    active_profile: Profile,
    env: Option<ICoreWebView2Environment>,
    tabs: Vec<BrowserTab>,
    active_tab_id: u64,
    split_tab_id: Option<u64>,
    split_ratio: f32,
    next_tab_id: u64,
    startup_ms: u64,
    hit_rects: Vec<HitRect>,
    menu_bookmarks: Vec<String>,
    menu_history: Vec<String>,
    menu_profiles: Vec<Profile>,
    menu_tab_ids: Vec<u64>,
    ctx_tab_id: Option<u64>,
    toast: Option<toast::ToastManager>,
}

thread_local! {
    static APP: RefCell<Option<Rc<RefCell<AppState>>>> = const { RefCell::new(None) };
    static OLD_OMNIBOX_PROC: std::cell::Cell<WNDPROC> = const { std::cell::Cell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&Rc<RefCell<AppState>>) -> R) -> Option<R> {
    APP.with(|cell| cell.borrow().as_ref().map(f))
}

fn color(rgb: u32) -> COLORREF {
    // Pass RGB-hex directly as BGR COLORREF
    COLORREF(rgb)
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

impl AppState {
    fn effective_chrome_h(&self) -> i32 {
        if self.appearance.bookmarks_bar_enabled
            && !matches!(self.appearance.toolbar_position.as_str(), "left" | "right")
        {
            CHROME_H + BM_BAR_H
        } else {
            CHROME_H
        }
    }

    fn webview_rect(&self) -> RECT {
        let cr = self.client_rect();
        let w = cr.right.max(300);
        let h = cr.bottom.max(200);
        let ch = self.effective_chrome_h();
        match self.appearance.toolbar_position.as_str() {
            "bottom" => RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: (h - ch).max(50),
            },
            "left" => RECT {
                left: SIDEBAR_W,
                top: 0,
                right: w.max(SIDEBAR_W + 100),
                bottom: h,
            },
            "right" => RECT {
                left: 0,
                top: 0,
                right: (w - SIDEBAR_W).max(100),
                bottom: h,
            },
            _ => RECT {
                left: 0,
                top: ch,
                right: w,
                bottom: h.max(ch + 50),
            },
        }
    }

    fn split_rects(&self) -> (RECT, Option<RECT>) {
        let full = self.webview_rect();
        if self.split_tab_id.is_some() {
            let total_w = (full.right - full.left).max(200);
            let left_w = ((total_w as f32) * self.split_ratio.clamp(0.25, 0.75)) as i32;
            let r1 = RECT {
                left: full.left,
                top: full.top,
                right: full.left + left_w - 2,
                bottom: full.bottom,
            };
            let r2 = RECT {
                left: full.left + left_w + 2,
                top: full.top,
                right: full.right,
                bottom: full.bottom,
            };
            (r1, Some(r2))
        } else {
            (full, None)
        }
    }

    fn chrome_rect(&self) -> RECT {
        let cr = self.client_rect();
        let w = cr.right.max(300);
        let h = cr.bottom.max(200);
        let ch = self.effective_chrome_h();
        match self.appearance.toolbar_position.as_str() {
            "bottom" => RECT {
                left: 0,
                top: (h - ch).max(0),
                right: w,
                bottom: h,
            },
            "left" => RECT {
                left: 0,
                top: 0,
                right: SIDEBAR_W,
                bottom: h,
            },
            "right" => RECT {
                left: (w - SIDEBAR_W).max(0),
                top: 0,
                right: w,
                bottom: h,
            },
            _ => RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: ch,
            },
        }
    }

    fn omnibox_rect(&self) -> RECT {
        let cr = self.client_rect();
        let w = cr.right.max(400);
        let h = cr.bottom.max(200);
        match self.appearance.toolbar_position.as_str() {
            "bottom" => {
                let top = (h - CHROME_H).max(0);
                RECT {
                    left: 104,
                    top: top + 8,
                    right: (w - 170).max(224),
                    bottom: top + 32,
                }
            }
            "left" => RECT {
                left: 14,
                top: 44,
                right: SIDEBAR_W - 14,
                bottom: 68,
            },
            "right" => {
                let sx = (w - SIDEBAR_W).max(0);
                RECT {
                    left: sx + 14,
                    top: 44,
                    right: w - 14,
                    bottom: 68,
                }
            }
            _ => RECT {
                left: 104,
                top: TAB_BAR_H + 8,
                right: (w - 170).max(224),
                bottom: TAB_BAR_H + 32,
            },
        }
    }

    fn client_rect(&self) -> RECT {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        r
    }

    fn active_tab(&self) -> Option<&BrowserTab> {
        self.tabs.iter().find(|t| t.id == self.active_tab_id)
    }

    fn active_tab_mut(&mut self) -> Option<&mut BrowserTab> {
        let id = self.active_tab_id;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn layout_snapshot(&self) -> (HWND, bool, RECT, Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller>, RECT, Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller>, Option<RECT>) {
        let or = self.omnibox_rect();
        let (r1, r2_opt) = self.split_rects();
        let c1 = self.active_tab().and_then(|t| t.controller.clone());
        let c2 = self
            .split_tab_id
            .and_then(|sid| self.tabs.iter().find(|t| t.id == sid))
            .and_then(|t| t.controller.clone());
        (self.omnibox, self.omnibox_focused, or, c1, r1, c2, r2_opt)
    }

    fn sync_omnibox_text(&self) {
        let url = self
            .active_tab()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        let wide = to_wide(&url);
        unsafe {
            let _ = SetWindowTextW(self.omnibox, PCWSTR(wide.as_ptr()));
        }
    }

    fn repaint_chrome(&self) {
        let bar_rect = self.chrome_rect();
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), Some(&bar_rect), false);
        }
    }

    fn internal_html_for_url(&self, url: &str) -> Option<(&'static str, String)> {
        if url == NEWTAB_URL {
            let bms = self
                .storage
                .list_bookmarks(self.active_profile.id)
                .unwrap_or_default();
            Some(("Новая вкладка", render_newtab_html(&self.appearance, &bms)))
        } else if is_settings_url(url) {
            let notif_perms = self
                .storage
                .list_notification_permissions()
                .unwrap_or_default();
            let dark_exceptions = self.storage.list_dark_exceptions().unwrap_or_default();
            let initial_tab = settings_tab_from_url(url);
            Some((
                "Настройки интерфейса",
                render_settings_html(&SettingsPageData {
                    settings: &self.appearance,
                    rule_count: self.adblock.rule_count(),
                    blocked_total: self.adblock.total_blocked(),
                    startup_ms: self.startup_ms,
                    profiles: &self.profiles,
                    active_profile_id: self.active_profile.id,
                    notif_perms: &notif_perms,
                    dark_exceptions: &dark_exceptions,
                    initial_tab,
                }),
            ))
        } else {
            None
        }
    }

    fn sync_anim_timer(&mut self) {
        let should_run = self.appearance.needs_chrome_animation();
        unsafe {
            if should_run && !self.anim_timer_active {
                let _ = SetTimer(Some(self.hwnd), ANIM_TIMER_ID, ANIM_INTERVAL_MS, None);
                self.anim_timer_active = true;
            } else if !should_run && self.anim_timer_active {
                let _ = KillTimer(Some(self.hwnd), ANIM_TIMER_ID);
                self.anim_timer_active = false;
            }
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        if let Some(tm) = &mut self.toast {
            tm.push(msg.into(), &self.appearance);
        }
    }

    fn save_session(&self) {
        let saved: Vec<SavedTab> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| SavedTab {
                url: t.url.clone(),
                title: t.title.clone(),
                is_active: t.id == self.active_tab_id,
                position: i as i64,
                is_pinned: t.is_pinned,
                group_name: t.group_name.clone(),
                group_color: t.group_color.clone(),
            })
            .collect();
        let _ = self.storage.save_session(self.active_profile.id, &saved);
    }

    fn create_tab_data(&mut self, url: String, title: String) -> u64 {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let tab = BrowserTab::new(id, url, title);
        self.tabs.push(tab);
        id
    }

    fn sleep_inactive_tabs(&mut self, force_discard: bool) {
        let active_id = self.active_tab_id;
        let split_id = self.split_tab_id;
        let suspend_after = Duration::from_secs(self.appearance.suspend_after_secs);
        let discard_after = Duration::from_secs(self.appearance.discard_after_secs);
        let now = Instant::now();
        let mut changed = false;
        for tab in &mut self.tabs {
            if tab.id == active_id || Some(tab.id) == split_id {
                continue;
            }
            if !tab.can_suspend() {
                continue;
            }
            if force_discard {
                if tab.lifecycle != TabLifecycle::Discarded {
                    tab.discard();
                    changed = true;
                }
            } else {
                let idle = now.duration_since(tab.last_active);
                if idle >= discard_after && tab.lifecycle != TabLifecycle::Discarded {
                    tab.discard();
                    changed = true;
                } else if idle >= suspend_after && tab.lifecycle == TabLifecycle::Active {
                    tab.try_suspend();
                    changed = true;
                }
            }
        }
        if changed {
            self.repaint_chrome();
        }
    }
}

fn ensure_tab_loaded(state_rc: &Rc<RefCell<AppState>>, tab_id: u64) {
    let (env_opt, hwnd, bounds, url, initial_html, adblock) = {
        let mut st = state_rc.borrow_mut();
        let bounds = st.webview_rect();
        let env_opt = st.env.clone();
        let hwnd = st.hwnd;
        let adblock = Rc::clone(&st.adblock);
        let url_opt = st.tabs.iter().find(|t| t.id == tab_id).map(|t| t.url.clone());
        let Some(url) = url_opt else {
            return;
        };
        let initial_html = st.internal_html_for_url(&url).map(|(_, h)| h);
        let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tab_id) else {
            return;
        };
        if tab.webview.is_some() {
            tab.resume();
            tab.set_bounds(bounds);
            tab.set_visible(true);
            tab.focus();
            return;
        }
        (env_opt, hwnd, bounds, url, initial_html, adblock)
    };
    let Some(env) = env_opt else {
        return;
    };

    let rc_for_events = Rc::clone(state_rc);
    let on_event: Rc<dyn Fn(TabEvent)> = Rc::new(move |ev| {
        handle_tab_event(&rc_for_events, ev);
    });

    let rc_notif = Rc::clone(state_rc);
    let rc_dark = Rc::clone(state_rc);
    let rc_google = Rc::clone(state_rc);
    let rc_accel_match = Rc::clone(state_rc);
    let hwnd_raw_for_accel = hwnd.0 as isize;
    let policy = webview_tab::WebPolicy {
        allow_notification: Rc::new(move |host| {
            let st = rc_notif.borrow();
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if st.appearance.notifications_paused_until > now {
                return false;
            }
            if let Ok(perms) = st.storage.list_notification_permissions() {
                if let Some((_, allowed)) = perms.into_iter().find(|(d, _)| d == host) {
                    return allowed;
                }
            }
            st.appearance.notifications_mode != "block_all"
        }),
        apply_dark_mode: Rc::new(move |url| {
            let st = rc_dark.borrow();
            if !st.appearance.dark_pages_enabled || is_internal_url(url) {
                return false;
            }
            let host = extract_host(url);
            if let Ok(ex) = st.storage.list_dark_exceptions() {
                if ex.iter().any(|d| d == &host) {
                    return false;
                }
            }
            true
        }),
        style_google: Rc::new(move || rc_google.borrow().appearance.google_rustyx_style),
        match_accelerator: Rc::new(move |vk| can_match_shortcut(&rc_accel_match, vk)),
        on_accelerator_vk: Rc::new(move |vk| unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd_raw_for_accel as *mut _)),
                WM_APP + 2,
                WPARAM(vk as usize),
                LPARAM(0),
            );
        }),
    };

    let rc_for_ready = Rc::clone(state_rc);
    attach_webview_to_tab(
        &env,
        hwnd,
        bounds,
        tab_id,
        url,
        initial_html,
        adblock,
        policy,
        on_event,
        move |ctrl, wv| {
            let mut st = rc_for_ready.borrow_mut();
            let is_active = st.active_tab_id == tab_id;
            let is_split = st.split_tab_id == Some(tab_id);
            let (r1, r2_opt) = st.split_rects();
            let target_bounds = if is_split { r2_opt.unwrap_or(r1) } else { r1 };
            if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.controller = Some(ctrl);
                tab.webview = Some(wv);
                tab.lifecycle = TabLifecycle::Active;
                tab.last_active = Instant::now();
                tab.set_bounds(target_bounds);
                tab.set_visible(is_active || is_split);
                if is_active {
                    tab.focus();
                }
            }
            st.repaint_chrome();
        },
    );
}

fn layout_controls_rc(state_rc: &Rc<RefCell<AppState>>) {
    let (omnibox, focused, or, c1, r1, c2, r2_opt) = state_rc.borrow().layout_snapshot();
    unsafe {
        let _ = MoveWindow(
            omnibox,
            or.left,
            or.top,
            (or.right - or.left).max(80),
            (or.bottom - or.top).max(20),
            true,
        );
        let _ = ShowWindow(omnibox, if focused { SW_SHOW } else { SW_HIDE });
        if let Some(ctrl) = c1 {
            let _ = ctrl.SetBounds(r1);
        }
        if let (Some(ctrl2), Some(r2)) = (c2, r2_opt) {
            let _ = ctrl2.SetBounds(r2);
        }
    }
}

fn sync_omnibox_text_rc(state_rc: &Rc<RefCell<AppState>>) {
    let (omnibox, url) = {
        let st = state_rc.borrow();
        let url = st
            .active_tab()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        (st.omnibox, url)
    };
    let wide = to_wide(&url);
    unsafe {
        let _ = SetWindowTextW(omnibox, PCWSTR(wide.as_ptr()));
    }
}

fn select_tab(state_rc: &Rc<RefCell<AppState>>, tab_id: u64) {
    {
        let mut st = state_rc.borrow_mut();
        if !st.tabs.iter().any(|t| t.id == tab_id) {
            return;
        }
        let prev_id = st.active_tab_id;
        let split_id = st.split_tab_id;
        st.active_tab_id = tab_id;
        for tab in &mut st.tabs {
            if tab.id == tab_id || Some(tab.id) == split_id {
                tab.last_active = Instant::now();
            } else {
                tab.set_visible(false);
                if tab.id == prev_id {
                    tab.last_active = Instant::now();
                }
            }
        }
        st.repaint_chrome();
        st.save_session();
    }
    layout_controls_rc(state_rc);
    sync_omnibox_text_rc(state_rc);
    ensure_tab_loaded(state_rc, tab_id);
}

fn reload_active_tab_rc(state_rc: &Rc<RefCell<AppState>>) {
    let mut st = state_rc.borrow_mut();
    let url = st.active_tab().map(|t| t.url.clone()).unwrap_or_default();
    if let Some((title, html)) = st.internal_html_for_url(&url) {
        if let Some(tab) = st.active_tab_mut() {
            tab.navigate_to_html(&url, title, &html);
        }
        st.repaint_chrome();
    } else if let Some(tab) = st.active_tab() {
        tab.reload();
    }
}

fn open_settings_tab(state_rc: &Rc<RefCell<AppState>>) {
    let existing = {
        let st = state_rc.borrow();
        st.tabs.iter().find(|t| is_settings_url(&t.url)).map(|t| t.id)
    };
    if let Some(id) = existing {
        select_tab(state_rc, id);
    } else {
        open_new_tab(state_rc, SETTINGS_URL, true);
    }
}

fn open_new_tab(state_rc: &Rc<RefCell<AppState>>, url: &str, activate: bool) {
    let tab_id = {
        let mut st = state_rc.borrow_mut();
        let target_url = if url.trim().is_empty() {
            HOME_URL.to_string()
        } else {
            url.to_string()
        };
        let title = if target_url == NEWTAB_URL {
            "Новая вкладка".to_string()
        } else if is_settings_url(&target_url) {
            "Настройки".to_string()
        } else {
            short_title_from_url(&target_url)
        };
        let id = st.create_tab_data(target_url, title);
        st.save_session();
        st.repaint_chrome();
        id
    };
    if activate {
        select_tab(state_rc, tab_id);
    }
}

fn close_tab(state_rc: &Rc<RefCell<AppState>>, tab_id: u64) {
    let (next_to_activate, split_cleared) = {
        let mut st = state_rc.borrow_mut();
        if st.tabs.len() <= 1 {
            // Keep at least one tab open: reset it to home
            if let Some(tab) = st.tabs.first_mut() {
                tab.navigate(HOME_URL);
                st.repaint_chrome();
                st.save_session();
            }
            drop(st);
            sync_omnibox_text_rc(state_rc);
            return;
        }
        let Some(pos) = st.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let mut removed = st.tabs.remove(pos);
        removed.discard();
        let split_cleared = if st.split_tab_id == Some(tab_id) {
            st.split_tab_id = None;
            true
        } else {
            false
        };

        let next_id = if st.active_tab_id == tab_id {
            let new_idx = pos.min(st.tabs.len() - 1);
            Some(st.tabs[new_idx].id)
        } else {
            None
        };
        st.save_session();
        st.repaint_chrome();
        (next_id, split_cleared)
    };

    if split_cleared {
        layout_controls_rc(state_rc);
    }
    if let Some(next_id) = next_to_activate {
        select_tab(state_rc, next_id);
    }
}

fn navigate_active_tab(state_rc: &Rc<RefCell<AppState>>, raw_input: &str) {
    let url = normalize_input(raw_input);
    let (active_id, has_wv) = {
        let mut st = state_rc.borrow_mut();
        let internal = st.internal_html_for_url(&url);
        let Some(tab) = st.active_tab_mut() else {
            return;
        };
        let has_wv = tab.webview.is_some();
        if let Some((title, html)) = internal {
            tab.url = url.clone();
            tab.title = title.to_string();
            tab.is_loading = false;
            if has_wv {
                tab.navigate_to_html(&url, title, &html);
            }
        } else {
            tab.url = url.clone();
            tab.title = short_title_from_url(&url);
            tab.is_loading = true;
            if has_wv {
                tab.navigate(&url);
            }
        }
        let id = tab.id;
        st.repaint_chrome();
        st.save_session();
        (id, has_wv)
    };
    sync_omnibox_text_rc(state_rc);
    if !has_wv {
        ensure_tab_loaded(state_rc, active_id);
    }
}

fn handle_tab_event(state_rc: &Rc<RefCell<AppState>>, event: TabEvent) {
    match event {
        TabEvent::TitleChanged { tab_id, title } => {
            let mut st = state_rc.borrow_mut();
            if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tab_id) {
                if !is_internal_url(&tab.url) && !title.trim().is_empty() {
                    tab.title = title;
                }
            }
            st.repaint_chrome();
        }
        TabEvent::UrlChanged { tab_id, url } => {
            let is_active = {
                let mut st = state_rc.borrow_mut();
                let is_active = st.active_tab_id == tab_id;
                let mut should_sync = false;
                if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tab_id) {
                    // Preserve virtual rustyx:// URLs when NavigateToString reports about:blank/data:
                    let ignore_internal =
                        is_internal_url(&tab.url) && (url.starts_with("about:") || url.starts_with("data:"));
                    if !ignore_internal {
                        if tab.url != url {
                            tab.url = url;
                            tab.blocked_count = 0;
                        }
                        should_sync = is_active;
                    }
                    tab.refresh_nav_state();
                }
                st.repaint_chrome();
                should_sync
            };
            if is_active {
                sync_omnibox_text_rc(state_rc);
            }
        }
        TabEvent::NavigationCompleted {
            tab_id,
            url,
            success,
        } => {
            let mut st = state_rc.borrow_mut();
            let profile_id = st.active_profile.id;
            let mut title_for_hist = String::new();
            let mut url_for_hist = String::new();
            if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.is_loading = false;
                if !is_internal_url(&tab.url) && !url.is_empty() {
                    tab.url = url.clone();
                    url_for_hist = url;
                }
                tab.refresh_nav_state();
                title_for_hist = tab.title.clone();
            }
            if success && !url_for_hist.is_empty() {
                let _ = st
                    .storage
                    .record_history(profile_id, &title_for_hist, &url_for_hist);
                let host = extract_host(&url_for_hist);
                if st.appearance.google_sync_accepted && host == "myaccount.google.com" {
                    let _ = chrome_import::import_chrome_bookmarks(&st.storage, profile_id);
                }
            }
            st.save_session();
            st.repaint_chrome();
        }
        TabEvent::NewWindow { url } => {
            open_new_tab(state_rc, &url, true);
        }
        TabEvent::RequestBlocked { tab_id } => {
            let mut st = state_rc.borrow_mut();
            if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.blocked_count += 1;
            }
            if st.active_tab_id == tab_id {
                st.repaint_chrome();
            }
        }
        TabEvent::WebMessage { tab_id: _, json } => {
            handle_web_message(state_rc, &json);
        }
        TabEvent::MediaStateChanged { tab_id } => {
            let mut st = state_rc.borrow_mut();
            if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tab_id) {
                if let Some(wv) = &tab.webview {
                    unsafe {
                        if let Ok(wv8) =
                            windows_core::Interface::cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8>(wv)
                        {
                            let mut playing = false.into();
                            let _ = wv8.IsDocumentPlayingAudio(&mut playing);
                            tab.is_playing_audio = playing.as_bool();
                        }
                    }
                }
            }
        }
        TabEvent::GoogleAuthChanged { signed_in } => {
            let mut st = state_rc.borrow_mut();
            if st.appearance.google_signed_in != signed_in {
                st.appearance.google_signed_in = signed_in;
                let json = st.appearance.to_json();
                let _ = st.storage.set_setting("appearance_json", &json);
                for tab in &st.tabs {
                    if is_settings_url(&tab.url) {
                        tab.push_auth_update(signed_in);
                    }
                }
                st.repaint_chrome();
                if signed_in {
                    st.show_toast("Вход в аккаунт Google выполнен");
                }
            }
        }
    }
}

fn handle_web_message(state_rc: &Rc<RefCell<AppState>>, raw_json: &str) {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return;
    };
    let msg_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
    match msg_type {
        "set_appearance" => {
            if let Some(settings_val) = val.get("settings") {
                if let Ok(parsed) =
                    serde_json::from_value::<AppearanceSettings>(settings_val.clone())
                {
                    let clean = parsed.sanitized();
                    let json = clean.to_json();
                    let (layout_changed, full_hwnd) = {
                        let mut st = state_rc.borrow_mut();
                        if let Err(e) = st.storage.set_setting("appearance_json", &json) {
                            logger::log_error(&format!("Failed to save appearance_json: {}", e));
                        }
                        st.particles.sync_counts(clean.stars_count, clean.snow_count);
                        let layout_changed = st.appearance.toolbar_position != clean.toolbar_position
                            || st.appearance.bookmarks_bar_enabled != clean.bookmarks_bar_enabled;
                        st.appearance = clean;
                        st.sync_anim_timer();
                        for tab in &st.tabs {
                            if tab.url == NEWTAB_URL {
                                tab.push_appearance_update(&json);
                            }
                        }
                        if !layout_changed {
                            st.repaint_chrome();
                        }
                        (layout_changed, st.hwnd)
                    };
                    if layout_changed {
                        layout_controls_rc(state_rc);
                        let mut cr = RECT::default();
                        unsafe {
                            let _ = GetClientRect(full_hwnd, &mut cr);
                            let _ = InvalidateRect(Some(full_hwnd), Some(&cr), false);
                        }
                    }
                }
            }
        }
        "settings_tab_changed" => {
            if let Some(tab_slug) = val.get("tab").and_then(|v| v.as_str()) {
                let new_url = format!("rustyx://settings/{}", tab_slug);
                {
                    let mut st = state_rc.borrow_mut();
                    let active_id = st.active_tab_id;
                    if let Some(tab) = st
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == active_id && is_settings_url(&t.url))
                    {
                        tab.url = new_url;
                    }
                    st.save_session();
                    st.repaint_chrome();
                }
                sync_omnibox_text_rc(state_rc);
            }
        }
        "navigate" => {
            if let Some(url) = val.get("url").and_then(|v| v.as_str()) {
                navigate_active_tab(state_rc, url);
            }
        }
        "open_settings" => open_settings_tab(state_rc),
        "open_newtab" => open_new_tab(state_rc, NEWTAB_URL, true),
        "open_google_signin" => open_new_tab(state_rc, "https://accounts.google.com", true),
        "open_google_manage" => open_new_tab(state_rc, "https://myaccount.google.com", true),
        "open_google_signout" => open_new_tab(state_rc, "https://accounts.google.com/Logout", true),
        "test_toast" => state_rc.borrow_mut().show_toast("Блокировщик рекламы включён"),
        "update_filters" => handle_command(state_rc, CMD_UPDATE_FILTERS),
        "create_space" => {
            let name = val.get("name").and_then(|v| v.as_str()).unwrap_or("Space");
            let color = val.get("color").and_then(|v| v.as_str()).unwrap_or("#8ab4c9");
            let created = {
                let mut st = state_rc.borrow_mut();
                match st.storage.create_profile(name, color) {
                    Ok(p) => {
                        st.profiles.push(p.clone());
                        Some(p)
                    }
                    Err(_) => None,
                }
            };
            if let Some(p) = created {
                switch_profile(state_rc, p);
            }
        }
        "switch_space" => {
            if let Some(id) = val.get("id").and_then(|v| v.as_i64()) {
                let prof = state_rc
                    .borrow()
                    .profiles
                    .iter()
                    .find(|p| p.id == id)
                    .cloned();
                if let Some(p) = prof {
                    switch_profile(state_rc, p);
                }
            }
        }
        "rename_space" => {
            if let (Some(id), Some(name)) = (
                val.get("id").and_then(|v| v.as_i64()),
                val.get("name").and_then(|v| v.as_str()),
            ) {
                let mut st = state_rc.borrow_mut();
                let _ = st.storage.rename_profile(id, name);
                if let Ok(list) = st.storage.list_profiles() {
                    st.profiles = list;
                }
                if st.active_profile.id == id {
                    st.active_profile.name = name.trim().to_string();
                }
                st.show_toast("Пространство переименовано");
            }
        }
        "delete_space" => {
            if let Some(id) = val.get("id").and_then(|v| v.as_i64()) {
                let mut st = state_rc.borrow_mut();
                let _ = st.storage.delete_profile(id);
                if let Ok(list) = st.storage.list_profiles() {
                    st.profiles = list;
                }
                st.show_toast("Пространство удалено");
            }
        }
        "import_chrome_bookmarks" => {
            let imported_ok = {
                let mut st = state_rc.borrow_mut();
                let pid = st.active_profile.id;
                match chrome_import::import_chrome_bookmarks(&st.storage, pid) {
                    Ok(n) => {
                        st.appearance.bookmarks_bar_enabled = true;
                        let json = st.appearance.to_json();
                        let _ = st.storage.set_setting("appearance_json", &json);
                        st.repaint_chrome();
                        st.show_toast(format!("Импортировано закладок: {}", n));
                        true
                    }
                    Err(e) => {
                        st.show_toast(e);
                        false
                    }
                }
            };
            if imported_ok {
                layout_controls_rc(state_rc);
            }
        }
        "accept_google_sync" => {
            {
                let mut st = state_rc.borrow_mut();
                st.appearance.google_sync_accepted = true;
                st.appearance.bookmarks_bar_enabled = true;
                let json = st.appearance.to_json();
                let _ = st.storage.set_setting("appearance_json", &json);
                let pid = st.active_profile.id;
                let msg = match chrome_import::import_chrome_bookmarks(&st.storage, pid) {
                    Ok(n) => format!("Синхронизировано закладок: {}", n),
                    Err(e) => e,
                };
                st.repaint_chrome();
                st.show_toast(msg);
            }
            layout_controls_rc(state_rc);
        }
        "pause_notifications_1h" => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let mut st = state_rc.borrow_mut();
            st.appearance.notifications_paused_until = now + 3600;
            let json = st.appearance.to_json();
            let _ = st.storage.set_setting("appearance_json", &json);
            st.show_toast("Уведомления отключены на 1 час");
        }
        "remove_notif_perm" => {
            if let Some(d) = val.get("domain").and_then(|v| v.as_str()) {
                let _ = state_rc.borrow().storage.remove_notification_permission(d);
            }
        }
        "remove_dark_exception" => {
            if let Some(d) = val.get("domain").and_then(|v| v.as_str()) {
                let _ = state_rc.borrow().storage.set_dark_exception(d, false);
            }
        }
        "list_cookies" => {
            let filter = val
                .get("domain")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let wv_opt = state_rc
                .borrow()
                .active_tab()
                .and_then(|t| t.webview.clone());
            if let Some(wv) = wv_opt {
                let wv_exec = wv.clone();
                webview_tab::list_cookies(&wv, filter, move |cookies| {
                    let json = serde_json::to_string(&cookies).unwrap_or_else(|_| "[]".to_string());
                    let script = format!("if(window.__rustyxCookiesLoaded)window.__rustyxCookiesLoaded({});", json);
                    let wide = to_wide(&script);
                    unsafe {
                        let _ = wv_exec.ExecuteScript(
                            PCWSTR(wide.as_ptr()),
                            &webview2_com::ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
                        );
                    }
                });
            }
        }
        "delete_cookie" => {
            let name = val.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let domain = val.get("domain").and_then(|v| v.as_str()).unwrap_or("");
            let path = val.get("path").and_then(|v| v.as_str()).unwrap_or("/");
            if let Some(wv) = state_rc.borrow().active_tab().and_then(|t| t.webview.clone()) {
                webview_tab::delete_cookie(&wv, name, domain, path);
            }
        }
        "delete_all_cookies" => {
            if let Some(wv) = state_rc.borrow().active_tab().and_then(|t| t.webview.clone()) {
                webview_tab::delete_all_cookies(&wv);
                state_rc.borrow_mut().show_toast("Все cookies очищены");
            }
        }
        _ => {}
    }
}

fn switch_profile(state_rc: &Rc<RefCell<AppState>>, profile: Profile) {
    // Open the selected account/space in a separate Rustyx window (keeps current window & tabs untouched!)
    if let Ok(exe) = std::env::current_exe() {
        let mut st = state_rc.borrow_mut();
        let _ = st
            .storage
            .set_setting("last_profile_id", &profile.id.to_string());
        match std::process::Command::new(exe)
            .arg("--profile")
            .arg(profile.id.to_string())
            .spawn()
        {
            Ok(_) => {
                st.show_toast(format!("Открыто окно: {}", profile.name));
                return;
            }
            Err(e) => {
                logger::log_error(&format!("Failed to spawn profile window: {}", e));
            }
        }
    }
    state_rc.borrow_mut().show_toast("Не удалось открыть новое окно");
}

fn toggle_bookmark_active(state_rc: &Rc<RefCell<AppState>>) {
    let mut st = state_rc.borrow_mut();
    let profile_id = st.active_profile.id;
    let Some(tab) = st.active_tab() else {
        return;
    };
    let url = tab.url.clone();
    let title = tab.title.clone();
    if url.is_empty() {
        return;
    }
    if st.storage.is_bookmarked(profile_id, &url) {
        let _ = st.storage.remove_bookmark(profile_id, &url);
        st.repaint_chrome();
        st.show_toast("Закладка удалена");
    } else {
        let _ = st.storage.add_bookmark(profile_id, &title, &url);
        st.repaint_chrome();
        st.show_toast("Закладка добавлена");
    }
}

fn toggle_adblock_for_current_site(state_rc: &Rc<RefCell<AppState>>) {
    let (should_reload, host, now_whitelisted) = {
        let mut st = state_rc.borrow_mut();
        let Some(tab) = st.active_tab() else {
            return;
        };
        let host = extract_host(&tab.url);
        if host.is_empty() {
            return;
        }
        let currently = st.adblock.is_domain_whitelisted(&host);
        let next = !currently;
        st.adblock.set_domain_whitelisted(&host, next);
        let _ = st.storage.set_domain_whitelisted(&host, next);
        if next {
            st.show_toast(format!("Блокировщик рекламы на паузе: {}", host));
        } else {
            st.show_toast("Блокировщик рекламы включён");
        }
        (true, host, next)
    };
    let _ = (host, now_whitelisted);
    if should_reload {
        let st = state_rc.borrow();
        if let Some(tab) = st.active_tab() {
            tab.reload();
        }
    }
}

fn show_tab_overflow_menu(state_rc: &Rc<RefCell<AppState>>, hwnd: HWND, x: i32, y: i32) {
    unsafe {
        let menu = match CreatePopupMenu() {
            Ok(m) => m,
            Err(_) => return,
        };
        let items: Vec<(u64, String, bool)> = {
            let mut st = state_rc.borrow_mut();
            let active_id = st.active_tab_id;
            let list: Vec<(u64, String, bool)> = st
                .tabs
                .iter()
                .map(|t| {
                    let mut prefix = String::new();
                    if t.is_pinned {
                        prefix.push_str("📌 ");
                    }
                    if t.is_muted {
                        prefix.push_str("🔇 ");
                    }
                    if t.is_sleeping() && t.id != active_id {
                        prefix.push_str("💤 ");
                    }
                    if let Some(g) = &t.group_name {
                        prefix.push_str(&format!("[{}] ", g));
                    }
                    let label = format!("{}{}", prefix, truncate(&tab_clean_label(&t.url, &t.title), 36));
                    (t.id, label, t.id == active_id)
                })
                .collect();
            st.menu_tab_ids = list.iter().map(|(id, _, _)| *id).collect();
            list
        };
        for (idx, (_, label, is_active)) in items.iter().enumerate() {
            let flags = if *is_active {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            let wide = to_wide(label);
            let _ = AppendMenuW(menu, flags, CMD_TAB_OVERFLOW_BASE + idx, PCWSTR(wide.as_ptr()));
        }
        let mut pt = POINT { x, y };
        let _ = ClientToScreen(hwnd, &mut pt);
        let _ = TrackPopupMenu(menu, TPM_RIGHTALIGN | TPM_TOPALIGN, pt.x, pt.y, None, hwnd, None);
        let _ = DestroyMenu(menu);
    }
}

fn show_tab_context_menu(state_rc: &Rc<RefCell<AppState>>, hwnd: HWND, tab_id: u64, x: i32, y: i32) {
    unsafe {
        let menu = match CreatePopupMenu() {
            Ok(m) => m,
            Err(_) => return,
        };
        let (is_pinned, is_muted, is_sleeping) = {
            let mut st = state_rc.borrow_mut();
            st.ctx_tab_id = Some(tab_id);
            let Some(tab) = st.tabs.iter().find(|t| t.id == tab_id) else {
                return;
            };
            (tab.is_pinned, tab.is_muted, tab.is_sleeping())
        };

        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_CTX_PIN,
            if is_pinned {
                w!("Открепить вкладку")
            } else {
                w!("Закрепить вкладку")
            },
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_CTX_MUTE,
            if is_muted {
                w!("Включить звук вкладки")
            } else {
                w!("Выключить звук вкладки")
            },
        );
        let _ = AppendMenuW(menu, MF_STRING, CMD_CTX_DUP, w!("Дублировать вкладку"));
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_CTX_SLEEP,
            if is_sleeping {
                w!("Разбудить вкладку")
            } else {
                w!("Усыпить вкладку")
            },
        );

        if let Ok(grp_menu) = CreatePopupMenu() {
            let _ = AppendMenuW(grp_menu, MF_STRING, CMD_CTX_GROUP_WORK, w!("Работа"));
            let _ = AppendMenuW(grp_menu, MF_STRING, CMD_CTX_GROUP_GAMES, w!("Игры"));
            let _ = AppendMenuW(grp_menu, MF_STRING, CMD_CTX_GROUP_SCHOOL, w!("Учёба"));
            let _ = AppendMenuW(grp_menu, MF_STRING, CMD_CTX_GROUP_STAR, w!("Важное"));
            let _ = AppendMenuW(grp_menu, MF_STRING, CMD_CTX_GROUP_AURORA, w!("Аврора"));
            let _ = AppendMenuW(grp_menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(grp_menu, MF_STRING, CMD_CTX_GROUP_NONE, w!("Убрать из папки"));
            let _ = AppendMenuW(menu, MF_POPUP, grp_menu.0 as usize, w!("Добавить в папку / группу"));
        }

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_CTX_CLOSE, w!("Закрыть вкладку"));

        let mut pt = POINT { x, y };
        let _ = ClientToScreen(hwnd, &mut pt);
        let _ = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN, pt.x, pt.y, None, hwnd, None);
        let _ = DestroyMenu(menu);
    }
}

fn set_tab_group(state_rc: &Rc<RefCell<AppState>>, group: Option<(&str, &str)>) {
    let mut st = state_rc.borrow_mut();
    let Some(tid) = st.ctx_tab_id else { return };
    if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tid) {
        if let Some((name, color)) = group {
            tab.group_name = Some(name.to_string());
            tab.group_color = Some(color.to_string());
            st.show_toast(format!("Добавлено в папку «{}»", name));
        } else {
            tab.group_name = None;
            tab.group_color = None;
            st.show_toast("Убрано из папки");
        }
    }
    st.save_session();
    st.repaint_chrome();
}

fn show_account_menu(state_rc: &Rc<RefCell<AppState>>, hwnd: HWND, x: i32, y: i32) {
    unsafe {
        let menu = match CreatePopupMenu() {
            Ok(m) => m,
            Err(_) => return,
        };
        let (signed_in, profile_id, profiles) = {
            let mut st = state_rc.borrow_mut();
            let list = st.storage.list_profiles().unwrap_or_default();
            st.profiles = list.clone();
            st.menu_profiles = list.clone();
            (st.appearance.google_signed_in, st.active_profile.id, list)
        };

        if signed_in {
            let _ = AppendMenuW(menu, MF_STRING, CMD_GOOGLE_AUTH, w!("Управление аккаунтом Google"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_GOOGLE_SIGNOUT, w!("Выйти из Google"));
        } else {
            let _ = AppendMenuW(menu, MF_STRING, CMD_GOOGLE_AUTH, w!("Войти в Google"));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

        for (idx, p) in profiles.iter().enumerate() {
            let flags = if p.id == profile_id {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            let label = to_wide(&p.name);
            let _ = AppendMenuW(menu, flags, CMD_PROFILE_BASE + idx, PCWSTR(label.as_ptr()));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_NEW_PROFILE, w!("+ Создать пространство"));

        let mut pt = POINT { x, y };
        let _ = ClientToScreen(hwnd, &mut pt);
        let _ = TrackPopupMenu(menu, TPM_RIGHTALIGN | TPM_TOPALIGN, pt.x, pt.y, None, hwnd, None);
        let _ = DestroyMenu(menu);
    }
}

fn show_main_menu(state_rc: &Rc<RefCell<AppState>>, hwnd: HWND, x: i32, y: i32) {
    unsafe {
        let menu = match CreatePopupMenu() {
            Ok(m) => m,
            Err(_) => return,
        };

        let mut st = state_rc.borrow_mut();
        let profile_id = st.active_profile.id;
        let bookmarks = st.storage.list_bookmarks(profile_id).unwrap_or_default();
        let history = st.storage.list_history(profile_id, 15).unwrap_or_default();
        let profiles = st.storage.list_profiles().unwrap_or_default();
        st.profiles = profiles.clone();

        st.menu_bookmarks = bookmarks.iter().map(|b| b.url.clone()).collect();
        st.menu_history = history.iter().map(|h| h.url.clone()).collect();
        st.menu_profiles = profiles.clone();

        let global_on = st.adblock.is_enabled();
        let rules = st.adblock.rule_count();
        let total_blocked = st.adblock.total_blocked();
        let active_host = st
            .active_tab()
            .map(|t| extract_host(&t.url))
            .unwrap_or_default();
        let site_paused = !active_host.is_empty() && st.adblock.is_domain_whitelisted(&active_host);
        drop(st);

        let _ = AppendMenuW(menu, MF_STRING, CMD_NEW_TAB, w!("Новая вкладка\tCtrl+T"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN_SETTINGS, w!("Настройки интерфейса"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_SPLIT_VIEW, w!("Разделить экран (Split View)"));
        if state_rc.borrow().split_tab_id.is_some() {
            let _ = AppendMenuW(menu, MF_STRING, CMD_SWAP_SPLIT, w!("Поменять экраны местами"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_CLOSE_SPLIT, w!("Закрыть второй экран"));
        }
        let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_DARK_SITE, w!("Тёмный режим: исключить/вкл. сайт"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_CLOSE_TAB, w!("Закрыть вкладку\tCtrl+W"));
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_SLEEP_INACTIVE,
            w!("Усыпить фоновые вкладки (ОЗУ)"),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

        // Bookmarks submenu
        if let Ok(bm_menu) = CreatePopupMenu() {
            if bookmarks.is_empty() {
                let _ = AppendMenuW(bm_menu, MF_STRING | MF_GRAYED, 0, w!("(пусто)"));
            } else {
                for (idx, bm) in bookmarks.iter().take(25).enumerate() {
                    let label = to_wide(&truncate(&bm.title, 42));
                    let _ = AppendMenuW(bm_menu, MF_STRING, CMD_BOOKMARK_BASE + idx, PCWSTR(label.as_ptr()));
                }
            }
            let _ = AppendMenuW(menu, MF_POPUP, bm_menu.0 as usize, w!("Закладки"));
        }

        // History submenu
        if let Ok(hist_menu) = CreatePopupMenu() {
            if history.is_empty() {
                let _ = AppendMenuW(hist_menu, MF_STRING | MF_GRAYED, 0, w!("(пусто)"));
            } else {
                for (idx, h) in history.iter().enumerate() {
                    let label = to_wide(&truncate(&h.title, 42));
                    let _ = AppendMenuW(hist_menu, MF_STRING, CMD_HISTORY_BASE + idx, PCWSTR(label.as_ptr()));
                }
                let _ = AppendMenuW(hist_menu, MF_SEPARATOR, 0, PCWSTR::null());
                let _ = AppendMenuW(hist_menu, MF_STRING, CMD_CLEAR_HISTORY, w!("Очистить историю"));
            }
            let _ = AppendMenuW(menu, MF_POPUP, hist_menu.0 as usize, w!("История"));
        }

        // Profiles submenu
        if let Ok(prof_menu) = CreatePopupMenu() {
            for (idx, p) in profiles.iter().enumerate() {
                let flags = if p.id == profile_id {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                };
                let label = to_wide(&p.name);
                let _ = AppendMenuW(prof_menu, flags, CMD_PROFILE_BASE + idx, PCWSTR(label.as_ptr()));
            }
            let _ = AppendMenuW(prof_menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(prof_menu, MF_STRING, CMD_NEW_PROFILE, w!("+ Создать профиль..."));
            let _ = AppendMenuW(menu, MF_POPUP, prof_menu.0 as usize, w!("Профили (аккаунты Google)"));
        }

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

        // AdBlock section
        let ab_label = to_wide(&format!(
            "AdBlock ({} правил, блок: {})",
            rules, total_blocked
        ));
        let ab_flags = if global_on {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(menu, ab_flags, CMD_TOGGLE_ADBLOCK_GLOBAL, PCWSTR(ab_label.as_ptr()));
        if !active_host.is_empty() {
            let site_label = to_wide(&if site_paused {
                format!("Включить AdBlock для {}", active_host)
            } else {
                format!("Отключить AdBlock для {}", active_host)
            });
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_ADBLOCK_SITE, PCWSTR(site_label.as_ptr()));
        }
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_UPDATE_FILTERS,
            w!("Обновить фильтры (EasyList)"),
        );

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_DEVTOOLS, w!("Инструменты разработчика\tF12"));

        let mut pt = POINT { x, y };
        let _ = ClientToScreen(hwnd, &mut pt);
        let _ = TrackPopupMenu(menu, TPM_RIGHTALIGN | TPM_TOPALIGN, pt.x, pt.y, None, hwnd, None);
        let _ = DestroyMenu(menu);
    }
}

fn handle_command(state_rc: &Rc<RefCell<AppState>>, cmd: usize) {
    match cmd {
        CMD_NEW_TAB => open_new_tab(state_rc, HOME_URL, true),
        CMD_OPEN_SETTINGS => open_settings_tab(state_rc),
        CMD_SPLIT_VIEW => {
            let split_id = {
                let mut st = state_rc.borrow_mut();
                if let Some(existing) = st
                    .tabs
                    .iter()
                    .find(|t| t.id != st.active_tab_id)
                    .map(|t| t.id)
                {
                    st.split_tab_id = Some(existing);
                    existing
                } else {
                    let id = st.create_tab_data(HOME_URL.to_string(), "Новая вкладка".to_string());
                    st.split_tab_id = Some(id);
                    id
                }
            };
            layout_controls_rc(state_rc);
            ensure_tab_loaded(state_rc, split_id);
        }
        CMD_SWAP_SPLIT => {
            {
                let mut st = state_rc.borrow_mut();
                if let Some(sid) = st.split_tab_id {
                    let aid = st.active_tab_id;
                    st.active_tab_id = sid;
                    st.split_tab_id = Some(aid);
                    st.repaint_chrome();
                }
            }
            layout_controls_rc(state_rc);
            sync_omnibox_text_rc(state_rc);
        }
        CMD_CLOSE_SPLIT => {
            {
                let mut st = state_rc.borrow_mut();
                if let Some(sid) = st.split_tab_id.take() {
                    if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == sid) {
                        tab.set_visible(false);
                    }
                    st.repaint_chrome();
                }
            }
            layout_controls_rc(state_rc);
        }
        CMD_TOGGLE_DARK_SITE => {
            let (host, excluded, wv_opt) = {
                let mut st = state_rc.borrow_mut();
                let url = st.active_tab().map(|t| t.url.clone()).unwrap_or_default();
                let host = extract_host(&url);
                let ex_list = st.storage.list_dark_exceptions().unwrap_or_default();
                let currently = ex_list.iter().any(|d| d == &host);
                let next = !currently;
                let _ = st.storage.set_dark_exception(&host, next);
                st.show_toast(if next {
                    format!("Тёмный режим отключён для {}", host)
                } else {
                    format!("Тёмный режим включён для {}", host)
                });
                let wv = st.active_tab().and_then(|t| t.webview.clone());
                let should_dark = st.appearance.dark_pages_enabled && !next;
                (host, should_dark, wv)
            };
            let _ = host;
            if let Some(wv) = wv_opt {
                webview_tab::inject_dark_mode_css(&wv, excluded);
            }
        }
        CMD_CLOSE_TAB => {
            let id = state_rc.borrow().active_tab_id;
            close_tab(state_rc, id);
        }
        CMD_GOOGLE_AUTH => {
            let signed_in = state_rc.borrow().appearance.google_signed_in;
            if signed_in {
                open_new_tab(state_rc, "https://myaccount.google.com", true);
            } else {
                open_new_tab(state_rc, "https://accounts.google.com", true);
            }
        }
        CMD_GOOGLE_SIGNOUT => {
            open_new_tab(state_rc, "https://accounts.google.com/Logout", true);
        }
        CMD_SLEEP_INACTIVE => {
            let mut st = state_rc.borrow_mut();
            st.sleep_inactive_tabs(true);
            st.show_toast("Вкладка переведена в спящий режим");
        }
        CMD_TOGGLE_ADBLOCK_GLOBAL => {
            let mut st = state_rc.borrow_mut();
            let next = !st.adblock.is_enabled();
            st.adblock.set_enabled(next);
            st.show_toast(if next {
                "Блокировщик рекламы включён"
            } else {
                "Блокировщик рекламы выключен"
            });
        }
        CMD_TOGGLE_ADBLOCK_SITE => toggle_adblock_for_current_site(state_rc),
        CMD_UPDATE_FILTERS => {
            let ab = {
                let mut st = state_rc.borrow_mut();
                st.show_toast("Обновление EasyList...");
                Rc::clone(&st.adblock)
            };
            let hwnd_raw = state_rc.borrow().hwnd.0 as isize;
            ab.spawn_filter_download(move |ok| {
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd_raw as *mut _)),
                        WM_APP + 1,
                        WPARAM(if ok { 1 } else { 0 }),
                        LPARAM(0),
                    );
                }
            });
        }
        CMD_CLEAR_HISTORY => {
            let mut st = state_rc.borrow_mut();
            let pid = st.active_profile.id;
            let _ = st.storage.clear_history(pid);
            st.show_toast("История очищена");
        }
        CMD_DEVTOOLS => {
            let st = state_rc.borrow();
            if let Some(tab) = st.active_tab() {
                tab.open_devtools();
            }
        }
        CMD_NEW_PROFILE => {
            let new_prof = {
                let mut st = state_rc.borrow_mut();
                let next_num = st.profiles.len() + 1;
                let name = format!("Профиль {}", next_num);
                match st.storage.create_profile(&name, "#8ab4c9") {
                    Ok(p) => {
                        st.profiles.push(p.clone());
                        Some(p)
                    }
                    Err(_) => None,
                }
            };
            if let Some(p) = new_prof {
                switch_profile(state_rc, p);
            }
        }
        c if (CMD_BOOKMARK_BASE..CMD_HISTORY_BASE).contains(&c) => {
            let url = state_rc
                .borrow()
                .menu_bookmarks
                .get(c - CMD_BOOKMARK_BASE)
                .cloned();
            if let Some(u) = url {
                open_new_tab(state_rc, &u, true);
            }
        }
        c if (CMD_HISTORY_BASE..CMD_PROFILE_BASE).contains(&c) => {
            let url = state_rc
                .borrow()
                .menu_history
                .get(c - CMD_HISTORY_BASE)
                .cloned();
            if let Some(u) = url {
                open_new_tab(state_rc, &u, true);
            }
        }
        c if (CMD_TAB_OVERFLOW_BASE..CMD_CTX_PIN).contains(&c) => {
            let tid = state_rc
                .borrow()
                .menu_tab_ids
                .get(c - CMD_TAB_OVERFLOW_BASE)
                .copied();
            if let Some(id) = tid {
                select_tab(state_rc, id);
            }
        }
        CMD_CTX_PIN => {
            let mut st = state_rc.borrow_mut();
            if let Some(tid) = st.ctx_tab_id {
                let mut msg = String::new();
                if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tid) {
                    tab.is_pinned = !tab.is_pinned;
                    msg = if tab.is_pinned {
                        "Вкладка закреплена".to_string()
                    } else {
                        "Вкладка откреплена".to_string()
                    };
                }
                // Keep pinned tabs grouped on the left while preserving relative order
                st.tabs.sort_by_key(|t| !t.is_pinned);
                st.save_session();
                st.repaint_chrome();
                if !msg.is_empty() {
                    st.show_toast(msg);
                }
            }
        }
        CMD_CTX_MUTE => {
            let mut st = state_rc.borrow_mut();
            if let Some(tid) = st.ctx_tab_id {
                let mut msg = String::new();
                if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tid) {
                    let next = !tab.is_muted;
                    tab.set_muted(next);
                    msg = if next {
                        "Звук вкладки выключен".to_string()
                    } else {
                        "Звук вкладки включён".to_string()
                    };
                }
                st.repaint_chrome();
                if !msg.is_empty() {
                    st.show_toast(msg);
                }
            }
        }
        CMD_CTX_DUP => {
            let dup_info = {
                let st = state_rc.borrow();
                st.ctx_tab_id
                    .and_then(|tid| st.tabs.iter().find(|t| t.id == tid))
                    .map(|t| (t.url.clone(), t.title.clone()))
            };
            if let Some((url, _title)) = dup_info {
                open_new_tab(state_rc, &url, true);
                state_rc.borrow_mut().show_toast("Вкладка продублирована");
            }
        }
        CMD_CTX_SLEEP => {
            let wake_id = {
                let mut st = state_rc.borrow_mut();
                if let Some(tid) = st.ctx_tab_id {
                    let active_id = st.active_tab_id;
                    let mut should_wake = false;
                    let mut toast_msg: Option<&'static str> = None;
                    if let Some(tab) = st.tabs.iter_mut().find(|t| t.id == tid) {
                        if tab.is_sleeping() {
                            should_wake = true;
                        } else if tid != active_id {
                            tab.discard();
                            toast_msg = Some("Вкладка переведена в спящий режим");
                        } else {
                            toast_msg = Some("Нельзя усыпить активную вкладку");
                        }
                    }
                    if let Some(m) = toast_msg {
                        st.show_toast(m);
                    }
                    st.repaint_chrome();
                    if should_wake { Some(tid) } else { None }
                } else {
                    None
                }
            };
            if let Some(tid) = wake_id {
                select_tab(state_rc, tid);
            }
        }
        CMD_CTX_CLOSE => {
            let tid = state_rc.borrow().ctx_tab_id;
            if let Some(id) = tid {
                close_tab(state_rc, id);
            }
        }
        CMD_CTX_GROUP_WORK => set_tab_group(state_rc, Some(("Работа", "#7da6c9"))),
        CMD_CTX_GROUP_GAMES => set_tab_group(state_rc, Some(("Игры", "#c97d7d"))),
        CMD_CTX_GROUP_SCHOOL => set_tab_group(state_rc, Some(("Учёба", "#8ab88e"))),
        CMD_CTX_GROUP_STAR => set_tab_group(state_rc, Some(("Важное", "#c8a26d"))),
        CMD_CTX_GROUP_AURORA => set_tab_group(state_rc, Some(("Аврора", "#00e5ff"))),
        CMD_CTX_GROUP_NONE => set_tab_group(state_rc, None),
        c if c >= CMD_PROFILE_BASE && c < CMD_TAB_OVERFLOW_BASE => {
            let prof = state_rc
                .borrow()
                .menu_profiles
                .get(c - CMD_PROFILE_BASE)
                .cloned();
            if let Some(p) = prof {
                switch_profile(state_rc, p);
            }
        }
        _ => {}
    }
}

fn focus_omnibox(state_rc: &Rc<RefCell<AppState>>) {
    let omni = {
        let mut st = state_rc.borrow_mut();
        st.omnibox_focused = true;
        st.repaint_chrome();
        st.omnibox
    };
    layout_controls_rc(state_rc);
    unsafe {
        let _ = ShowWindow(omni, SW_SHOW);
        let _ = SetFocus(Some(omni));
        let _ = SendMessageW(omni, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
    }
}

fn unfocus_omnibox(state_rc: &Rc<RefCell<AppState>>) {
    let omni_to_hide = {
        let mut st = state_rc.borrow_mut();
        if st.omnibox_focused {
            st.omnibox_focused = false;
            st.repaint_chrome();
            Some(st.omnibox)
        } else {
            None
        }
    };
    if let Some(omni) = omni_to_hide {
        unsafe {
            let _ = ShowWindow(omni, SW_HIDE);
        }
    }
}

fn match_shortcut(combo: &str, ctrl: bool, shift: bool, alt: bool, vk: u32) -> bool {
    let mut need_ctrl = false;
    let mut need_shift = false;
    let mut need_alt = false;
    let mut key_part = "";
    for part in combo.split('+') {
        let p = part.trim();
        if p.eq_ignore_ascii_case("Ctrl") || p.eq_ignore_ascii_case("Control") {
            need_ctrl = true;
        } else if p.eq_ignore_ascii_case("Shift") {
            need_shift = true;
        } else if p.eq_ignore_ascii_case("Alt") {
            need_alt = true;
        } else {
            key_part = p;
        }
    }
    if need_ctrl != ctrl || need_shift != shift || need_alt != alt || key_part.is_empty() {
        return false;
    }
    let expected_vk: Option<u32> = match key_part.to_ascii_uppercase().as_str() {
        "TAB" => Some(0x09),
        "SPACE" => Some(0x20),
        "ENTER" => Some(0x0D),
        "F1" => Some(0x70),
        "F2" => Some(0x71),
        "F3" => Some(0x72),
        "F4" => Some(0x73),
        "F5" => Some(0x74),
        "F6" => Some(0x75),
        "F11" => Some(0x7A),
        "F12" => Some(0x7B),
        "," | "COMMA" => Some(0xBC), // VK_OEM_COMMA
        "." | "PERIOD" => Some(0xBE), // VK_OEM_PERIOD
        "-" | "MINUS" => Some(0xBD),
        "=" | "PLUS" => Some(0xBB),
        s if s.len() == 1 => {
            let ch = s.chars().next().unwrap();
            if ch.is_ascii_alphanumeric() {
                Some(ch as u32)
            } else {
                None
            }
        }
        _ => None,
    };
    expected_vk == Some(vk)
}

fn can_match_shortcut(state_rc: &Rc<RefCell<AppState>>, vk: u32) -> bool {
    let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
    let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
    let alt = unsafe { GetKeyState(VK_MENU.0 as i32) } < 0;
    let st = state_rc.borrow();
    st.appearance
        .shortcuts
        .values()
        .any(|c| match_shortcut(c, ctrl, shift, alt, vk))
}

fn handle_shortcuts(state_rc: &Rc<RefCell<AppState>>, vk: u32) -> bool {
    let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
    let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
    let alt = unsafe { GetKeyState(VK_MENU.0 as i32) } < 0;

    let shortcuts = state_rc.borrow().appearance.shortcuts.clone();
    let check = |name: &str| -> bool {
        shortcuts
            .get(name)
            .map(|c| match_shortcut(c, ctrl, shift, alt, vk))
            .unwrap_or(false)
    };

    if check("new_tab") {
        open_new_tab(state_rc, HOME_URL, true);
        return true;
    }
    if check("close_tab") {
        let id = state_rc.borrow().active_tab_id;
        close_tab(state_rc, id);
        return true;
    }
    if check("focus_omnibox") {
        focus_omnibox(state_rc);
        return true;
    }
    if check("reload") {
        reload_active_tab_rc(state_rc);
        return true;
    }
    if check("bookmark") {
        toggle_bookmark_active(state_rc);
        return true;
    }
    if check("next_tab") {
        let next_id = {
            let st = state_rc.borrow();
            if st.tabs.len() <= 1 {
                None
            } else {
                let cur = st
                    .tabs
                    .iter()
                    .position(|t| t.id == st.active_tab_id)
                    .unwrap_or(0);
                Some(st.tabs[(cur + 1) % st.tabs.len()].id)
            }
        };
        if let Some(id) = next_id {
            select_tab(state_rc, id);
        }
        return true;
    }
    if check("devtools") {
        if let Some(tab) = state_rc.borrow().active_tab() {
            tab.open_devtools();
        }
        return true;
    }
    if check("settings") {
        open_settings_tab(state_rc);
        return true;
    }

    if ctrl && !alt {
        match vk {
            0x54 => {
                // Ctrl+T
                open_new_tab(state_rc, HOME_URL, true);
                return true;
            }
            0x57 => {
                // Ctrl+W
                let id = state_rc.borrow().active_tab_id;
                close_tab(state_rc, id);
                return true;
            }
            0x4C => {
                // Ctrl+L
                focus_omnibox(state_rc);
                return true;
            }
            0x52 => {
                // Ctrl+R
                reload_active_tab_rc(state_rc);
                return true;
            }
            0x44 => {
                // Ctrl+D
                toggle_bookmark_active(state_rc);
                return true;
            }
            0x09 => {
                // Ctrl+Tab / Ctrl+Shift+Tab
                let next_id = {
                    let st = state_rc.borrow();
                    if st.tabs.len() <= 1 {
                        None
                    } else {
                        let cur = st
                            .tabs
                            .iter()
                            .position(|t| t.id == st.active_tab_id)
                            .unwrap_or(0);
                        let next = if shift {
                            (cur + st.tabs.len() - 1) % st.tabs.len()
                        } else {
                            (cur + 1) % st.tabs.len()
                        };
                        Some(st.tabs[next].id)
                    }
                };
                if let Some(id) = next_id {
                    select_tab(state_rc, id);
                }
                return true;
            }
            _ => {}
        }
    }

    if alt && !ctrl {
        match vk {
            0x25 => {
                // Alt+Left
                if let Some(tab) = state_rc.borrow().active_tab() {
                    tab.go_back();
                }
                return true;
            }
            0x27 => {
                // Alt+Right
                if let Some(tab) = state_rc.borrow().active_tab() {
                    tab.go_forward();
                }
                return true;
            }
            0x44 => {
                // Alt+D
                focus_omnibox(state_rc);
                return true;
            }
            _ => {}
        }
    }

    match vk {
        0x74 => {
            // F5
            reload_active_tab_rc(state_rc);
            return true;
        }
        0x7B => {
            // F12
            if let Some(tab) = state_rc.borrow().active_tab() {
                tab.open_devtools();
            }
            return true;
        }
        _ => {}
    }

    false
}

unsafe fn draw_utf16_text(
    hdc: windows::Win32::Graphics::Gdi::HDC,
    text: &str,
    rect: RECT,
    flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let mut r = rect;
    let _ = DrawTextW(hdc, &mut wide, &mut r, flags);
}

fn tab_clean_label(url: &str, title: &str) -> String {
    if url == NEWTAB_URL {
        return "Новая вкладка".to_string();
    }
    if is_settings_url(url) {
        return "Настройки".to_string();
    }
    let t = title.trim();
    if t.is_empty() || t.starts_with("http://") || t.starts_with("https://") {
        display_domain_for_url(url)
    } else {
        t.to_string()
    }
}

fn tab_icon_char(url: &str, title: &str) -> String {
    if url == NEWTAB_URL {
        return "◈".to_string();
    }
    if is_settings_url(url) {
        return "⚙".to_string();
    }
    let label = tab_clean_label(url, title);
    label
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "•".to_string())
}

fn tab_display_text(mode: &str, is_sleep: bool, url: &str, title: &str, max_chars: usize) -> String {
    let prefix = if is_sleep { "💤 " } else { "" };
    match mode {
        "icon" => format!("{}{}", prefix, tab_icon_char(url, title)),
        "text" => format!("{}{}", prefix, truncate(&tab_clean_label(url, title), max_chars)),
        _ => format!("{}{}", prefix, truncate(&tab_clean_label(url, title), max_chars)),
    }
}

fn display_domain_for_url(url: &str) -> String {
    if url == NEWTAB_URL {
        return "Новая вкладка".to_string();
    }
    if is_settings_url(url) {
        let tab = settings_tab_from_url(url);
        return format!("Настройки / {}", tab);
    }
    let host = extract_host(url);
    if !host.is_empty() {
        return host.strip_prefix("www.").unwrap_or(&host).to_string();
    }
    if url.trim().is_empty() {
        "Новая вкладка".to_string()
    } else {
        truncate(url, 34)
    }
}

fn omnibox_tint_rgb(appearance: &AppearanceSettings) -> (u8, u8, u8) {
    let c1 = parse_hex_rgb(&appearance.grad_color1).unwrap_or((22, 22, 20));
    let c2 = parse_hex_rgb(&appearance.grad_color2).unwrap_or((35, 36, 37));
    let mid = lerp_rgb(c1, c2, 0.5);
    if theme::rgb_luminance(mid) < 0.25 {
        lerp_rgb(mid, (255, 255, 255), 0.09)
    } else {
        lerp_rgb(mid, (0, 0, 0), 0.14)
    }
}

fn host_badge_color(url: &str) -> (u8, u8, u8) {
    let h = extract_host(url);
    if h.contains("youtube") {
        return (206, 78, 78);
    }
    if h.contains("google") || h.contains("gmail") {
        return (94, 152, 212);
    }
    if h.contains("github") {
        return (124, 134, 148);
    }
    if h.contains("telegram") {
        return (72, 162, 206);
    }
    let palette: [(u8, u8, u8); 6] = [
        (138, 180, 201),
        (142, 177, 149),
        (200, 162, 109),
        (184, 134, 148),
        (126, 154, 186),
        (164, 158, 122),
    ];
    let sum: usize = h.bytes().map(|b| b as usize).sum();
    palette[sum % palette.len()]
}

unsafe fn draw_account_avatar(
    mem_dc: windows::Win32::Graphics::Gdi::HDC,
    rect: RECT,
    profile_color: (u8, u8, u8),
    letter: &str,
    signed_in: bool,
    font: HFONT,
) {
    let br = CreateSolidBrush(rgb(profile_color.0, profile_color.1, profile_color.2));
    let pen = CreatePen(PS_SOLID, 1, rgb(profile_color.0, profile_color.1, profile_color.2));
    let old_b = SelectObject(mem_dc, br.into());
    let old_p = SelectObject(mem_dc, pen.into());
    let _ = Ellipse(mem_dc, rect.left, rect.top, rect.right, rect.bottom);
    SelectObject(mem_dc, old_b);
    SelectObject(mem_dc, old_p);
    let _ = DeleteObject(pen.into());
    let _ = DeleteObject(br.into());

    let old_f = SelectObject(mem_dc, font.into());
    SetTextColor(mem_dc, rgb(20, 20, 18));
    draw_utf16_text(mem_dc, letter, rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(mem_dc, old_f);

    if signed_in {
        // Small green status dot on bottom-right edge (Google signed-in indicator)
        let dot_br = CreateSolidBrush(rgb(0, 229, 133));
        let dot_pen = CreatePen(PS_SOLID, 1, rgb(14, 18, 22));
        let ob = SelectObject(mem_dc, dot_br.into());
        let op = SelectObject(mem_dc, dot_pen.into());
        let _ = Ellipse(
            mem_dc,
            rect.right - 8,
            rect.bottom - 8,
            rect.right + 1,
            rect.bottom + 1,
        );
        SelectObject(mem_dc, ob);
        SelectObject(mem_dc, op);
        let _ = DeleteObject(dot_pen.into());
        let _ = DeleteObject(dot_br.into());
    }
}

fn paint_chrome(state_rc: &Rc<RefCell<AppState>>, hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let chrome_r = state_rc.borrow().chrome_rect();
        let w = (chrome_r.right - chrome_r.left).max(1);
        let h = (chrome_r.bottom - chrome_r.top).max(1);

        // Double buffer matching chrome_rect size
        let mem_dc = CreateCompatibleDC(Some(hdc));
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem_dc, bmp.into());

        // Clear hit rects for this frame
        {
            state_rc.borrow_mut().hit_rects.clear();
        }

        let st = state_rc.borrow();
        let pos = st.appearance.toolbar_position.as_str();
        let is_vertical = pos == "left" || pos == "right";

        let br_bg = CreateSolidBrush(color(COL_BG));
        let br_nav = CreateSolidBrush(color(COL_TAB_ACTIVE));
        let br_tab_sleep = CreateSolidBrush(color(COL_TAB_SLEEP));

        let c1 = parse_hex_rgb(&st.appearance.grad_color1).unwrap_or((22, 22, 20));
        let c2 = parse_hex_rgb(&st.appearance.grad_color2).unwrap_or((35, 36, 37));
        let accent_rgb = parse_hex_rgb(&st.appearance.accent_color).unwrap_or((200, 162, 109));
        let omni_rgb = omnibox_tint_rgb(&st.appearance);

        // 1) Draw chrome background (gradient or flat)
        if st.appearance.apply_to_chrome && st.appearance.gradient_enabled {
            let ang = (st.appearance.grad_angle as f32 - 90.0).to_radians();
            let dx = ang.cos();
            let dy = ang.sin();
            if is_vertical {
                let strips = 32i32;
                let sh = ((h as f32) / strips as f32).ceil() as i32;
                for i in 0..strips {
                    let y0 = i * sh;
                    let y1 = (y0 + sh).min(h);
                    let ny = (y0 as f32 + sh as f32 * 0.5) / h.max(1) as f32 - 0.5;
                    let t = (0.5 + ny * dy + 0.15 * dx).clamp(0.0, 1.0);
                    let col = lerp_rgb(c1, c2, t);
                    let br = CreateSolidBrush(rgb(col.0, col.1, col.2));
                    FillRect(
                        mem_dc,
                        &RECT {
                            left: 0,
                            top: y0,
                            right: w,
                            bottom: y1,
                        },
                        br,
                    );
                    let _ = DeleteObject(br.into());
                }
            } else {
                let strips = 32i32;
                let sw = ((w as f32) / strips as f32).ceil() as i32;
                let tab_is_top = pos != "bottom";
                let split_y = if tab_is_top { TAB_BAR_H } else { NAV_BAR_H };
                for i in 0..strips {
                    let x0 = i * sw;
                    let x1 = (x0 + sw).min(w);
                    let nx = (x0 as f32 + sw as f32 * 0.5) / w.max(1) as f32 - 0.5;
                    let t_top = (0.5 + nx * dx - 0.25 * dy).clamp(0.0, 1.0);
                    let t_bot = (0.5 + nx * dx + 0.25 * dy).clamp(0.0, 1.0);
                    let top_c = lerp_rgb(c1, c2, t_top);
                    let bot_c = lerp_rgb(c1, c2, t_bot);
                    let b_top = CreateSolidBrush(rgb(top_c.0, top_c.1, top_c.2));
                    let b_bot = CreateSolidBrush(rgb(bot_c.0, bot_c.1, bot_c.2));
                    FillRect(
                        mem_dc,
                        &RECT {
                            left: x0,
                            top: 0,
                            right: x1,
                            bottom: split_y,
                        },
                        b_top,
                    );
                    FillRect(
                        mem_dc,
                        &RECT {
                            left: x0,
                            top: split_y,
                            right: x1,
                            bottom: h,
                        },
                        b_bot,
                    );
                    let _ = DeleteObject(b_top.into());
                    let _ = DeleteObject(b_bot.into());
                }
            }
        } else if st.appearance.apply_to_chrome {
            let flat = CreateSolidBrush(rgb(c1.0, c1.1, c1.2));
            FillRect(
                mem_dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                },
                flat,
            );
            let _ = DeleteObject(flat.into());
        } else {
            FillRect(
                mem_dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                },
                if is_vertical { br_bg } else { br_nav },
            );
            if !is_vertical {
                let tab_r = if pos == "bottom" {
                    RECT {
                        left: 0,
                        top: NAV_BAR_H,
                        right: w,
                        bottom: h,
                    }
                } else {
                    RECT {
                        left: 0,
                        top: 0,
                        right: w,
                        bottom: TAB_BAR_H,
                    }
                };
                FillRect(mem_dc, &tab_r, br_bg);
            }
        }

        // 1b) Subtle Aurora sheen on chrome when Aurora theme is active
        if st.appearance.apply_to_chrome && st.appearance.aurora_enabled {
            let ac1 = parse_hex_rgb(&st.appearance.aurora_color1).unwrap_or((0, 255, 133));
            let ac2 = parse_hex_rgb(&st.appearance.aurora_color2).unwrap_or((0, 229, 255));
            let ac3 = parse_hex_rgb(&st.appearance.aurora_color3).unwrap_or((156, 77, 255));
            let inten = st.appearance.aurora_intensity.clamp(0.08, 1.0) * 0.34;
            let strips = 36i32;
            let sw = ((w as f32) / strips as f32).ceil() as i32;
            for i in 0..strips {
                let x0 = i * sw;
                let x1 = (x0 + sw).min(w);
                let u = i as f32 / strips as f32;
                let base_bg = lerp_rgb(c1, c2, u);
                let aur = if u < 0.55 {
                    lerp_rgb(ac1, ac2, u / 0.55)
                } else {
                    lerp_rgb(ac2, ac3, (u - 0.55) / 0.45)
                };
                let wave = 0.5 + 0.5 * (u * std::f32::consts::PI * 2.0 + st.particles.time * 0.35).sin();
                let col = blend_rgb(base_bg, aur, inten * (0.45 + 0.55 * wave));
                let br = CreateSolidBrush(rgb(col.0, col.1, col.2));
                FillRect(
                    mem_dc,
                    &RECT {
                        left: x0,
                        top: 0,
                        right: x1,
                        bottom: h,
                    },
                    br,
                );
                let _ = DeleteObject(br.into());
            }
        }

        // 2) Draw tiny twinkling stars
        if st.appearance.apply_to_chrome && st.appearance.stars_enabled {
            let star_c = parse_hex_rgb(&st.appearance.stars_color).unwrap_or((242, 239, 230));
            let base_bg = lerp_rgb(c1, c2, 0.5);
            let scale = st.appearance.stars_size;
            let op = st.appearance.stars_opacity;
            let t = st.particles.time;
            let twinkle = st.appearance.stars_twinkle;
            for s in &st.particles.stars {
                let tw = if twinkle {
                    0.35 + 0.65 * (0.5 + 0.5 * (t * s.speed + s.phase).sin())
                } else {
                    1.0
                };
                let alpha = (op * tw * 0.85).clamp(0.05, 1.0);
                let blended = blend_rgb(base_bg, star_c, alpha);
                let px = (s.x * w as f32) as i32;
                let py = (s.y * h as f32) as i32;
                let r = (s.size * scale * 0.65).round().max(1.0) as i32;
                let br = CreateSolidBrush(rgb(blended.0, blended.1, blended.2));
                FillRect(
                    mem_dc,
                    &RECT {
                        left: px,
                        top: py,
                        right: (px + r).min(w),
                        bottom: (py + r).min(h),
                    },
                    br,
                );
                let _ = DeleteObject(br.into());
            }
        }

        // 3) Draw tiny drifting snowflakes
        if st.appearance.apply_to_chrome && st.appearance.snow_enabled {
            let snow_c = parse_hex_rgb(&st.appearance.snow_color).unwrap_or((234, 242, 248));
            let base_bg = lerp_rgb(c1, c2, 0.5);
            let scale = st.appearance.snow_size;
            let op = st.appearance.snow_opacity;
            for f in &st.particles.snow {
                let blended = blend_rgb(base_bg, snow_c, (op * 0.88).clamp(0.1, 1.0));
                let px = (f.x * w as f32) as i32;
                let py = (f.y * h as f32) as i32;
                let r = (f.size * scale * 0.72).round().max(1.0) as i32;
                let br = CreateSolidBrush(rgb(blended.0, blended.1, blended.2));
                FillRect(
                    mem_dc,
                    &RECT {
                        left: px,
                        top: py,
                        right: (px + r).min(w),
                        bottom: (py + r).min(h),
                    },
                    br,
                );
                let _ = DeleteObject(br.into());
            }
        }

        SetBkMode(mem_dc, TRANSPARENT);
        let old_font = SelectObject(mem_dc, st.font_ui.into());
        let mut new_hits: Vec<HitRect> = Vec::new();

        let active_tab = st.active_tab();
        let can_back = active_tab.map(|t| t.can_go_back).unwrap_or(false);
        let can_fwd = active_tab.map(|t| t.can_go_forward).unwrap_or(false);
        let active_url = active_tab.map(|t| t.url.clone()).unwrap_or_default();
        let blocked_count = active_tab.map(|t| t.blocked_count).unwrap_or(0);
        let is_bm = !active_url.is_empty() && st.storage.is_bookmarked(st.active_profile.id, &active_url);
        let host = extract_host(&active_url);
        let ab_on = st.adblock.is_enabled() && (host.is_empty() || !st.adblock.is_domain_whitelisted(&host));

        // 4) Draw tabs + nav controls depending on toolbar_position
        if is_vertical {
            // Top action row in sidebar (y = 6..34)
            let nav_btns = [
                (8, 34, "←", can_back, HitAction::Back),
                (36, 62, "→", can_fwd, HitAction::Forward),
                (64, 90, "↻", true, HitAction::Reload),
            ];
            for (l, r, label, enabled, action) in nav_btns {
                let br = RECT {
                    left: l,
                    top: 6,
                    right: r,
                    bottom: 34,
                };
                SetTextColor(mem_dc, color(if enabled { COL_TEXT } else { 0x00555555 }));
                draw_utf16_text(mem_dc, label, br, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                new_hits.push(HitRect { rect: br, action });
            }

            // Right-side icons in sidebar top row
            let star_r = RECT {
                left: w - 128,
                top: 6,
                right: w - 102,
                bottom: 34,
            };
            SetTextColor(mem_dc, color(if is_bm { COL_STAR_ON } else { COL_TEXT_DIM }));
            draw_utf16_text(
                mem_dc,
                if is_bm { "★" } else { "☆" },
                star_r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            new_hits.push(HitRect {
                rect: star_r,
                action: HitAction::BookmarkStar,
            });

            let shield_r = RECT {
                left: w - 100,
                top: 6,
                right: w - 58,
                bottom: 34,
            };
            let _ = SelectObject(mem_dc, st.font_small.into());
            SetTextColor(
                mem_dc,
                color(if ab_on { COL_SHIELD_ON } else { COL_SHIELD_OFF }),
            );
            let shield_label = if blocked_count > 0 {
                format!("🛡{}", blocked_count)
            } else if ab_on {
                "🛡".to_string()
            } else {
                "🛡✕".to_string()
            };
            draw_utf16_text(
                mem_dc,
                &shield_label,
                shield_r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            new_hits.push(HitRect {
                rect: shield_r,
                action: HitAction::AdblockShield,
            });

            let _ = SelectObject(mem_dc, st.font_ui.into());
            let gear_r = RECT {
                left: w - 56,
                top: 6,
                right: w - 30,
                bottom: 34,
            };
            SetTextColor(mem_dc, color(COL_TEXT_DIM));
            draw_utf16_text(mem_dc, "⚙", gear_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            new_hits.push(HitRect {
                rect: gear_r,
                action: HitAction::Settings,
            });

            let _ = SelectObject(mem_dc, st.font_bold.into());
            let menu_r = RECT {
                left: w - 28,
                top: 6,
                right: w - 6,
                bottom: 34,
            };
            SetTextColor(mem_dc, color(COL_TEXT));
            draw_utf16_text(mem_dc, "≡", menu_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            new_hits.push(HitRect {
                rect: menu_r,
                action: HitAction::Menu,
            });

            // Borderless tinted pill omnibox (Centered Domain style)
            let pill_r = RECT {
                left: 10,
                top: 41,
                right: w - 10,
                bottom: 71,
            };
            let br_pill = CreateSolidBrush(rgb(omni_rgb.0, omni_rgb.1, omni_rgb.2));
            let pen_none = CreatePen(
                PS_SOLID,
                1,
                if st.omnibox_focused {
                    rgb(accent_rgb.0, accent_rgb.1, accent_rgb.2)
                } else {
                    rgb(omni_rgb.0, omni_rgb.1, omni_rgb.2)
                },
            );
            let old_pen = SelectObject(mem_dc, pen_none.into());
            let old_br = SelectObject(mem_dc, br_pill.into());
            let _ = RoundRect(
                mem_dc,
                pill_r.left,
                pill_r.top,
                pill_r.right,
                pill_r.bottom,
                10,
                10,
            );
            SelectObject(mem_dc, old_br);
            SelectObject(mem_dc, old_pen);
            let _ = DeleteObject(pen_none.into());
            let _ = DeleteObject(br_pill.into());

            if !st.omnibox_focused {
                let _ = SelectObject(mem_dc, st.font_ui.into());
                SetTextColor(mem_dc, color(COL_TEXT));
                let domain = display_domain_for_url(&active_url);
                let text_r = RECT {
                    left: pill_r.left + 10,
                    top: pill_r.top,
                    right: pill_r.right - 10,
                    bottom: pill_r.bottom,
                };
                draw_utf16_text(
                    mem_dc,
                    &domain,
                    text_r,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                new_hits.push(HitRect {
                    rect: pill_r,
                    action: HitAction::FocusOmnibox,
                });
            }

            // '+ Новая вкладка' button
            let _ = SelectObject(mem_dc, st.font_ui.into());
            let plus_r = RECT {
                left: 10,
                top: 82,
                right: w - 10,
                bottom: 112,
            };
            SetTextColor(mem_dc, color(COL_TEXT_DIM));
            draw_utf16_text(
                mem_dc,
                "+  Новая вкладка",
                plus_r,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            new_hits.push(HitRect {
                rect: plus_r,
                action: HitAction::NewTab,
            });

            // Vertical tab list
            let mut ty = 118;
            for tab in &st.tabs {
                if ty + 32 > h - 30 {
                    break;
                }
                let is_active = tab.id == st.active_tab_id;
                let is_sleep = tab.is_sleeping() && !is_active;
                let rect = RECT {
                    left: 8,
                    top: ty,
                    right: w - 8,
                    bottom: ty + 30,
                };
                if is_active {
                    let lifted = lerp_rgb(c1, (255, 255, 255), 0.10);
                    let ab = CreateSolidBrush(rgb(lifted.0, lifted.1, lifted.2));
                    let p = CreatePen(PS_SOLID, 1, rgb(lifted.0, lifted.1, lifted.2));
                    let op = SelectObject(mem_dc, p.into());
                    let ob = SelectObject(mem_dc, ab.into());
                    let _ = RoundRect(mem_dc, rect.left, rect.top, rect.right, rect.bottom, 8, 8);
                    SelectObject(mem_dc, ob);
                    SelectObject(mem_dc, op);
                    let _ = DeleteObject(p.into());
                    let _ = DeleteObject(ab.into());

                    // Left 2px accent indicator
                    let acc_br = CreateSolidBrush(rgb(accent_rgb.0, accent_rgb.1, accent_rgb.2));
                    FillRect(
                        mem_dc,
                        &RECT {
                            left: rect.left + 2,
                            top: rect.top + 6,
                            right: rect.left + 4,
                            bottom: rect.bottom - 6,
                        },
                        acc_br,
                    );
                    let _ = DeleteObject(acc_br.into());
                } else if is_sleep {
                    FillRect(mem_dc, &rect, br_tab_sleep);
                }

                let title_text = tab_display_text(
                    &st.appearance.tab_display_mode,
                    is_sleep,
                    &tab.url,
                    &tab.title,
                    26,
                );
                let tr = RECT {
                    left: rect.left + 12,
                    top: rect.top,
                    right: rect.right - 24,
                    bottom: rect.bottom,
                };
                SetTextColor(
                    mem_dc,
                    color(if is_active { COL_TEXT } else { COL_TEXT_DIM }),
                );
                draw_utf16_text(
                    mem_dc,
                    &title_text,
                    tr,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );

                let close_r = RECT {
                    left: rect.right - 22,
                    top: rect.top + 4,
                    right: rect.right - 4,
                    bottom: rect.bottom - 4,
                };
                SetTextColor(mem_dc, color(COL_TEXT_DIM));
                draw_utf16_text(mem_dc, "×", close_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                new_hits.push(HitRect {
                    rect: close_r,
                    action: HitAction::CloseTab(tab.id),
                });
                new_hits.push(HitRect {
                    rect,
                    action: HitAction::SelectTab(tab.id),
                });
                ty += 34;
            }

            // Vertical mode avatar switcher next to menu icon
            let avatar_r = RECT {
                left: w - 156,
                top: 8,
                right: w - 134,
                bottom: 30,
            };
            let prof_c = parse_hex_rgb(&st.active_profile.color).unwrap_or((200, 162, 109));
            let prof_letter = st
                .active_profile
                .name
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "P".to_string());
            draw_account_avatar(
                mem_dc,
                avatar_r,
                prof_c,
                &prof_letter,
                st.appearance.google_signed_in,
                st.font_small,
            );
            new_hits.push(HitRect {
                rect: avatar_r,
                action: HitAction::AccountAvatar,
            });

            // Inner edge separator
            let sep_x = if pos == "left" { w - 1 } else { 0 };
            let sep_br = CreateSolidBrush(color(COL_BORDER));
            FillRect(
                mem_dc,
                &RECT {
                    left: sep_x,
                    top: 0,
                    right: sep_x + 1,
                    bottom: h,
                },
                sep_br,
            );
            let _ = DeleteObject(sep_br.into());
        } else {
            // Horizontal mode: "top" or "bottom"
            let is_bottom = pos == "bottom";
            let tab_y0 = if is_bottom { NAV_BAR_H } else { 0 };
            let nav_y0 = if is_bottom { 0 } else { TAB_BAR_H };

            // Tabs with overflow arrow ('▾'), pinned tabs, group color bars, mute indicator & icon/text/both mode
            let tab_mode = st.appearance.tab_display_mode.as_str();
            let min_tab_w = if tab_mode == "icon" { 52 } else { 108 };
            let avail_w = (w - 118).max(120);
            let total_tabs = st.tabs.len();
            let max_fit = (avail_w / min_tab_w).max(1) as usize;
            let has_overflow = total_tabs > max_fit;

            // Keep active tab visible inside the visible slice when overflowing
            let (vis_start, vis_end) = if has_overflow {
                let act_idx = st
                    .tabs
                    .iter()
                    .position(|t| t.id == st.active_tab_id)
                    .unwrap_or(0);
                let mut start = act_idx.saturating_sub(max_fit.saturating_sub(1));
                if start + max_fit > total_tabs {
                    start = total_tabs.saturating_sub(max_fit);
                }
                (start, (start + max_fit).min(total_tabs))
            } else {
                (0, total_tabs)
            };

            let visible_tabs = &st.tabs[vis_start..vis_end];
            let vis_count = visible_tabs.len().max(1) as i32;
            let max_tab_w = if tab_mode == "icon" { 62 } else { 210 };
            let tab_w = ((avail_w / vis_count).clamp(min_tab_w, max_tab_w)).max(46);
            let mut tx = 6;
            for tab in visible_tabs {
                let is_active = tab.id == st.active_tab_id;
                let is_sleep = tab.is_sleeping() && !is_active;
                let this_w = if tab.is_pinned && tab_mode != "icon" {
                    tab_w.min(108)
                } else {
                    tab_w
                };
                let rect = RECT {
                    left: tx,
                    top: tab_y0 + 4,
                    right: tx + this_w - 4,
                    bottom: tab_y0 + TAB_BAR_H - 3,
                };
                if is_active {
                    let bar_rgb = tab
                        .group_color
                        .as_deref()
                        .and_then(parse_hex_rgb)
                        .unwrap_or(accent_rgb);
                    let is_aur = st.appearance.aurora_enabled;
                    let fill_rgb = if is_aur {
                        (0, 46, 36) // deep emerald #002E24
                    } else {
                        lerp_rgb(c1, (255, 255, 255), 0.12)
                    };
                    let border_rgb = if is_aur {
                        blend_rgb((0, 46, 36), bar_rgb, 0.58)
                    } else {
                        fill_rgb
                    };
                    let tab_rad = if is_aur { 10 } else { 8 };
                    let ab = CreateSolidBrush(rgb(fill_rgb.0, fill_rgb.1, fill_rgb.2));
                    let p = CreatePen(PS_SOLID, 1, rgb(border_rgb.0, border_rgb.1, border_rgb.2));
                    let op = SelectObject(mem_dc, p.into());
                    let ob = SelectObject(mem_dc, ab.into());
                    let _ = RoundRect(
                        mem_dc,
                        rect.left,
                        rect.top,
                        rect.right,
                        rect.bottom,
                        tab_rad,
                        tab_rad,
                    );
                    SelectObject(mem_dc, ob);
                    SelectObject(mem_dc, op);
                    let _ = DeleteObject(p.into());
                    let _ = DeleteObject(ab.into());

                    // Soft bottom glow line in Aurora mode; subtle accent bar otherwise
                    let acc_br = CreateSolidBrush(rgb(bar_rgb.0, bar_rgb.1, bar_rgb.2));
                    let acc_y = if is_aur {
                        rect.bottom - 2
                    } else if is_bottom {
                        rect.bottom - 2
                    } else {
                        rect.top
                    };
                    FillRect(
                        mem_dc,
                        &RECT {
                            left: rect.left + 8,
                            top: acc_y,
                            right: rect.right - 8,
                            bottom: acc_y + 2,
                        },
                        acc_br,
                    );
                    let _ = DeleteObject(acc_br.into());
                } else if is_sleep {
                    FillRect(mem_dc, &rect, br_tab_sleep);
                } else if let Some(gc) = tab.group_color.as_deref().and_then(parse_hex_rgb) {
                    // Thin colored group underline on inactive grouped tabs
                    let g_br = CreateSolidBrush(rgb(gc.0, gc.1, gc.2));
                    FillRect(
                        mem_dc,
                        &RECT {
                            left: rect.left + 8,
                            top: rect.bottom - 2,
                            right: rect.right - 8,
                            bottom: rect.bottom,
                        },
                        g_br,
                    );
                    let _ = DeleteObject(g_br.into());
                }

                // Draw site icon badge for "icon" and "both" modes
                let mut content_left = rect.left + 8;
                if tab_mode == "icon" || tab_mode == "both" {
                    let badge_c = host_badge_color(&tab.url);
                    let ic_x = if tab_mode == "icon" {
                        rect.left + ((rect.right - rect.left - 18) / 2 - 6).max(4)
                    } else {
                        rect.left + 7
                    };
                    let ic_y = rect.top + ((rect.bottom - rect.top - 16) / 2);
                    let ic_r = RECT {
                        left: ic_x,
                        top: ic_y,
                        right: ic_x + 16,
                        bottom: ic_y + 16,
                    };
                    let ib = CreateSolidBrush(rgb(badge_c.0, badge_c.1, badge_c.2));
                    let ip = CreatePen(PS_SOLID, 1, rgb(badge_c.0, badge_c.1, badge_c.2));
                    let ob = SelectObject(mem_dc, ib.into());
                    let op = SelectObject(mem_dc, ip.into());
                    let _ = RoundRect(mem_dc, ic_r.left, ic_r.top, ic_r.right, ic_r.bottom, 5, 5);
                    SelectObject(mem_dc, ob);
                    SelectObject(mem_dc, op);
                    let _ = DeleteObject(ip.into());
                    let _ = DeleteObject(ib.into());

                    let _ = SelectObject(mem_dc, st.font_small.into());
                    SetTextColor(mem_dc, rgb(18, 18, 16));
                    let icon_ch = tab_icon_char(&tab.url, &tab.title);
                    draw_utf16_text(mem_dc, &icon_ch, ic_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    content_left = ic_r.right + 6;
                }

                // Draw title text for "text" and "both" modes
                if tab_mode == "text" || tab_mode == "both" {
                    let mut prefix = String::new();
                    if tab.is_pinned {
                        prefix.push_str("📌 ");
                    }
                    if tab.is_muted {
                        prefix.push_str("🔇 ");
                    }
                    if is_sleep {
                        prefix.push_str("💤 ");
                    }
                    let label = format!("{}{}", prefix, truncate(&tab_clean_label(&tab.url, &tab.title), 26));
                    let _ = SelectObject(mem_dc, st.font_ui.into());
                    let tr = RECT {
                        left: content_left,
                        top: rect.top,
                        right: rect.right - 22,
                        bottom: rect.bottom,
                    };
                    SetTextColor(
                        mem_dc,
                        color(if is_active { COL_TEXT } else { COL_TEXT_DIM }),
                    );
                    draw_utf16_text(
                        mem_dc,
                        &label,
                        tr,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }

                let close_r = RECT {
                    left: rect.right - 20,
                    top: rect.top + 4,
                    right: rect.right - 3,
                    bottom: rect.bottom - 4,
                };
                SetTextColor(mem_dc, color(COL_TEXT_DIM));
                draw_utf16_text(mem_dc, "×", close_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                new_hits.push(HitRect {
                    rect: close_r,
                    action: HitAction::CloseTab(tab.id),
                });
                new_hits.push(HitRect {
                    rect,
                    action: HitAction::SelectTab(tab.id),
                });

                tx += this_w;
            }

            // '+' new tab button
            let plus_r = RECT {
                left: tx + 2,
                top: tab_y0 + 5,
                right: tx + 28,
                bottom: tab_y0 + TAB_BAR_H - 4,
            };
            SetTextColor(mem_dc, color(COL_TEXT));
            draw_utf16_text(mem_dc, "+", plus_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            new_hits.push(HitRect {
                rect: plus_r,
                action: HitAction::NewTab,
            });

            // Overflow arrow '▾' when there are more tabs than fit on the tab bar
            if has_overflow {
                let ov_r = RECT {
                    left: w - 66,
                    top: tab_y0 + 5,
                    right: w - 40,
                    bottom: tab_y0 + TAB_BAR_H - 4,
                };
                let ob_br = CreateSolidBrush(rgb(omni_rgb.0, omni_rgb.1, omni_rgb.2));
                let ob_pen = CreatePen(PS_SOLID, 1, rgb(omni_rgb.0, omni_rgb.1, omni_rgb.2));
                let op = SelectObject(mem_dc, ob_pen.into());
                let ob = SelectObject(mem_dc, ob_br.into());
                let _ = RoundRect(mem_dc, ov_r.left, ov_r.top, ov_r.right, ov_r.bottom, 6, 6);
                SelectObject(mem_dc, ob);
                SelectObject(mem_dc, op);
                let _ = DeleteObject(ob_pen.into());
                let _ = DeleteObject(ob_br.into());

                SetTextColor(mem_dc, color(COL_TEXT));
                draw_utf16_text(mem_dc, "▾", ov_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                new_hits.push(HitRect {
                    rect: ov_r,
                    action: HitAction::TabOverflow,
                });
            }

            // Navigation buttons (Back, Forward, Reload)
            let nav_btns = [
                (8, 36, "←", can_back, HitAction::Back),
                (40, 68, "→", can_fwd, HitAction::Forward),
                (72, 100, "↻", true, HitAction::Reload),
            ];
            for (l, r, label, enabled, action) in nav_btns {
                let br = RECT {
                    left: l,
                    top: nav_y0 + 6,
                    right: r,
                    bottom: nav_y0 + NAV_BAR_H - 6,
                };
                SetTextColor(mem_dc, color(if enabled { COL_TEXT } else { 0x00555555 }));
                draw_utf16_text(mem_dc, label, br, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                new_hits.push(HitRect { rect: br, action });
            }

            // Borderless tinted omnibox strip (or thin green border in Aurora mode)
            let is_aur = st.appearance.aurora_enabled;
            let omni_left = 100;
            let omni_right = (w - 166).max(omni_left + 128);
            let pill_r = RECT {
                left: omni_left,
                top: nav_y0 + 5,
                right: omni_right,
                bottom: nav_y0 + NAV_BAR_H - 5,
            };
            let omni_fill = if is_aur { (0, 22, 18) } else { omni_rgb };
            let omni_border = if st.omnibox_focused {
                accent_rgb
            } else if is_aur {
                blend_rgb((0, 22, 18), (0, 230, 176), 0.34)
            } else {
                omni_rgb
            };
            let br_pill = CreateSolidBrush(rgb(omni_fill.0, omni_fill.1, omni_fill.2));
            let pen_pill = CreatePen(
                PS_SOLID,
                1,
                rgb(omni_border.0, omni_border.1, omni_border.2),
            );
            let old_pen = SelectObject(mem_dc, pen_pill.into());
            let old_br = SelectObject(mem_dc, br_pill.into());
            let _ = RoundRect(
                mem_dc,
                pill_r.left,
                pill_r.top,
                pill_r.right,
                pill_r.bottom,
                9,
                9,
            );
            SelectObject(mem_dc, old_br);
            SelectObject(mem_dc, old_pen);
            let _ = DeleteObject(pen_pill.into());
            let _ = DeleteObject(br_pill.into());

            if !st.omnibox_focused {
                let _ = SelectObject(mem_dc, st.font_ui.into());
                SetTextColor(mem_dc, color(COL_TEXT));
                let domain = display_domain_for_url(&active_url);
                let text_r = RECT {
                    left: pill_r.left + 14,
                    top: pill_r.top,
                    right: pill_r.right - 14,
                    bottom: pill_r.bottom,
                };
                draw_utf16_text(
                    mem_dc,
                    &domain,
                    text_r,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                new_hits.push(HitRect {
                    rect: pill_r,
                    action: HitAction::FocusOmnibox,
                });
            }

            // Right toolbar buttons: Star, AdBlock shield+counter, Settings gear, Menu
            let star_r = RECT {
                left: w - 160,
                top: nav_y0 + 6,
                right: w - 130,
                bottom: nav_y0 + NAV_BAR_H - 6,
            };
            SetTextColor(mem_dc, color(if is_bm { COL_STAR_ON } else { COL_TEXT_DIM }));
            draw_utf16_text(
                mem_dc,
                if is_bm { "★" } else { "☆" },
                star_r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            new_hits.push(HitRect {
                rect: star_r,
                action: HitAction::BookmarkStar,
            });

            // Minimalist rounded ON/OFF pill switch for AdBlock (bright green dot + label)
            let shield_r = RECT {
                left: w - 126,
                top: nav_y0 + 8,
                right: w - 70,
                bottom: nav_y0 + NAV_BAR_H - 8,
            };
            let pill_bg = if is_aur { (0, 26, 21) } else { omni_rgb };
            let pill_bd = if ab_on {
                blend_rgb(pill_bg, (0, 230, 176), 0.35)
            } else {
                blend_rgb(pill_bg, (196, 102, 102), 0.35)
            };
            let sb = CreateSolidBrush(rgb(pill_bg.0, pill_bg.1, pill_bg.2));
            let sp = CreatePen(PS_SOLID, 1, rgb(pill_bd.0, pill_bd.1, pill_bd.2));
            let ob = SelectObject(mem_dc, sb.into());
            let op = SelectObject(mem_dc, sp.into());
            let _ = RoundRect(
                mem_dc,
                shield_r.left,
                shield_r.top,
                shield_r.right,
                shield_r.bottom,
                8,
                8,
            );
            SelectObject(mem_dc, ob);
            SelectObject(mem_dc, op);
            let _ = DeleteObject(sp.into());
            let _ = DeleteObject(sb.into());

            // Status dot on the left
            let dot_c = if ab_on {
                rgb(0, 230, 176)
            } else {
                rgb(210, 90, 90)
            };
            let db = CreateSolidBrush(dot_c);
            let dp = CreatePen(PS_SOLID, 1, dot_c);
            let dob = SelectObject(mem_dc, db.into());
            let dop = SelectObject(mem_dc, dp.into());
            let dy = (shield_r.top + shield_r.bottom) / 2;
            let _ = Ellipse(mem_dc, shield_r.left + 8, dy - 3, shield_r.left + 14, dy + 3);
            SelectObject(mem_dc, dob);
            SelectObject(mem_dc, dop);
            let _ = DeleteObject(dp.into());
            let _ = DeleteObject(db.into());

            let _ = SelectObject(mem_dc, st.font_small.into());
            SetTextColor(mem_dc, color(COL_TEXT));
            let shield_label = if blocked_count > 0 {
                format!("{}", blocked_count)
            } else if ab_on {
                "ON".to_string()
            } else {
                "OFF".to_string()
            };
            let lbl_r = RECT {
                left: shield_r.left + 18,
                top: shield_r.top,
                right: shield_r.right - 4,
                bottom: shield_r.bottom,
            };
            draw_utf16_text(
                mem_dc,
                &shield_label,
                lbl_r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            new_hits.push(HitRect {
                rect: shield_r,
                action: HitAction::AdblockShield,
            });

            let _ = SelectObject(mem_dc, st.font_ui.into());
            let gear_r = RECT {
                left: w - 66,
                top: nav_y0 + 6,
                right: w - 36,
                bottom: nav_y0 + NAV_BAR_H - 6,
            };
            SetTextColor(mem_dc, color(COL_TEXT_DIM));
            draw_utf16_text(mem_dc, "⚙", gear_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            new_hits.push(HitRect {
                rect: gear_r,
                action: HitAction::Settings,
            });

            let _ = SelectObject(mem_dc, st.font_bold.into());
            let menu_r = RECT {
                left: w - 34,
                top: nav_y0 + 6,
                right: w - 6,
                bottom: nav_y0 + NAV_BAR_H - 6,
            };
            SetTextColor(mem_dc, color(COL_TEXT));
            draw_utf16_text(mem_dc, "≡", menu_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            new_hits.push(HitRect {
                rect: menu_r,
                action: HitAction::Menu,
            });

            // Top-right Account Avatar Switcher (Google-style circular avatar)
            let avatar_r = RECT {
                left: w - 34,
                top: tab_y0 + 5,
                right: w - 10,
                bottom: tab_y0 + 29,
            };
            let prof_c = parse_hex_rgb(&st.active_profile.color).unwrap_or((200, 162, 109));
            let prof_letter = st
                .active_profile
                .name
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "P".to_string());
            draw_account_avatar(
                mem_dc,
                avatar_r,
                prof_c,
                &prof_letter,
                st.appearance.google_signed_in,
                st.font_small,
            );
            new_hits.push(HitRect {
                rect: avatar_r,
                action: HitAction::AccountAvatar,
            });

            // Bookmarks Bar (when enabled in horizontal mode)
            if st.appearance.bookmarks_bar_enabled {
                let bm_y0 = if is_bottom { NAV_BAR_H + TAB_BAR_H } else { CHROME_H };
                let bms = st
                    .storage
                    .list_bookmarks(st.active_profile.id)
                    .unwrap_or_default();
                let bm_mode = st.appearance.bookmarks_display_mode.as_str();
                let mut bx = 10;
                let mut seen_hosts = std::collections::HashSet::new();
                for bm in bms.iter() {
                    let lower = bm.url.trim().to_ascii_lowercase();
                    if lower.starts_with("rustyx://")
                        || lower.starts_with("about:")
                        || lower.starts_with("data:")
                    {
                        continue;
                    }
                    let host = extract_host(&bm.url).to_ascii_lowercase();
                    let host_key = if host.is_empty() { lower.clone() } else { host };
                    if !seen_hosts.insert(host_key) {
                        continue;
                    }
                    let clean_title = tab_clean_label(&bm.url, &bm.title);
                    let short_label = truncate(&clean_title, 16);
                    let badge_c = host_badge_color(&bm.url);
                    let letter = clean_title
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_else(|| "•".to_string());

                    let item_w = match bm_mode {
                        "icon" => 26,
                        "text" => (short_label.chars().count() as i32 * 7 + 14).clamp(44, 140),
                        _ => (short_label.chars().count() as i32 * 7 + 34).clamp(58, 158),
                    };
                    if bx + item_w > w - 10 {
                        break;
                    }
                    let br = RECT {
                        left: bx,
                        top: bm_y0 + 2,
                        right: bx + item_w,
                        bottom: bm_y0 + BM_BAR_H - 2,
                    };

                    if bm_mode == "icon" || bm_mode == "both" {
                        let ic_x = if bm_mode == "icon" { bx + 4 } else { bx + 4 };
                        let ic_y = bm_y0 + 5;
                        let ic_r = RECT {
                            left: ic_x,
                            top: ic_y,
                            right: ic_x + 16,
                            bottom: ic_y + 16,
                        };
                        let ib = CreateSolidBrush(rgb(badge_c.0, badge_c.1, badge_c.2));
                        let ip = CreatePen(PS_SOLID, 1, rgb(badge_c.0, badge_c.1, badge_c.2));
                        let ob = SelectObject(mem_dc, ib.into());
                        let op = SelectObject(mem_dc, ip.into());
                        let _ = RoundRect(mem_dc, ic_r.left, ic_r.top, ic_r.right, ic_r.bottom, 5, 5);
                        SelectObject(mem_dc, ob);
                        SelectObject(mem_dc, op);
                        let _ = DeleteObject(ip.into());
                        let _ = DeleteObject(ib.into());

                        let _ = SelectObject(mem_dc, st.font_small.into());
                        SetTextColor(mem_dc, rgb(18, 18, 16));
                        draw_utf16_text(mem_dc, &letter, ic_r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    }

                    if bm_mode == "text" || bm_mode == "both" {
                        let text_left = if bm_mode == "both" { bx + 25 } else { bx + 6 };
                        let tr = RECT {
                            left: text_left,
                            top: br.top,
                            right: br.right - 4,
                            bottom: br.bottom,
                        };
                        let _ = SelectObject(mem_dc, st.font_small.into());
                        SetTextColor(mem_dc, color(COL_TEXT_DIM));
                        draw_utf16_text(
                            mem_dc,
                            &short_label,
                            tr,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    }

                    new_hits.push(HitRect {
                        rect: br,
                        action: HitAction::OpenBookmark(bm.url.clone()),
                    });
                    bx += item_w + 4;
                }
            }

            // Separator line against webview
            let sep_y = if is_bottom { 0 } else { h - 1 };
            let sep_br = CreateSolidBrush(color(COL_BORDER));
            FillRect(
                mem_dc,
                &RECT {
                    left: 0,
                    top: sep_y,
                    right: w,
                    bottom: sep_y + 1,
                },
                sep_br,
            );
            let _ = DeleteObject(sep_br.into());
        }

        // Offset hit rects to window client coordinates
        for hr in &mut new_hits {
            hr.rect.left += chrome_r.left;
            hr.rect.right += chrome_r.left;
            hr.rect.top += chrome_r.top;
            hr.rect.bottom += chrome_r.top;
        }

        let _ = BitBlt(
            hdc,
            chrome_r.left,
            chrome_r.top,
            w,
            h,
            Some(mem_dc),
            0,
            0,
            SRCCOPY,
        );

        // Cleanup GDI objects
        SelectObject(mem_dc, old_font);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(br_tab_sleep.into());
        let _ = DeleteObject(br_nav.into());
        let _ = DeleteObject(br_bg.into());
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem_dc);

        drop(st);
        state_rc.borrow_mut().hit_rects = new_hits;
        let _ = EndPaint(hwnd, &ps);
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

unsafe extern "system" fn omnibox_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_KEYDOWN {
        let vk = wparam.0 as u32;
        if vk == 0x0D {
            // Enter -> navigate and return to Centered Domain view
            let mut buf = [0u16; 4096];
            let len = GetWindowTextW(hwnd, &mut buf);
            let input = String::from_utf16_lossy(&buf[..len as usize]);
            if let Some(rc) = with_app(Rc::clone) {
                unfocus_omnibox(&rc);
                navigate_active_tab(&rc, &input);
                if let Some(tab) = rc.borrow().active_tab() {
                    tab.focus();
                }
            }
            return LRESULT(0);
        }
        if vk == 0x1B {
            // Escape -> cancel editing, restore URL and unfocus
            if let Some(rc) = with_app(Rc::clone) {
                sync_omnibox_text_rc(&rc);
                unfocus_omnibox(&rc);
                if let Some(tab) = rc.borrow().active_tab() {
                    tab.focus();
                }
            }
            return LRESULT(0);
        }
        if let Some(rc) = with_app(Rc::clone) {
            if handle_shortcuts(&rc, vk) {
                return LRESULT(0);
            }
        }
    } else if msg == WM_KILLFOCUS {
        if let Some(rc) = with_app(Rc::clone) {
            unfocus_omnibox(&rc);
        }
    } else if msg == WM_CHAR && (wparam.0 == 0x0D || wparam.0 == 0x0A) {
        // Suppress Windows beep on Enter inside single-line EDIT
        return LRESULT(0);
    }

    let old_proc = OLD_OMNIBOX_PROC.with(|c| c.get());
    if old_proc.is_some() {
        return CallWindowProcW(old_proc, hwnd, msg, wparam, lparam);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SIZE => {
            if let Some(rc) = with_app(Rc::clone) {
                layout_controls_rc(&rc);
                let mut st = rc.borrow_mut();
                if let Some(tm) = &mut st.toast {
                    tm.reposition();
                }
                st.repaint_chrome();
            }
            LRESULT(0)
        }
        0x0003 /* WM_MOVE */ => {
            if let Some(rc) = with_app(Rc::clone) {
                if let Ok(mut st) = rc.try_borrow_mut() {
                    if let Some(tm) = &mut st.toast {
                        tm.reposition();
                    }
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            if let Some(rc) = with_app(Rc::clone) {
                paint_chrome(&rc, hwnd);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CTLCOLOREDIT => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            let omni_c = with_app(|rc| omnibox_tint_rgb(&rc.borrow().appearance))
                .unwrap_or((26, 26, 24));
            let col_ref = rgb(omni_c.0, omni_c.1, omni_c.2);
            SetTextColor(hdc, color(COL_TEXT));
            windows::Win32::Graphics::Gdi::SetBkColor(hdc, col_ref);
            thread_local! {
                static OMNI_BRUSH: std::cell::Cell<(u32, HBRUSH)> = const { std::cell::Cell::new((0, HBRUSH(std::ptr::null_mut()))) };
            }
            let br = OMNI_BRUSH.with(|c| {
                let (prev_col, prev_br) = c.get();
                if prev_br.0.is_null() || prev_col != col_ref.0 {
                    if !prev_br.0.is_null() {
                        let _ = DeleteObject(prev_br.into());
                    }
                    let new_br = CreateSolidBrush(col_ref);
                    c.set((col_ref.0, new_br));
                    new_br
                } else {
                    prev_br
                }
            });
            LRESULT(br.0 as isize)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let hit = with_app(|rc| {
                let st = rc.borrow();
                st.hit_rects
                    .iter()
                    .find(|h| x >= h.rect.left && x <= h.rect.right && y >= h.rect.top && y <= h.rect.bottom)
                    .map(|h| h.action.clone())
            })
            .flatten();

            if let (Some(rc), Some(action)) = (with_app(Rc::clone), hit) {
                match action {
                    HitAction::SelectTab(id) => select_tab(&rc, id),
                    HitAction::CloseTab(id) => close_tab(&rc, id),
                    HitAction::NewTab => open_new_tab(&rc, HOME_URL, true),
                    HitAction::Back => {
                        if let Some(tab) = rc.borrow().active_tab() {
                            tab.go_back();
                        }
                    }
                    HitAction::Forward => {
                        if let Some(tab) = rc.borrow().active_tab() {
                            tab.go_forward();
                        }
                    }
                    HitAction::Reload => reload_active_tab_rc(&rc),
                    HitAction::BookmarkStar => toggle_bookmark_active(&rc),
                    HitAction::AdblockShield => toggle_adblock_for_current_site(&rc),
                    HitAction::Settings => open_settings_tab(&rc),
                    HitAction::FocusOmnibox => focus_omnibox(&rc),
                    HitAction::OpenBookmark(url) => navigate_active_tab(&rc, &url),
                    HitAction::AccountAvatar => show_account_menu(&rc, hwnd, x, y),
                    HitAction::TabOverflow => show_tab_overflow_menu(&rc, hwnd, x, y),
                    HitAction::Menu => show_main_menu(&rc, hwnd, x, y),
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let tab_hit = with_app(|rc| {
                let st = rc.borrow();
                st.hit_rects.iter().find_map(|h| {
                    if x >= h.rect.left && x <= h.rect.right && y >= h.rect.top && y <= h.rect.bottom {
                        if let HitAction::SelectTab(id) = h.action {
                            return Some(id);
                        }
                    }
                    None
                })
            })
            .flatten();
            if let (Some(rc), Some(tid)) = (with_app(Rc::clone), tab_hit) {
                show_tab_context_menu(&rc, hwnd, tid, x, y);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = wparam.0 & 0xFFFF;
            if let Some(rc) = with_app(Rc::clone) {
                handle_command(&rc, cmd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if let Some(rc) = with_app(Rc::clone) {
                if handle_shortcuts(&rc, wparam.0 as u32) {
                    return LRESULT(0);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_TIMER => {
            if wparam.0 == SLEEP_TIMER_ID {
                if let Some(rc) = with_app(Rc::clone) {
                    rc.borrow_mut().sleep_inactive_tabs(false);
                }
            } else if wparam.0 == ANIM_TIMER_ID {
                if let Some(rc) = with_app(Rc::clone) {
                    let mut st = rc.borrow_mut();
                    let appearance = st.appearance.clone();
                    st.particles.step(ANIM_INTERVAL_MS as f32 / 1000.0, &appearance);
                    st.repaint_chrome();
                }
            } else if wparam.0 == toast::TOAST_TIMER_ID {
                if let Some(rc) = with_app(Rc::clone) {
                    let mut st = rc.borrow_mut();
                    let appearance = st.appearance.clone();
                    if let Some(tm) = &mut st.toast {
                        tm.tick(&appearance);
                    }
                }
            }
            LRESULT(0)
        }
        msg if msg == WM_APP + 2 => {
            if let Some(rc) = with_app(Rc::clone) {
                let _ = handle_shortcuts(&rc, wparam.0 as u32);
            }
            LRESULT(0)
        }
        msg if msg == WM_APP + 1 => {
            if let Some(rc) = with_app(Rc::clone) {
                let ok = wparam.0 != 0;
                let mut st = rc.borrow_mut();
                if ok {
                    let count = st.adblock.reload_from_disk();
                    logger::log_info(&format!("Filter lists updated: {} rules loaded", count));
                    st.show_toast(format!("Фильтры обновлены: {} правил", count));
                } else {
                    logger::log_error("Failed to update filter lists (curl download failed)");
                    st.show_toast("Не удалось обновить фильтры");
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Some(rc) = with_app(Rc::clone) {
                rc.borrow().save_session();
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn create_ui_font(size: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            FONT_CHARSET(DEFAULT_CHARSET.0),
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(CLEARTYPE_QUALITY.0),
            0,
            w!("Segoe UI"),
        )
    }
}

fn main() {
    let startup_start = Instant::now();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        // Initialize log file right next to the executable (or in Documents\Rustyx)
        let log_path = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("rustyx_log.txt")))
            .unwrap_or_else(|| std::path::PathBuf::from("rustyx_log.txt"));
        // If running from target\release\, also prefer writing to project root Rustyx\rustyx_log.txt
        let log_path = if log_path.to_string_lossy().contains("target\\release") {
            let root = std::path::PathBuf::from(r"C:\Users\SWW\Documents\Rustyx\rustyx_log.txt");
            if root.parent().map(|p| p.exists()).unwrap_or(false) {
                root
            } else {
                log_path
            }
        } else {
            log_path
        };
        logger::init_logger(log_path);

        let storage = Storage::open().expect("Failed to open SQLite storage");
        logger::log_info(&format!("Storage opened at {}", storage.base_dir.display()));
        let whitelist = storage.list_whitelisted_domains().unwrap_or_default();
        let adblock = AdblockEngine::new(storage.filters_dir(), whitelist);
        logger::log_info(&format!("AdBlock loaded with {} rules", adblock.rule_count()));

        let profiles = storage.list_profiles().expect("Failed to load profiles");
        // Parse optional `--profile <id>` CLI argument so switching accounts opens a separate window
        let args: Vec<String> = std::env::args().collect();
        let cli_profile_id = args
            .windows(2)
            .find(|w| w[0] == "--profile")
            .and_then(|w| w[1].parse::<i64>().ok());
        let last_profile_id = cli_profile_id.or_else(|| {
            storage
                .get_setting("last_profile_id")
                .and_then(|s| s.parse::<i64>().ok())
        });
        let active_profile = profiles
            .iter()
            .find(|p| Some(p.id) == last_profile_id)
            .cloned()
            .unwrap_or_else(|| profiles[0].clone());

        let hinstance: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        let class_name = w!("RustyxBrowserWindow");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: CreateSolidBrush(color(COL_BG)),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("Rustyx"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1280,
            820,
            None,
            None,
            Some(hinstance),
            None,
        )
        .expect("Failed to create window");

        // Enable Windows 10/11 dark title bar
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );

        let font_ui = create_ui_font(-14, FW_NORMAL.0 as i32);
        let font_small = create_ui_font(-12, FW_MEDIUM.0 as i32);
        let font_bold = create_ui_font(-17, FW_SEMIBOLD.0 as i32);

        // Minimalist native omnibox EDIT control (shown when focused; centered domain pill shown otherwise)
        let omnibox = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WINDOW_STYLE((ES_AUTOHSCROLL | ES_LEFT) as u32),
            104,
            TAB_BAR_H + 8,
            900,
            24,
            Some(hwnd),
            Some(HMENU(ID_OMNIBOX as *mut _)),
            Some(hinstance),
            None,
        )
        .expect("Failed to create omnibox");

        let _ = SendMessageW(omnibox, WM_SETFONT, Some(WPARAM(font_ui.0 as usize)), Some(LPARAM(1)));
        let _ = SendMessageW(
            omnibox,
            EM_SETMARGINS,
            Some(WPARAM(EC_LEFTMARGIN | EC_RIGHTMARGIN)),
            Some(LPARAM((6 | (6 << 16)) as isize)),
        );

        let prev_proc_raw = SetWindowLongPtrW(
            omnibox,
            GWLP_WNDPROC,
            omnibox_subclass_proc as *const () as isize,
        );
        if prev_proc_raw != 0 {
            let p = std::mem::transmute::<isize, WNDPROC>(prev_proc_raw);
            OLD_OMNIBOX_PROC.with(|c| c.set(p));
        }

        // Load saved appearance settings (gradient, stars, snow, accent)
        let appearance = storage
            .get_setting("appearance_json")
            .map(|j| AppearanceSettings::from_json(&j))
            .unwrap_or_default();
        let particles = ChromeParticles::new(appearance.stars_count, appearance.snow_count);

        // Load saved tabs lazily (only active tab boots WebView2 on startup)
        let saved_tabs = storage.load_session(active_profile.id).unwrap_or_default();
        let mut tabs = Vec::new();
        let mut next_tab_id = 1u64;
        let mut active_tab_id = 0u64;
        if saved_tabs.is_empty() {
            tabs.push(BrowserTab::new(
                next_tab_id,
                HOME_URL.to_string(),
                "Новая вкладка".to_string(),
            ));
            active_tab_id = next_tab_id;
            next_tab_id += 1;
        } else {
            for item in saved_tabs {
                let id = next_tab_id;
                next_tab_id += 1;
                let mut tab = BrowserTab::new(id, item.url, item.title);
                tab.is_pinned = item.is_pinned;
                tab.group_name = item.group_name;
                tab.group_color = item.group_color;
                tabs.push(tab);
                if item.is_active {
                    active_tab_id = id;
                }
            }
            tabs.sort_by_key(|t| !t.is_pinned);
            if active_tab_id == 0 {
                active_tab_id = tabs[0].id;
            }
        }

        let state_rc = Rc::new(RefCell::new(AppState {
            hwnd,
            omnibox,
            omnibox_focused: false,
            font_ui,
            font_small,
            font_bold,
            storage,
            adblock: Rc::clone(&adblock),
            appearance,
            particles,
            anim_timer_active: false,
            profiles,
            active_profile: active_profile.clone(),
            env: None,
            tabs,
            active_tab_id,
            split_tab_id: None,
            split_ratio: 0.5,
            next_tab_id,
            startup_ms: startup_start.elapsed().as_millis() as u64,
            hit_rects: Vec::new(),
            menu_bookmarks: Vec::new(),
            menu_history: Vec::new(),
            menu_profiles: Vec::new(),
            menu_tab_ids: Vec::new(),
            ctx_tab_id: None,
            toast: Some(toast::ToastManager::new(hwnd, hinstance)),
        }));

        APP.with(|cell| {
            *cell.borrow_mut() = Some(Rc::clone(&state_rc));
        });

        layout_controls_rc(&state_rc);
        sync_omnibox_text_rc(&state_rc);
        state_rc.borrow_mut().sync_anim_timer();
        let _ = ShowWindow(hwnd, SW_SHOW);
        let ready_ms = startup_start.elapsed().as_millis() as u64;
        state_rc.borrow_mut().startup_ms = ready_ms;
        logger::log_info(&format!("Startup window ready in {} ms", ready_ms));

        // Start automatic tab sleeping timer
        let _ = SetTimer(Some(hwnd), SLEEP_TIMER_ID, SLEEP_CHECK_INTERVAL_MS, None);

        // Automatically download EasyList / EasyPrivacy / Peter Lowe on first launch
        if adblock.needs_initial_download() {
            state_rc
                .borrow_mut()
                .show_toast("Загрузка фильтров EasyList...");
            let hwnd_raw = hwnd.0 as isize;
            adblock.spawn_filter_download(move |ok| {
                let _ = PostMessageW(
                    Some(HWND(hwnd_raw as *mut _)),
                    WM_APP + 1,
                    WPARAM(if ok { 1 } else { 0 }),
                    LPARAM(0),
                );
            });
        }

        // Create WebView2 environment for active profile and lazily load only active tab
        let profile_dir = state_rc
            .borrow()
            .storage
            .profile_data_dir(&active_profile.folder_name);
        let rc_env = Rc::clone(&state_rc);
        create_environment(&profile_dir, move |env_opt| {
            let Some(env) = env_opt else {
                logger::log_error("Failed to initialize WebView2 environment on startup");
                rc_env
                    .borrow_mut()
                    .show_toast("WebView2 Runtime не найден");
                return;
            };
            logger::log_info("WebView2 environment created successfully");
            let active_id = {
                let mut st = rc_env.borrow_mut();
                st.env = Some(env);
                st.active_tab_id
            };
            ensure_tab_loaded(&rc_env, active_id);
        });

        // Message loop
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            // Handle global shortcuts for native windows too
            if msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN {
                if handle_shortcuts(&state_rc, msg.wParam.0 as u32) {
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        CoUninitialize();
    }
}
