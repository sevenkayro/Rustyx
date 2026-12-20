use crate::storage::Storage;
use serde_json::Value;
use std::path::PathBuf;

/// Import bookmarks from local Google Chrome (`AccountBookmarks` and `Bookmarks` across profiles)
/// into the active Rustyx Space. Returns the number of imported/updated bookmarks.
pub fn import_chrome_bookmarks(storage: &Storage, profile_id: i64) -> Result<usize, String> {
    let local_app_data = std::env::var("LOCALAPPDATA")
        .map_err(|_| "Не найдена папка LOCALAPPDATA".to_string())?;

    let chrome_user_data = PathBuf::from(&local_app_data)
        .join("Google")
        .join("Chrome")
        .join("User Data");

    let profile_dirs = [
        "Default",
        "Profile 1",
        "Profile 2",
        "Profile 3",
        "Profile 4",
        "Profile 5",
    ];
    let file_names = ["AccountBookmarks", "Bookmarks"];

    let mut found_files: Vec<PathBuf> = Vec::new();
    for prof in profile_dirs {
        for fname in file_names {
            let p = chrome_user_data.join(prof).join(fname);
            if p.exists() {
                found_files.push(p);
            }
        }
    }

    // Fallback to Edge Bookmarks if no Chrome bookmark file exists
    if found_files.is_empty() {
        let edge_bm = PathBuf::from(&local_app_data)
            .join("Microsoft")
            .join("Edge")
            .join("User Data")
            .join("Default")
            .join("Bookmarks");
        if edge_bm.exists() {
            found_files.push(edge_bm);
        }
    }

    if found_files.is_empty() {
        return Err("Закладки Chrome (AccountBookmarks / Bookmarks) не найдены".to_string());
    }

    let mut count = 0usize;
    for path in found_files {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(root) = serde_json::from_str::<Value>(&raw) {
                if let Some(roots) = root.get("roots").and_then(|r| r.as_object()) {
                    for (_key, node) in roots {
                        collect_bookmarks(node, storage, profile_id, &mut count);
                    }
                }
            }
        }
    }

    crate::logger::log_info(&format!(
        "Chrome bookmarks import finished: {} bookmarks synced to profile {}",
        count, profile_id
    ));
    Ok(count)
}

fn collect_bookmarks(node: &Value, storage: &Storage, profile_id: i64, count: &mut usize) {
    let kind = node.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if kind == "url" {
        if let Some(url) = node.get("url").and_then(|v| v.as_str()) {
            let title = node.get("name").and_then(|v| v.as_str()).unwrap_or(url);
            if storage.add_bookmark(profile_id, title, url).is_ok() {
                *count += 1;
            }
        }
    } else if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
        for child in children {
            collect_bookmarks(child, storage, profile_id, count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_chrome_account_bookmarks_json() {
        let sample = r#"{
            "roots": {
                "bookmark_bar": {
                    "type": "folder",
                    "children": [
                        { "type": "url", "name": "YouTube", "url": "https://www.youtube.com/" },
                        { "type": "url", "name": "Gmail", "url": "https://mail.google.com/" }
                    ]
                }
            }
        }"#;
        let tmp_dir = std::env::temp_dir().join("rustyx_test_bookmarks");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let storage = Storage::open_at(tmp_dir.clone()).expect("open test storage");
        let root: Value = serde_json::from_str(sample).unwrap();
        let mut count = 0;
        if let Some(roots) = root.get("roots").and_then(|r| r.as_object()) {
            for (_k, node) in roots {
                collect_bookmarks(node, &storage, 1, &mut count);
            }
        }
        assert_eq!(count, 2);
        let bms = storage.list_bookmarks(1).unwrap();
        assert_eq!(bms.len(), 2);
        drop(storage);
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
