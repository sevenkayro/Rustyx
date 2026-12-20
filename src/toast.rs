use crate::theme::{lerp_rgb, parse_hex_rgb, AppearanceSettings};
use std::collections::VecDeque;
use std::time::Instant;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, GetDC, GetTextExtentPoint32W, ReleaseDC, SelectObject, SetBkColor, SetBkMode,
    SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, BLENDFUNCTION, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_LEFT, DT_SINGLELINE, DT_VCENTER,
    FONT_CHARSET, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FONT_QUALITY, FW_NORMAL, HBITMAP,
    HDC, HFONT, OPAQUE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, KillTimer, RegisterClassExW, SetTimer,
    ShowWindow, UpdateLayeredWindow, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows_core::w;

pub const TOAST_TIMER_ID: usize = 3;
const TOAST_TICK_MS: u32 = 16; // ~60 FPS smooth fade
const MAX_QUEUE_LEN: usize = 4;

#[derive(Clone)]
struct ToastStyle {
    bg: (u8, u8, u8),
    bg_opacity: f32,
    neon_enabled: bool,
    neon1: (u8, u8, u8),
    neon2: (u8, u8, u8),
    radius: f32,
    duration_ms: f32,
    fade_in_ms: f32,
    fade_out_ms: f32,
    position: String,
}

impl ToastStyle {
    fn from_settings(s: &AppearanceSettings) -> Self {
        Self {
            bg: parse_hex_rgb(&s.toast_bg_color).unwrap_or((8, 11, 18)),
            bg_opacity: s.toast_opacity.clamp(0.35, 1.0),
            neon_enabled: s.toast_neon_enabled,
            neon1: parse_hex_rgb(&s.toast_neon_color1).unwrap_or((0, 229, 255)),
            neon2: parse_hex_rgb(&s.toast_neon_color2).unwrap_or((0, 255, 133)),
            radius: s.toast_radius as f32,
            duration_ms: s.toast_duration_ms.clamp(800, 10000) as f32,
            fade_in_ms: s.toast_fade_in_ms.clamp(60, 1000) as f32,
            fade_out_ms: s.toast_fade_out_ms.clamp(80, 1200) as f32,
            position: s.toast_position.clone(),
        }
    }
}

pub struct ToastManager {
    parent_hwnd: HWND,
    toast_hwnd: HWND,
    font: HFONT,
    queue: VecDeque<String>,
    current_msg: Option<String>,
    current_style: Option<ToastStyle>,
    started_at: Option<Instant>,
    width: i32,
    height: i32,
    mem_dc: HDC,
    dib: HBITMAP,
    timer_running: bool,
}

unsafe extern "system" fn toast_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

impl ToastManager {
    pub fn new(parent_hwnd: HWND, hinstance: HINSTANCE) -> Self {
        unsafe {
            let class_name = w!("RustyxToastOverlay");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(toast_wnd_proc),
                hInstance: hinstance,
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);

            let toast_hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                class_name,
                w!(""),
                WS_POPUP,
                0,
                0,
                1,
                1,
                Some(parent_hwnd),
                None,
                Some(hinstance),
                None,
            )
            .unwrap_or_default();

            let font = CreateFontW(
                -13,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                FONT_CHARSET(DEFAULT_CHARSET.0),
                FONT_OUTPUT_PRECISION(0),
                FONT_CLIP_PRECISION(0),
                FONT_QUALITY(ANTIALIASED_QUALITY.0),
                0,
                w!("Segoe UI"),
            );

