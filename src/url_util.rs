/// Normalize user input from the address bar into a navigable URL.
pub fn normalize_input(input: &str) -> String {
    let s = input.trim();
    if s.is_empty() {
        return "https://www.google.com".to_string();
    }
    if s.starts_with("http://")
        || s.starts_with("https://")
        || s.starts_with("about:")
        || s.starts_with("file://")
        || s.starts_with("rustyx://")
    {
        return s.to_string();
    }
    if s == "localhost" || s.starts_with("localhost:") || s.starts_with("127.0.0.1") {
        return format!("http://{}", s);
    }
    // Looks like a domain/URL if it has no spaces and contains a dot
    if !s.contains(' ') && s.contains('.') {
        return format!("https://{}", s);
    }
    // Otherwise treat as Google search query
    format!("https://www.google.com/search?q={}", url_encode(s))
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn short_title_from_url(url: &str) -> String {
    let host = crate::adblock_engine::extract_host(url);
    if !host.is_empty() {
        host.strip_prefix("www.").unwrap_or(&host).to_string()
    } else if url.is_empty() {
        "Новая вкладка".to_string()
    } else {
        url.chars().take(24).collect()
    }
}

pub fn escape_js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn to_wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

pub fn from_wide_ptr(ptr: windows_core::PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { ptr.to_string().unwrap_or_default() }
}
