use crate::adblock_engine::{map_webview2_resource_context, AdblockEngine};
use crate::url_util::{escape_js_string, from_wide_ptr, short_title_from_url, to_wide};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::CoTaskMemFree;
use windows_core::{PCWSTR, PWSTR};

#[derive(Debug, Clone, serde::Serialize)]
pub struct CookieInfo {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub is_http_only: bool,
    pub is_secure: bool,
}

/// Events posted back to the main window UI when something happens inside a WebView2 tab.
#[derive(Debug, Clone)]
pub enum TabEvent {
    TitleChanged { tab_id: u64, title: String },
    UrlChanged { tab_id: u64, url: String },
    NavigationCompleted { tab_id: u64, url: String, success: bool },
    NewWindow { url: String },
    RequestBlocked { tab_id: u64 },
    WebMessage { tab_id: u64, json: String },
    MediaStateChanged { tab_id: u64 },
    GoogleAuthChanged { signed_in: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabLifecycle {
    /// Not yet materialized in WebView2 (lazy session restore) or fully discarded to save RAM.
    Discarded,
    /// WebView2 exists and is suspended via `TrySuspend` (very low CPU/RAM, instant wake).
    Suspended,
    /// Active / loaded WebView2.
    Active,
}

pub struct BrowserTab {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub lifecycle: TabLifecycle,
    pub last_active: Instant,
    pub blocked_count: u64,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_loading: bool,
    pub is_playing_audio: bool,
    pub has_active_downloads: bool,
    pub is_pinned: bool,
    pub is_muted: bool,
    pub group_name: Option<String>,
    pub group_color: Option<String>,
    pub controller: Option<ICoreWebView2Controller>,
    pub webview: Option<ICoreWebView2>,
}

impl BrowserTab {
    pub fn new(id: u64, url: String, title: String) -> Self {
        let final_title = if title.trim().is_empty() {
            short_title_from_url(&url)
        } else {
            title
        };
        Self {
            id,
            url,
            title: final_title,
            lifecycle: TabLifecycle::Discarded,
            last_active: Instant::now(),
            blocked_count: 0,
            can_go_back: false,
            can_go_forward: false,
            is_loading: false,
            is_playing_audio: false,
            has_active_downloads: false,
            is_pinned: false,
            is_muted: false,
            group_name: None,
            group_color: None,
            controller: None,
            webview: None,
        }
    }

    pub fn can_suspend(&self) -> bool {
        !self.is_pinned && !self.is_playing_audio && !self.has_active_downloads
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.is_muted = muted;
        if let Some(wv) = &self.webview {
            unsafe {
                if let Ok(wv8) = windows_core::Interface::cast::<ICoreWebView2_8>(wv) {
                    let _ = wv8.SetIsMuted(muted);
                }
            }
        }
    }

    pub fn is_sleeping(&self) -> bool {
        matches!(self.lifecycle, TabLifecycle::Discarded | TabLifecycle::Suspended)
    }

    pub fn set_bounds(&self, rect: RECT) {
        if let Some(ctrl) = &self.controller {
            unsafe {
                let _ = ctrl.SetBounds(rect);
            }
        }
    }

    pub fn set_visible(&self, visible: bool) {
        if let Some(ctrl) = &self.controller {
            unsafe {
                let _ = ctrl.SetIsVisible(visible);
            }
        }
    }

    pub fn focus(&self) {
        if let Some(ctrl) = &self.controller {
            unsafe {
                let _ = ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        }
    }

    pub fn navigate(&mut self, url: &str) {
        self.url = url.to_string();
        self.is_loading = true;
        if let Some(wv) = &self.webview {
            let wide = to_wide(url);
            unsafe {
                let _ = wv.Navigate(PCWSTR(wide.as_ptr()));
            }
        }
    }

    pub fn navigate_to_html(&mut self, virtual_url: &str, title: &str, html: &str) {
        self.url = virtual_url.to_string();
        self.title = title.to_string();
        self.is_loading = false;
        self.blocked_count = 0;
        if let Some(wv) = &self.webview {
            let wide = to_wide(html);
            unsafe {
                let _ = wv.NavigateToString(PCWSTR(wide.as_ptr()));
            }
        }
    }

    pub fn push_appearance_update(&self, settings_json: &str) {
        if let Some(wv) = &self.webview {
            let script = format!(
                "if(window.__rustyxUpdateAppearance){{window.__rustyxUpdateAppearance({});}}",
                settings_json
            );
            let wide = to_wide(&script);
            unsafe {
                let _ = wv.ExecuteScript(
                    PCWSTR(wide.as_ptr()),
                    &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
                );
            }
        }
    }

    pub fn push_auth_update(&self, signed_in: bool) {
        if let Some(wv) = &self.webview {
            let script = format!(
                "if(window.__rustyxUpdateAuth){{window.__rustyxUpdateAuth({});}}",
                if signed_in { "true" } else { "false" }
            );
            let wide = to_wide(&script);
            unsafe {
                let _ = wv.ExecuteScript(
                    PCWSTR(wide.as_ptr()),
                    &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
                );
            }
        }
    }

    pub fn go_back(&self) {
        if let Some(wv) = &self.webview {
            unsafe {
                let _ = wv.GoBack();
            }
        }
    }

    pub fn go_forward(&self) {
        if let Some(wv) = &self.webview {
            unsafe {
                let _ = wv.GoForward();
            }
        }
    }

    pub fn reload(&self) {
        if let Some(wv) = &self.webview {
            unsafe {
                let _ = wv.Reload();
            }
        }
    }

    pub fn stop(&self) {
        if let Some(wv) = &self.webview {
            unsafe {
                let _ = wv.Stop();
            }
        }
    }

    pub fn open_devtools(&self) {
        if let Some(wv) = &self.webview {
            unsafe {
                let _ = wv.OpenDevToolsWindow();
            }
        }
    }

    pub fn refresh_nav_state(&mut self) {
        if let Some(wv) = &self.webview {
            unsafe {
                let mut back = false.into();
                let mut fwd = false.into();
                let _ = wv.CanGoBack(&mut back);
                let _ = wv.CanGoForward(&mut fwd);
                self.can_go_back = back.as_bool();
                self.can_go_forward = fwd.as_bool();
            }
        } else {
            self.can_go_back = false;
            self.can_go_forward = false;
        }
    }

    /// Put tab into WebView2's low-memory suspended state (keeps DOM alive for instant resume).
    pub fn try_suspend(&mut self) {
        if self.lifecycle != TabLifecycle::Active {
            return;
        }
        if let Some(wv) = &self.webview {
            let tab_id = self.id;
            unsafe {
                if let Ok(wv3) = windows_core::Interface::cast::<ICoreWebView2_3>(wv) {
                    let _ = wv3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(
                        move |_hr, _succeeded| {
                            let _ = tab_id;
                            Ok(())
                        },
                    )));
                    self.lifecycle = TabLifecycle::Suspended;
                }
            }
        }
    }

    /// Resume a previously suspended WebView2 tab.
    pub fn resume(&mut self) {
        if self.lifecycle == TabLifecycle::Suspended {
            if let Some(wv) = &self.webview {
                unsafe {
                    if let Ok(wv3) = windows_core::Interface::cast::<ICoreWebView2_3>(wv) {
                        let _ = wv3.Resume();
                    }
                }
            }
            self.lifecycle = TabLifecycle::Active;
        }
        self.last_active = Instant::now();
    }

    /// Fully close the WebView2 controller to free nearly all RAM used by this tab.
    /// URL and title remain preserved so it reloads lazily on next click.
    pub fn discard(&mut self) {
        if let Some(ctrl) = self.controller.take() {
            unsafe {
                let _ = ctrl.Close();
            }
        }
        self.webview = None;
        self.is_loading = false;
        self.lifecycle = TabLifecycle::Discarded;
    }

    pub fn inject_cosmetic_css(&self, css: &str) {
        if let Some(wv) = &self.webview {
            let escaped = escape_js_string(css);
            let script = format!(
                "(function(){{
                    var id='__rustyx_cosmetic_style';
                    var el=document.getElementById(id);
                    if(!el){{el=document.createElement('style');el.id=id;(document.head||document.documentElement).appendChild(el);}}
                    el.textContent='{}';
                }})();",
                escaped
            );
            let wide = to_wide(&script);
            unsafe {
                let _ = wv.ExecuteScript(
                    PCWSTR(wide.as_ptr()),
                    &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
                );
            }
        }
    }
}

