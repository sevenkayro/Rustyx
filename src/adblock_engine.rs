use adblock::engine::Engine;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const BUILTIN_FILTERS: &str = include_str!("../assets/default_filters.txt");

/// Standard community filter lists (compatible with EasyList / uBlock / Orion AdBlocker).
pub const FILTER_SOURCES: &[(&str, &str)] = &[
    (
        "easylist.txt",
        "https://easylist.to/easylist/easylist.txt",
    ),
    (
        "easyprivacy.txt",
        "https://easylist.to/easylist/easyprivacy.txt",
    ),
    (
        "peterlowe.txt",
        "https://pgl.yoyo.org/adservers/serverlist.php?hostformat=adblockplus&showintro=0&mimetype=plaintext",
    ),
];

/// Single-threaded (STA/UI thread) Orion-style content blocker powered by Brave's Rust `adblock` crate.
pub struct AdblockEngine {
    engine: RefCell<Engine>,
    whitelist: RefCell<HashSet<String>>,
    enabled: Cell<bool>,
    total_blocked: Cell<u64>,
    filters_dir: PathBuf,
    loaded_rule_count: Cell<u64>,
}

impl AdblockEngine {
    pub fn new(filters_dir: PathBuf, initial_whitelist: Vec<String>) -> Rc<Self> {
        let _ = std::fs::create_dir_all(&filters_dir);
        let (engine, rule_count) = build_engine(&filters_dir);
        let wl: HashSet<String> = initial_whitelist
            .into_iter()
            .map(|d| d.trim().to_ascii_lowercase())
            .filter(|d| !d.is_empty())
            .collect();

        Rc::new(Self {
            engine: RefCell::new(engine),
            whitelist: RefCell::new(wl),
            enabled: Cell::new(true),
            total_blocked: Cell::new(0),
            filters_dir,
            loaded_rule_count: Cell::new(rule_count),
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.get()
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.set(enabled);
    }

    pub fn total_blocked(&self) -> u64 {
        self.total_blocked.get()
    }

    pub fn rule_count(&self) -> u64 {
        self.loaded_rule_count.get()
    }

    pub fn is_domain_whitelisted(&self, host: &str) -> bool {
        let host = host.trim().to_ascii_lowercase();
        if host.is_empty() {
            return false;
        }
        let wl = self.whitelist.borrow();
        if wl.contains(&host) {
            return true;
        }
        for entry in wl.iter() {
            if host.ends_with(&format!(".{}", entry)) {
                return true;
            }
        }
        false
    }

    pub fn set_domain_whitelisted(&self, host: &str, whitelisted: bool) {
        let host = host.trim().to_ascii_lowercase();
        if host.is_empty() {
            return;
        }
        let mut wl = self.whitelist.borrow_mut();
        if whitelisted {
            wl.insert(host);
        } else {
            wl.remove(&host);
        }
    }

    /// Check if a network request should be blocked.
    pub fn should_block(&self, url: &str, source_url: &str, request_type: &str, method: &str) -> bool {
        if !self.is_enabled() {
            return false;
        }
        // Never block browser internal URLs
        if url.starts_with("about:")
            || url.starts_with("data:")
            || url.starts_with("blob:")
            || url.starts_with("edge:")
        {
            return false;
        }
        let source_host = extract_host(source_url);
        let req_host = extract_host(url);
        // Never interfere with Google Sign-In / OAuth / 2FA / BotGuard flows
        let is_google_auth = |h: &str| {
            h.starts_with("accounts.google.")
                || h == "accounts.youtube.com"
                || h.starts_with("myaccount.google.")
                || h.starts_with("signin.google.")
                || h.starts_with("consent.google.")
                || h == "consent.youtube.com"
                || h == "gds.google.com"
                || h == "ogs.google.com"
        };
        if is_google_auth(&source_host) || is_google_auth(&req_host) {
            return false;
        }
        if self.is_domain_whitelisted(&source_host) {
            return false;
        }

        let http_method = if method.trim().is_empty() { "GET" } else { method };
        let Ok(req) = Request::new(url, source_url, request_type, http_method) else {
            return false;
        };
        let res = self.engine.borrow().check_network_request(&req);
        if res.should_block() {
            self.total_blocked.set(self.total_blocked.get() + 1);
            return true;
        }
        false
    }

    /// Build a lightweight CSS stylesheet snippet to hide cosmetic ad elements on a page.
    pub fn cosmetic_css_for_url(&self, page_url: &str) -> Option<String> {
        if !self.is_enabled() {
            return None;
        }
        let host = extract_host(page_url);
        if host.is_empty() || self.is_domain_whitelisted(&host) {
            return None;
        }
        let engine = self.engine.borrow();
        let resources = engine.url_cosmetic_resources(page_url);
        if resources.hide_selectors.is_empty() {
            return None;
        }
        let mut selectors: Vec<&str> = resources
            .hide_selectors
            .iter()
            .map(|s| s.as_str())
            .take(600)
            .collect();
        selectors.sort_unstable();
        let css = format!("{} {{ display: none !important; }}", selectors.join(", "));
        Some(css)
    }

    /// Reload engine from disk cache + built-in starter list (call on UI thread).
    pub fn reload_from_disk(&self) -> u64 {
        let (engine, count) = build_engine(&self.filters_dir);
        *self.engine.borrow_mut() = engine;
        self.loaded_rule_count.set(count);
        count
    }

    /// Check if cached community lists are missing on disk.
    pub fn needs_initial_download(&self) -> bool {
        FILTER_SOURCES
            .iter()
            .any(|(file, _)| !self.filters_dir.join(file).exists())
    }

    /// Download EasyList, EasyPrivacy, and Peter Lowe's list on a background thread
    /// using Windows' built-in curl.exe. When finished, invoke `on_done(updated_any)` so the
    /// UI thread can call `reload_from_disk()`.
    pub fn spawn_filter_download(&self, on_done: impl Fn(bool) + Send + 'static) {
        let filters_dir = self.filters_dir.clone();
        std::thread::spawn(move || {
            let mut updated_any = false;
            for (filename, url) in FILTER_SOURCES {
                let target = filters_dir.join(filename);
                let tmp = filters_dir.join(format!("{}.tmp", filename));
                let status = std::process::Command::new("curl.exe")
                    .args([
                        "-sSL",
                        "--fail",
                        "--max-time",
                        "30",
                        "-o",
                        &tmp.to_string_lossy(),
                        url,
                    ])
                    .status();
                match status {
                    Ok(s) if s.success() => {
                        if std::fs::metadata(&tmp).map(|m| m.len() > 1024).unwrap_or(false) {
                            let _ = std::fs::rename(&tmp, &target);
                            crate::logger::log_info(&format!("Downloaded filter list: {}", filename));
                            updated_any = true;
                        } else {
                            let _ = std::fs::remove_file(&tmp);
                            crate::logger::log_error(&format!("Filter list too small/empty: {}", filename));
                        }
                    }
                    Ok(s) => {
                        let _ = std::fs::remove_file(&tmp);
                        crate::logger::log_error(&format!("curl failed for {} (exit {:?})", filename, s.code()));
                    }
                    Err(e) => {
                        let _ = std::fs::remove_file(&tmp);
                        crate::logger::log_error(&format!("curl error for {}: {}", filename, e));
                    }
                }
            }
            on_done(updated_any);
        });
    }
}

fn build_engine(filters_dir: &Path) -> (Engine, u64) {
    let mut filter_set = FilterSet::new(false);
    let mut rule_count: u64 = 0;

    // Always include the compact built-in starter rules
    rule_count += count_rules(BUILTIN_FILTERS);
    filter_set.add_filter_list(BUILTIN_FILTERS.to_string(), ParseOptions::default());

    // Load cached community lists (EasyList, EasyPrivacy, Peter Lowe) if present
    for (filename, _) in FILTER_SOURCES {
        let path = filters_dir.join(filename);
        if let Ok(content) = std::fs::read_to_string(&path) {
            rule_count += count_rules(&content);
            filter_set.add_filter_list(content, ParseOptions::default());
        }
    }

    (Engine::new_with_filter_set(filter_set), rule_count)
}

fn count_rules(text: &str) -> u64 {
    text.lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('!') && !t.starts_with('[')
        })
        .count() as u64
}

pub fn extract_host(url: &str) -> String {
    let trimmed = url.trim();
    let without_scheme = if let Some(rest) = trimmed.strip_prefix("https://") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        rest
    } else {
        trimmed
    };
    let host_port = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    let host = host_port
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    host.to_ascii_lowercase()
}

pub fn map_webview2_resource_context(context: i32) -> &'static str {
    // COREWEBVIEW2_WEB_RESOURCE_CONTEXT values
    match context {
        1 => "document",
        2 => "stylesheet",
        3 => "image",
        4 => "media",
        5 => "font",
        6 => "script",
        7 => "xmlhttprequest",
        8 => "fetch",
        9 => "ping",
        10 => "csp_report",
        11 => "websocket",
        _ => "other",
    }
}