            Self {
                parent_hwnd,
                toast_hwnd,
                font,
                queue: VecDeque::new(),
                current_msg: None,
                current_style: None,
                started_at: None,
                width: 0,
                height: 0,
                mem_dc: HDC::default(),
                dib: HBITMAP::default(),
                timer_running: false,
            }
        }
    }

    pub fn push(&mut self, msg: String, settings: &AppearanceSettings) {
        if !settings.toast_enabled {
            return;
        }
        let clean = msg.trim().to_string();
        if clean.is_empty() {
            return;
        }

        // Coalesce identical active message: refresh hold timer instead of duplicating
        if self.current_msg.as_deref() == Some(clean.as_str()) {
            if let (Some(started), Some(style)) = (&mut self.started_at, &self.current_style) {
                let fade_in = style.fade_in_ms / 1000.0;
                let elapsed = started.elapsed().as_secs_f32();
                if elapsed > fade_in {
                    *started = Instant::now() - std::time::Duration::from_secs_f32(fade_in);
                }
            }
            return;
        }

        // Coalesce identical queued messages
        if self.queue.iter().any(|q| q == &clean) {
            return;
        }

        if self.current_msg.is_none() {
            self.start_toast(clean, ToastStyle::from_settings(settings));
        } else {
            if self.queue.len() >= MAX_QUEUE_LEN {
                self.queue.pop_front();
            }
            self.queue.push_back(clean);
        }
    }

    pub fn tick(&mut self, settings: &AppearanceSettings) {
        let (Some(started), Some(style)) = (self.started_at, self.current_style.clone()) else {
            self.stop_timer();
            return;
        };

        let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
        let total_ms = style.fade_in_ms + style.duration_ms + style.fade_out_ms;

        if elapsed_ms >= total_ms {
            self.hide_current();
            if let Some(next_msg) = self.queue.pop_front() {
                if settings.toast_enabled {
                    self.start_toast(next_msg, ToastStyle::from_settings(settings));
                } else {
                    self.queue.clear();
                    self.stop_timer();
                }
            } else {
                self.stop_timer();
            }
            return;
        }

        let fade_alpha = if elapsed_ms < style.fade_in_ms {
            // Ease-out cubic fade-in (180ms default)
            let t = (elapsed_ms / style.fade_in_ms).clamp(0.0, 1.0);
            1.0 - (1.0 - t).powi(3)
        } else if elapsed_ms < style.fade_in_ms + style.duration_ms {
            1.0
        } else {
            // Smooth ease-in-out fade-out
            let t = ((elapsed_ms - style.fade_in_ms - style.duration_ms) / style.fade_out_ms)
                .clamp(0.0, 1.0);
            1.0 - t * t * (3.0 - 2.0 * t)
        };

        self.present(fade_alpha, &style);
    }

    pub fn reposition(&mut self) {
        if let (Some(_), Some(style)) = (&self.current_msg, &self.current_style.clone()) {
            self.present(1.0, style);
        }
    }

    fn start_toast(&mut self, msg: String, style: ToastStyle) {
        self.release_surface();
        self.build_surface(&msg, &style);
        self.current_msg = Some(msg);
        self.current_style = Some(style.clone());
        self.started_at = Some(Instant::now());
        self.present(0.0, &style);
        unsafe {
            let _ = ShowWindow(self.toast_hwnd, SW_SHOWNOACTIVATE);
            if !self.timer_running {
                let _ = SetTimer(Some(self.parent_hwnd), TOAST_TIMER_ID, TOAST_TICK_MS, None);
                self.timer_running = true;
            }
        }
    }

    fn hide_current(&mut self) {
        self.current_msg = None;
        self.current_style = None;
        self.started_at = None;
        unsafe {
            let _ = ShowWindow(self.toast_hwnd, SW_HIDE);
        }
        self.release_surface();
    }

    fn stop_timer(&mut self) {
        if self.timer_running {
            unsafe {
                let _ = KillTimer(Some(self.parent_hwnd), TOAST_TIMER_ID);
            }
            self.timer_running = false;
        }
    }

    fn release_surface(&mut self) {
        unsafe {
            if !self.dib.0.is_null() {
                let _ = DeleteObject(self.dib.into());
                self.dib = HBITMAP::default();
            }
            if !self.mem_dc.0.is_null() {
                let _ = DeleteDC(self.mem_dc);
                self.mem_dc = HDC::default();
            }
        }
    }

    fn build_surface(&mut self, text: &str, style: &ToastStyle) {
        unsafe {
            let screen_dc = GetDC(Some(self.toast_hwnd));
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            let old_font = SelectObject(mem_dc, self.font.into());

            let mut wide: Vec<u16> = text.encode_utf16().collect();
            let mut text_sz = SIZE::default();
            let _ = GetTextExtentPoint32W(mem_dc, &wide, &mut text_sz);

            let pad_x = 18;
            let pad_y = 11;
            let glow_pad = 4; // subtle glow margin around card
            let card_w = (text_sz.cx + pad_x * 2).clamp(150, 420);
            let card_h = (text_sz.cy + pad_y * 2).clamp(36, 46);
            let w = card_w + glow_pad * 2;
            let h = card_h + glow_pad * 2;

            // Main 32-bit BGRA DIB section (top-down: negative height)
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(screen_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                .unwrap_or_default();
            let old_bmp = SelectObject(mem_dc, dib.into());

            // Text mask DIB (white text on pure black background)
            let text_dc = CreateCompatibleDC(Some(screen_dc));
            let old_t_font = SelectObject(text_dc, self.font.into());
            let mut t_bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let t_dib =
                CreateDIBSection(Some(screen_dc), &bmi, DIB_RGB_COLORS, &mut t_bits, None, 0)
                    .unwrap_or_default();
            let old_t_bmp = SelectObject(text_dc, t_dib.into());

            let _ = SetBkMode(text_dc, OPAQUE);
            let _ = SetBkColor(text_dc, COLORREF(0x00000000));
            let _ = SetTextColor(text_dc, COLORREF(0x00FFFFFF));
            let mut tr = RECT {
                left: glow_pad + pad_x,
                top: glow_pad,
                right: glow_pad + card_w - pad_x,
                bottom: glow_pad + card_h,
            };
            let _ = DrawTextW(
                text_dc,
                &mut wide,
                &mut tr,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            // Rasterize card + subtle border + neon bottom gradient line + text into premultiplied BGRA
            if !bits.is_null() && !t_bits.is_null() {
                let px_count = (w * h) as usize;
                let dst = std::slice::from_raw_parts_mut(bits as *mut u8, px_count * 4);
                let txt = std::slice::from_raw_parts(t_bits as *const u8, px_count * 4);

                let half_w = card_w as f32 * 0.5;
                let half_h = card_h as f32 * 0.5;
                let cx = w as f32 * 0.5;
                let cy = h as f32 * 0.5;
                let rad = style.radius.min(half_h - 1.0).max(0.0);
                let card_bottom = (glow_pad + card_h) as f32;

                for y in 0..h {
                    for x in 0..w {
                        let px = x as f32 + 0.5;
                        let py = y as f32 + 0.5;
                        let dx = (px - cx).abs() - (half_w - rad);
                        let dy = (py - cy).abs() - (half_h - rad);
                        let ox = dx.max(0.0);
                        let oy = dy.max(0.0);
                        let outside = (ox * ox + oy * oy).sqrt();
                        let inside = dx.max(dy).min(0.0);
                        let dist = outside + inside - rad; // < 0 inside, > 0 outside

                        // Anti-aliased coverage for card body
                        let body_cov = (0.5 - dist).clamp(0.0, 1.0);
                        let grad_t = ((px - glow_pad as f32) / card_w.max(1) as f32).clamp(0.0, 1.0);
                        let neon_rgb = lerp_rgb(style.neon1, style.neon2, grad_t);

                        let mut r = 0.0f32;
                        let mut g = 0.0f32;
                        let mut b = 0.0f32;
                        let mut a = 0.0f32;

                        // Soft outer neon halo under the bottom edge
                        if style.neon_enabled && dist > -0.5 && dist < 4.5 && py >= cy - 2.0 {
                            let bottom_weight = ((py - (card_bottom - 14.0)) / 14.0).clamp(0.0, 1.0);
                            let halo = ((1.0 - dist.max(0.0) / 4.5).powi(2)) * 0.24 * bottom_weight;
                            r += neon_rgb.0 as f32 * halo;
                            g += neon_rgb.1 as f32 * halo;
                            b += neon_rgb.2 as f32 * halo;
                            a += halo;
                        }

                        if body_cov > 0.0 {
                            let base_a = style.bg_opacity * body_cov;
                            let mut cr = style.bg.0 as f32;
                            let mut cg = style.bg.1 as f32;
                            let mut cb = style.bg.2 as f32;
                            let mut ca = base_a;

                            if style.neon_enabled {
                                // Very subtle border matching neon gradient near bottom/edges
                                let border_cov = if dist > -1.35 && dist <= 0.3 {
                                    let b_wt = ((py - glow_pad as f32) / card_h.max(1) as f32)
                                        .powi(2)
                                        .clamp(0.18, 0.72);
                                    b_wt * body_cov
                                } else {
                                    0.0
                                };
                                // Crisp thin neon gradient line along the bottom inner edge
                                let dist_to_bottom = (card_bottom - py).abs();
                                let bottom_line = if dist_to_bottom <= 1.55 {
                                    ((1.55 - dist_to_bottom) / 1.0).clamp(0.0, 1.0) * body_cov
                                } else {
                                    0.0
                                };
                                // Soft inner neon glow upward from bottom line
                                let inner_glow = if card_bottom - py > 0.0 && card_bottom - py < 12.0 {
                                    (1.0 - (card_bottom - py) / 12.0).powi(2) * 0.14 * body_cov
                                } else {
                                    0.0
                                };

                                let accent_mix = (border_cov + inner_glow + bottom_line).clamp(0.0, 1.0);
                                cr = cr * (1.0 - accent_mix) + neon_rgb.0 as f32 * accent_mix;
                                cg = cg * (1.0 - accent_mix) + neon_rgb.1 as f32 * accent_mix;
                                cb = cb * (1.0 - accent_mix) + neon_rgb.2 as f32 * accent_mix;
                                ca = ca.max(bottom_line * 0.96).max(border_cov * 0.85);
                            }

                            // Composite crisp bone-white text (text alpha from luminance)
                            let idx = ((y * w + x) * 4) as usize;
                            let tr_v = txt[idx + 2] as f32;
                            let tg_v = txt[idx + 1] as f32;
                            let tb_v = txt[idx] as f32;
                            let text_a = ((tr_v.max(tg_v).max(tb_v)) / 255.0).clamp(0.0, 1.0) * body_cov;

                            // Pre-multiplied body
                            let br_pm = cr * ca;
                            let bg_pm = cg * ca;
                            let bb_pm = cb * ca;

                            // Source-over crisp text (#ECEAE3)
                            let out_r = 236.0 * text_a + br_pm * (1.0 - text_a);
                            let out_g = 234.0 * text_a + bg_pm * (1.0 - text_a);
                            let out_b = 227.0 * text_a + bb_pm * (1.0 - text_a);
                            let out_a = text_a + ca * (1.0 - text_a);

                            r = out_r + r * (1.0 - out_a);
                            g = out_g + g * (1.0 - out_a);
                            b = out_b + b * (1.0 - out_a);
                            a = out_a + a * (1.0 - out_a);
                        }

                        let idx = ((y * w + x) * 4) as usize;
                        dst[idx] = b.clamp(0.0, 255.0) as u8;
                        dst[idx + 1] = g.clamp(0.0, 255.0) as u8;
                        dst[idx + 2] = r.clamp(0.0, 255.0) as u8;
                        dst[idx + 3] = (a * 255.0).clamp(0.0, 255.0) as u8;
                    }
                }
            }

            SelectObject(text_dc, old_t_bmp);
            SelectObject(text_dc, old_t_font);
            let _ = DeleteObject(t_dib.into());
            let _ = DeleteDC(text_dc);

            SelectObject(mem_dc, old_font);
            let _ = old_bmp;
            ReleaseDC(Some(self.toast_hwnd), screen_dc);

            self.mem_dc = mem_dc;
            self.dib = dib;
            self.width = w;
            self.height = h;
        }
    }

    fn present(&self, fade_alpha: f32, style: &ToastStyle) {
        if self.mem_dc.0.is_null() || self.width <= 0 || self.height <= 0 {
            return;
        }
        unsafe {
            let mut cr = RECT::default();
            let _ = GetClientRect(self.parent_hwnd, &mut cr);
            let cw = cr.right;
            let ch = cr.bottom;
            let margin = 16;

            let (local_x, local_y) = match style.position.as_str() {
                "bottom_left" => (margin, (ch - self.height - margin).max(8)),
                "top_left" => (margin, 108.min((ch - self.height - margin).max(8))),
                "top_right" => (
                    (cw - self.width - margin).max(8),
                    108.min((ch - self.height - margin).max(8)),
                ),
                _ => (
                    (cw - self.width - margin).max(8),
                    (ch - self.height - margin).max(8),
                ),
            };

            let mut screen_pt = POINT {
                x: local_x,
                y: local_y,
            };
            let _ = ClientToScreen(self.parent_hwnd, &mut screen_pt);

            let src_pt = POINT { x: 0, y: 0 };
            let sz = SIZE {
                cx: self.width,
                cy: self.height,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: (fade_alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                self.toast_hwnd,
                None,
                Some(&screen_pt),
                Some(&sz),
                Some(self.mem_dc),
                Some(&src_pt),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }
}