/// Create a WebView2 environment isolated to the given profile directory.
pub fn create_environment(
    user_data_dir: &Path,
    on_created: impl FnOnce(Option<ICoreWebView2Environment>) + 'static,
) {
    let data_dir_wide = to_wide(&user_data_dir.to_string_lossy());
    // Clean Chromium arguments (no automation/webdriver flags, no background-networking block so Google Sign-In works cleanly)
    let args = "--disable-features=msWebOOUI,msPdfOOUI,InterestFeedContentSuggestions,Translate \
         --disable-component-update \
         --disable-default-apps \
         --disable-extensions"
        .to_string();

    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_additional_browser_arguments(args);
        let env_options: ICoreWebView2EnvironmentOptions = options.into();
        let cb = Rc::new(RefCell::new(Some(on_created)));
        let _ = CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            PCWSTR(data_dir_wide.as_ptr()),
            &env_options,
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
                move |hr, env| {
                    if let Some(f) = cb.borrow_mut().take() {
                        if hr.is_ok() {
                            f(env);
                        } else {
                            crate::logger::log_error(&format!(
                                "CreateCoreWebView2EnvironmentWithOptions failed: {:?}",
                                hr
                            ));
                            f(None);
                        }
                    }
                    Ok(())
                },
            )),
        );
    }
}

/// Dynamic policy callbacks queried by WebView2 event handlers.
pub struct WebPolicy {
    pub allow_notification: Rc<dyn Fn(&str) -> bool>,
    pub apply_dark_mode: Rc<dyn Fn(&str) -> bool>,
    pub style_google: Rc<dyn Fn() -> bool>,
    pub match_accelerator: Rc<dyn Fn(u32) -> bool>,
    pub on_accelerator_vk: Rc<dyn Fn(u32)>,
}

pub fn check_google_signed_in(wv: &ICoreWebView2, on_done: impl FnOnce(bool) + 'static) {
    unsafe {
        let Ok(wv2) = windows_core::Interface::cast::<ICoreWebView2_2>(wv) else {
            on_done(false);
            return;
        };
        let Ok(cm) = wv2.CookieManager() else {
            on_done(false);
            return;
        };
        let filter_wide = to_wide("https://www.google.com");
        let cb = Rc::new(RefCell::new(Some(on_done)));
        let _ = cm.GetCookies(
            PCWSTR(filter_wide.as_ptr()),
            &GetCookiesCompletedHandler::create(Box::new(move |hr, list| {
                let mut signed_in = false;
                if hr.is_ok() {
                    if let Some(list) = list {
                        let mut count = 0u32;
                        let _ = list.Count(&mut count);
                        for i in 0..count {
                            if let Ok(cookie) = list.GetValueAtIndex(i) {
                                let mut name_p = PWSTR::null();
                                if cookie.Name(&mut name_p).is_ok() {
                                    let name = from_wide_ptr(name_p);
                                    CoTaskMemFree(Some(name_p.as_ptr() as *const _));
                                    if matches!(
                                        name.as_str(),
                                        "SID" | "SAPISID" | "__Secure-1PSID" | "__Secure-3PSID"
                                    ) {
                                        signed_in = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(f) = cb.borrow_mut().take() {
                    f(signed_in);
                }
                Ok(())
            })),
        );
    }
}

const DARK_WEB_CSS: &str = r#"
html { filter: invert(0.92) hue-rotate(180deg) !important; background: #141413 !important; }
img, video, picture, canvas, svg, iframe, [style*="background-image"] {
    filter: invert(1) hue-rotate(180deg) !important;
}
"#;

const GOOGLE_RUSTYX_CSS: &str = r#"
body, #main, #cnt, #rcnt, #center_col, #rhs, .sfbg, .YG3XHe, .appbar {
    background: #161614 !important;
    color: #eceae3 !important;
}
.RNNXgb {
    background: #20201d !important;
    border: 1px solid rgba(236, 234, 227, 0.14) !important;
    box-shadow: none !important;
    border-radius: 10px !important;
}
.RNNXgb:hover, .RNNXgb:focus-within {
    border-color: #c8a26d !important;
}
a, a h3, .LC20lb {
    color: #d7b685 !important;
}
a:visited, a:visited h3 {
    color: #9e8a6c !important;
}
.VwiC3b, .st, .IsZvec {
    color: rgba(236, 234, 227, 0.72) !important;
}
.g, .MjjYud, .tF2Cxc {
    background: transparent !important;
}
#fbar, .fbar, .c93Gbe {
    background: #121210 !important;
    border-top: 1px solid rgba(236, 234, 227, 0.08) !important;
}
"#;

pub fn inject_dark_mode_css(wv: &ICoreWebView2, enable: bool) {
    let script = if enable {
        format!(
            "(function(){{var i='__rustyx_dark_web',e=document.getElementById(i);if(!e){{e=document.createElement('style');e.id=i;(document.head||document.documentElement).appendChild(e);}}e.textContent='{}';}})();",
            escape_js_string(DARK_WEB_CSS)
        )
    } else {
        "var e=document.getElementById('__rustyx_dark_web');if(e)e.remove();".to_string()
    };
    let wide = to_wide(&script);
    unsafe {
        let _ = wv.ExecuteScript(
            PCWSTR(wide.as_ptr()),
            &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
    }
}

pub fn list_cookies(
    wv: &ICoreWebView2,
    domain_filter: String,
    on_done: impl FnOnce(Vec<CookieInfo>) + 'static,
) {
    unsafe {
        let Ok(wv2) = windows_core::Interface::cast::<ICoreWebView2_2>(wv) else {
            on_done(Vec::new());
            return;
        };
        let Ok(cm) = wv2.CookieManager() else {
            on_done(Vec::new());
            return;
        };
        let filter_wide = to_wide(&domain_filter);
        let cb = Rc::new(RefCell::new(Some(on_done)));
        let _ = cm.GetCookies(
            PCWSTR(filter_wide.as_ptr()),
            &GetCookiesCompletedHandler::create(Box::new(move |hr, list| {
                let mut out = Vec::new();
                if hr.is_ok() {
                    if let Some(list) = list {
                        let mut count = 0u32;
                        let _ = list.Count(&mut count);
                        for i in 0..count {
                            if let Ok(cookie) = list.GetValueAtIndex(i) {
                                let mut name_p = PWSTR::null();
                                let mut val_p = PWSTR::null();
                                let mut dom_p = PWSTR::null();
                                let mut path_p = PWSTR::null();
                                let mut http_only = false.into();
                                let mut secure = false.into();
                                let _ = cookie.Name(&mut name_p);
                                let _ = cookie.Value(&mut val_p);
                                let _ = cookie.Domain(&mut dom_p);
                                let _ = cookie.Path(&mut path_p);
                                let _ = cookie.IsHttpOnly(&mut http_only);
                                let _ = cookie.IsSecure(&mut secure);

                                let name = from_wide_ptr(name_p);
                                let value = from_wide_ptr(val_p);
                                let domain = from_wide_ptr(dom_p);
                                let path = from_wide_ptr(path_p);
                                CoTaskMemFree(Some(name_p.as_ptr() as *const _));
                                CoTaskMemFree(Some(val_p.as_ptr() as *const _));
                                CoTaskMemFree(Some(dom_p.as_ptr() as *const _));
                                CoTaskMemFree(Some(path_p.as_ptr() as *const _));

                                out.push(CookieInfo {
                                    name,
                                    value,
                                    domain,
                                    path,
                                    is_http_only: http_only.as_bool(),
                                    is_secure: secure.as_bool(),
                                });
                            }
                        }
                    }
                }
                if let Some(f) = cb.borrow_mut().take() {
                    f(out);
                }
                Ok(())
            })),
        );
    }
}

pub fn delete_cookie(wv: &ICoreWebView2, name: &str, domain: &str, path: &str) {
    unsafe {
        if let Ok(wv2) = windows_core::Interface::cast::<ICoreWebView2_2>(wv) {
            if let Ok(cm) = wv2.CookieManager() {
                let n = to_wide(name);
                let d = to_wide(domain);
                let p = to_wide(path);
                let _ = cm.DeleteCookiesWithDomainAndPath(
                    PCWSTR(n.as_ptr()),
                    PCWSTR(d.as_ptr()),
                    PCWSTR(p.as_ptr()),
                );
            }
        }
    }
}

pub fn delete_all_cookies(wv: &ICoreWebView2) {
    unsafe {
        if let Ok(wv2) = windows_core::Interface::cast::<ICoreWebView2_2>(wv) {
            if let Ok(cm) = wv2.CookieManager() {
                let _ = cm.DeleteAllCookies();
            }
        }
    }
}

/// Materialize a WebView2 controller inside `parent_hwnd` for the given tab,
/// hooking up adblocking, navigation listeners, notification control, dark mode, and popup redirection.
pub fn attach_webview_to_tab(
    env: &ICoreWebView2Environment,
    parent_hwnd: HWND,
    bounds: RECT,
    tab_id: u64,
    initial_url: String,
    initial_html: Option<String>,
    adblock: Rc<AdblockEngine>,
    policy: WebPolicy,
    on_event: Rc<dyn Fn(TabEvent)>,
    on_ready: impl FnOnce(ICoreWebView2Controller, ICoreWebView2) + 'static,
) {
    let env_for_response = env.clone();
    let on_ready = Rc::new(RefCell::new(Some(on_ready)));

    unsafe {
        let _ = env.CreateCoreWebView2Controller(
            parent_hwnd,
            &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                move |hr, controller| {
                    if hr.is_err() {
                        crate::logger::log_error(&format!(
                            "CreateCoreWebView2Controller failed for tab {}: {:?}",
                            tab_id, hr
                        ));
                        return Ok(());
                    }
                    let Some(ctrl) = controller else {
                        return Ok(());
                    };
                    let Ok(wv) = ctrl.CoreWebView2() else {
                        return Ok(());
                    };

                    // Configure lean settings while keeping full site & Google Sign-In compatibility
                    if let Ok(settings) = wv.Settings() {
                        let _ = settings.SetAreDefaultContextMenusEnabled(true);
                        let _ = settings.SetAreDevToolsEnabled(true);
                        let _ = settings.SetIsStatusBarEnabled(false);
                        let _ = settings.SetIsZoomControlEnabled(true);
                        let _ = settings.SetIsBuiltInErrorPageEnabled(true);
                        let _ = settings.SetIsScriptEnabled(true);
                        let _ = settings.SetIsWebMessageEnabled(true);
                        // Keep WebView2's genuine Edge Chromium User-Agent (modifying UA causes Google Sign-In warnings)
                        if let Ok(s4) = windows_core::Interface::cast::<ICoreWebView2Settings4>(&settings) {
                            let _ = s4.SetIsPasswordAutosaveEnabled(true);
                            let _ = s4.SetIsGeneralAutofillEnabled(true);
                        }
                    }

                    let _ = ctrl.SetBounds(bounds);
                    let _ = ctrl.SetIsVisible(true);

                    // 0) Global hotkeys even when focus is inside WebView2
                    let match_accel = Rc::clone(&policy.match_accelerator);
                    let on_accel = Rc::clone(&policy.on_accelerator_vk);
                    let mut token = 0i64;
                    let _ = ctrl.add_AcceleratorKeyPressed(
                        &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                            if let Some(a) = args {
                                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                                let _ = a.KeyEventKind(&mut kind);
                                if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                                    || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                                {
                                    let mut vk = 0u32;
                                    if a.VirtualKey(&mut vk).is_ok() && match_accel(vk) {
                                        let _ = a.SetHandled(true);
                                        on_accel(vk);
                                    }
                                }
                            }
                            Ok(())
                        })),
                        &mut token,
                    );

                    // 1) Orion-style network ad & tracker blocking
                    let filter_all = to_wide("*");
                    let _ = wv.AddWebResourceRequestedFilter(
                        PCWSTR(filter_all.as_ptr()),
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    );

                    let ab_net = Rc::clone(&adblock);
                    let env_resp = env_for_response.clone();
                    let ev_block = Rc::clone(&on_event);
                    let mut token = 0i64;
                    let _ = wv.add_WebResourceRequested(
                        &WebResourceRequestedEventHandler::create(Box::new(
                            move |sender, args| {
                                let Some(args) = args else {
                                    return Ok(());
                                };
                                let Ok(req) = args.Request() else {
                                    return Ok(());
                                };

                                let mut uri_ptr = PWSTR::null();
                                if req.Uri(&mut uri_ptr).is_err() {
                                    return Ok(());
                                }
                                let req_url = from_wide_ptr(uri_ptr);
                                CoTaskMemFree(Some(uri_ptr.as_ptr() as *const _));

                                let mut method = String::new();
                                let mut method_ptr = PWSTR::null();
                                if req.Method(&mut method_ptr).is_ok() {
                                    method = from_wide_ptr(method_ptr);
                                    CoTaskMemFree(Some(method_ptr.as_ptr() as *const _));
                                }

                                let mut source_url = String::new();
                                if let Some(wv_sender) = sender {
                                    let mut src_ptr = PWSTR::null();
                                    if wv_sender.Source(&mut src_ptr).is_ok() {
                                        source_url = from_wide_ptr(src_ptr);
                                        CoTaskMemFree(Some(src_ptr.as_ptr() as *const _));
                                    }
                                }

                                let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER;
                                let _ = args.ResourceContext(&mut ctx);
                                let req_type = map_webview2_resource_context(ctx.0);

                                if ab_net.should_block(&req_url, &source_url, req_type, &method) {
                                    let reason = to_wide("Blocked by Rustyx AdBlock");
                                    let headers = to_wide("Content-Type: text/plain");
                                    if let Ok(resp) = env_resp.CreateWebResourceResponse(
                                        None,
                                        403,
                                        PCWSTR(reason.as_ptr()),
                                        PCWSTR(headers.as_ptr()),
                                    ) {
                                        let _ = args.SetResponse(&resp);
                                        ev_block(TabEvent::RequestBlocked { tab_id });
                                    }
                                }
                                Ok(())
                            },
                        )),
                        &mut token,
                    );

                    // 2) DocumentTitleChanged
                    let ev_title = Rc::clone(&on_event);
                    let mut token = 0i64;
                    let _ = wv.add_DocumentTitleChanged(
                        &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _| {
                            if let Some(wv_s) = sender {
                                let mut ptr = PWSTR::null();
                                if wv_s.DocumentTitle(&mut ptr).is_ok() {
                                    let title = from_wide_ptr(ptr);
                                    CoTaskMemFree(Some(ptr.as_ptr() as *const _));
                                    ev_title(TabEvent::TitleChanged { tab_id, title });
                                }
                            }
                            Ok(())
                        })),
                        &mut token,
                    );

                    // 3) SourceChanged
                    let ev_url = Rc::clone(&on_event);
                    let mut token = 0i64;
                    let _ = wv.add_SourceChanged(
                        &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                            if let Some(wv_s) = sender {
                                let mut ptr = PWSTR::null();
                                if wv_s.Source(&mut ptr).is_ok() {
                                    let url = from_wide_ptr(ptr);
                                    CoTaskMemFree(Some(ptr.as_ptr() as *const _));
                                    ev_url(TabEvent::UrlChanged { tab_id, url });
                                }
                            }
                            Ok(())
                        })),
                        &mut token,
                    );

                    // 4) NavigationCompleted (update state + cosmetic ad-hiding + Dark Web Pages + Google Search style)
                    let ev_nav = Rc::clone(&on_event);
                    let ab_cosmetic = Rc::clone(&adblock);
                    let apply_dark_cb = Rc::clone(&policy.apply_dark_mode);
                    let style_google_cb = Rc::clone(&policy.style_google);
                    let mut token = 0i64;
                    let _ = wv.add_NavigationCompleted(
                        &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                            let mut success = false.into();
                            if let Some(ref a) = args {
                                let _ = a.IsSuccess(&mut success);
                            }
                            if let Some(wv_s) = sender {
                                let mut ptr = PWSTR::null();
                                let mut url = String::new();
                                if wv_s.Source(&mut ptr).is_ok() {
                                    url = from_wide_ptr(ptr);
                                    CoTaskMemFree(Some(ptr.as_ptr() as *const _));
                                }
                                if let Some(css) = ab_cosmetic.cosmetic_css_for_url(&url) {
                                    let escaped = escape_js_string(&css);
                                    let js = format!(
                                        "(function(){{var i='__rustyx_cosmetic_style',e=document.getElementById(i);if(!e){{e=document.createElement('style');e.id=i;(document.head||document.documentElement).appendChild(e);}}e.textContent='{}';}})();",
                                        escaped
                                    );
                                    let wide = to_wide(&js);
                                    let _ = wv_s.ExecuteScript(
                                        PCWSTR(wide.as_ptr()),
                                        &ExecuteScriptCompletedHandler::create(Box::new(
                                            |_, _| Ok(()),
                                        )),
                                    );
                                }
                                // Google Search Rustyx styling (keeps search, results, and Google account intact)
                                let host = crate::adblock_engine::extract_host(&url);
                                let is_google_search = style_google_cb()
                                    && (host == "google.com"
                                        || host == "www.google.com"
                                        || host.starts_with("www.google."))
                                    && (url.contains("/search") || url.ends_with(".com/") || url.ends_with(".ru/"));
                                if is_google_search {
                                    let js = format!(
                                        "(function(){{var i='__rustyx_google_style',e=document.getElementById(i);if(!e){{e=document.createElement('style');e.id=i;(document.head||document.documentElement).appendChild(e);}}e.textContent='{}';}})();",
                                        escape_js_string(GOOGLE_RUSTYX_CSS)
                                    );
                                    let wide = to_wide(&js);
                                    let _ = wv_s.ExecuteScript(
                                        PCWSTR(wide.as_ptr()),
                                        &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
                                    );
                                } else if apply_dark_cb(&url) {
                                    inject_dark_mode_css(&wv_s, true);
                                }
                                if !success.as_bool() && !url.is_empty() {
                                    let mut err_status = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
                                    if let Some(a) = &args {
                                        let _ = a.WebErrorStatus(&mut err_status);
                                    }
                                    // Error status 4 = OPERATION_CANCELED (normal when user clicks another link mid-load)
                                    if err_status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                                        crate::logger::log_error(&format!(
                                            "Navigation failed (tab {}, status {:?}): {}",
                                            tab_id, err_status, url
                                        ));
                                    }
                                }
                                // Detect Google Sign-In state from cookies after loading any Google/YouTube page
                                if host.contains("google.") || host.contains("youtube.") {
                                    let ev_auth = Rc::clone(&ev_nav);
                                    let is_myaccount = host.starts_with("myaccount.google.");
                                    check_google_signed_in(&wv_s, move |signed_in| {
                                        ev_auth(TabEvent::GoogleAuthChanged {
                                            signed_in: signed_in || is_myaccount,
                                        });
                                    });
                                }
                                ev_nav(TabEvent::NavigationCompleted {
                                    tab_id,
                                    url,
                                    success: success.as_bool(),
                                });
                            }
                            Ok(())
                        })),
                        &mut token,
                    );

                    // 4b) PermissionRequested (Notification Control)
                    let allow_notif_cb = Rc::clone(&policy.allow_notification);
                    let mut token = 0i64;
                    let _ = wv.add_PermissionRequested(
                        &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                            if let Some(a) = args {
                                let mut kind = COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION;
                                let _ = a.PermissionKind(&mut kind);
                                if kind == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS {
                                    let mut uri_p = PWSTR::null();
                                    let mut uri = String::new();
                                    if a.Uri(&mut uri_p).is_ok() {
                                        uri = from_wide_ptr(uri_p);
                                        CoTaskMemFree(Some(uri_p.as_ptr() as *const _));
                                    }
                                    let host = crate::adblock_engine::extract_host(&uri);
                                    let state = if allow_notif_cb(&host) {
                                        COREWEBVIEW2_PERMISSION_STATE_ALLOW
                                    } else {
                                        COREWEBVIEW2_PERMISSION_STATE_DENY
                                    };
                                    let _ = a.SetState(state);
                                }
                            }
                            Ok(())
                        })),
                        &mut token,
                    );

                    // 4c) Audio playback detection (Smart Tab Suspension)
                    if let Ok(wv8) = windows_core::Interface::cast::<ICoreWebView2_8>(&wv) {
                        let ev_media = Rc::clone(&on_event);
                        let mut token = 0i64;
                        let _ = wv8.add_IsDocumentPlayingAudioChanged(
                            &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(
                                move |_, _| {
                                    ev_media(TabEvent::MediaStateChanged { tab_id });
                                    Ok(())
                                },
                            )),
                            &mut token,
                        );
                    }

                    // 5) NewWindowRequested (open normal target=_blank in a new tab; keep OAuth/Google sign-in popups native so window.opener works)
                    let ev_nw = Rc::clone(&on_event);
                    let mut token = 0i64;
                    let _ = wv.add_NewWindowRequested(
                        &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                            if let Some(a) = args {
                                let mut ptr = PWSTR::null();
                                if a.Uri(&mut ptr).is_ok() {
                                    let url = from_wide_ptr(ptr);
                                    CoTaskMemFree(Some(ptr.as_ptr() as *const _));
                                    let lower = url.to_ascii_lowercase();
                                    let is_auth_popup = lower.contains("accounts.google.")
                                        || lower.contains("accounts.youtube.")
                                        || lower.contains("oauth")
                                        || lower.contains("signin");
                                    if !is_auth_popup {
                                        let _ = a.SetHandled(true);
                                        if !url.is_empty() {
                                            ev_nw(TabEvent::NewWindow { url });
                                        }
                                    }
                                }
                            }
                            Ok(())
                        })),
                        &mut token,
                    );

                    // 6) WebMessageReceived (live bridge for rustyx://settings and rustyx://newtab)
                    let ev_msg = Rc::clone(&on_event);
                    let mut token = 0i64;
                    let _ = wv.add_WebMessageReceived(
                        &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                            if let Some(a) = args {
                                let mut ptr = PWSTR::null();
                                if a.TryGetWebMessageAsString(&mut ptr).is_ok() {
                                    let json = from_wide_ptr(ptr);
                                    CoTaskMemFree(Some(ptr.as_ptr() as *const _));
                                    if !json.is_empty() {
                                        ev_msg(TabEvent::WebMessage { tab_id, json });
                                    }
                                }
                            }
                            Ok(())
                        })),
                        &mut token,
                    );

                    // Notify caller before initial navigation so tab holds controller handle
                    if let Some(f) = on_ready.borrow_mut().take() {
                        f(ctrl.clone(), wv.clone());
                    }

                    // Navigate to initial URL or built-in HTML page
                    if let Some(html) = initial_html {
                        let wide_html = to_wide(&html);
                        let _ = wv.NavigateToString(PCWSTR(wide_html.as_ptr()));
                    } else {
                        let wide_url = to_wide(&initial_url);
                        let _ = wv.Navigate(PCWSTR(wide_url.as_ptr()));
                    }
                    Ok(())
                },
            )),
        );
    }
}
