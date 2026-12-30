//! What the file panel decides without Windows: order, filtering, paths, history and names.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub size: u64,
    /// Seconds of local time; 0 when unknown.
    pub modified: i64,
    pub hidden: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    #[default]
    Name,
    Size,
    Modified,
    Kind,
}

/// Folders first, then by the chosen key; `asc` turns the order around but keeps folders on top.
pub fn order(items: &mut [Item], by: Sort, asc: bool) {
    items.sort_by(|a, b| {
        let key = match by {
            Sort::Name => String::new().cmp(&String::new()).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            Sort::Size => a.size.cmp(&b.size),
            Sort::Modified => a.modified.cmp(&b.modified),
            Sort::Kind => kind(&a.name).cmp(&kind(&b.name)),
        };
        let key = if asc { key } else { key.reverse() };
        b.folder.cmp(&a.folder).then(key).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

/// Lowercase text after the last dot; empty for folders and files without one.
pub fn kind(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((_, e)) if !e.is_empty() => e.to_lowercase(),
        _ => String::new(),
    }
}

/// Every word of `query` is in the name, in any case.
pub fn matches(name: &str, query: &str) -> bool {
    let name = name.to_lowercase();
    query.split_whitespace().all(|w| name.contains(&w.to_lowercase()))
}

pub fn filter<'a>(items: &'a [Item], query: &str) -> Vec<&'a Item> {
    items.iter().filter(|i| matches(&i.name, query)).collect()
}

pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with(['\\', '/']) {
        format!("{dir}{name}")
    } else {
        format!("{dir}\\{name}")
    }
}

/// The folder above one; `None` at a drive or share root.
pub fn parent(path: &str) -> Option<String> {
    let p = path.trim_end_matches(['\\', '/']);
    if p.is_empty() {
        return None;
    }
    let chars: Vec<char> = p.chars().collect();
    if chars.len() == 2 && chars[1] == ':' {
        return None;
    }
    if let Some(rest) = p.strip_prefix("\\\\") {
        let parts: Vec<&str> = rest.split('\\').filter(|s| !s.is_empty()).collect();
        if parts.len() <= 2 {
            return None;
        }
    }
    match p.rfind('\\') {
        Some(i) if i == 2 && chars.get(1) == Some(&':') => Some(format!("{}:\\", chars[0].to_ascii_uppercase())),
        Some(i) if i > 0 => Some(p[..i].to_string()),
        Some(_) if p.starts_with('\\') => Some("\\".into()),
        _ => None,
    }
}

/// Parts of a path from its root down: the name of each part and the path up to it.
pub fn crumbs(path: &str) -> Vec<(String, String)> {
    let p = path.trim_end_matches(['\\', '/']);
    if p.is_empty() {
        return vec![];
    }
    let mut out: Vec<(String, String)> = vec![];
    let (root, rest, label): (String, &str, String) = if let Some(u) = p.strip_prefix("\\\\") {
        let parts: Vec<&str> = u.split('\\').filter(|s| !s.is_empty()).collect();
        if parts.len() < 2 {
            return out;
        }
        let root = format!("\\\\{}\\{}", parts[0], parts[1]);
        let cut = root.len() + 1;
        let rest = if p.len() > cut { &p[cut.min(p.len())..] } else { "" };
        (root.clone(), rest, root)
    } else {
        let chars: Vec<char> = p.chars().collect();
        if chars.len() >= 2 && chars[1] == ':' {
            let d = chars[0].to_ascii_uppercase();
            let rest = if p.len() > 2 { p[2..].trim_start_matches(['\\', '/']) } else { "" };
            (format!("{d}:\\"), rest, format!("{d}:"))
        } else {
            (String::new(), p, String::new())
        }
    };
    if !root.is_empty() {
        out.push((label, root.clone()));
    }
    let mut cur = root;
    for seg in rest.split(['\\', '/']).filter(|s| !s.is_empty()) {
        cur = if cur.is_empty() { seg.to_string() } else { join(&cur, seg) };
        out.push((seg.to_string(), cur.clone()));
    }
    out
}

/// Where the panel has been, for the back and forward buttons.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    back: Vec<String>,
    ahead: Vec<String>,
}
impl History {
    pub fn go(&mut self, from: &str, to: &str) {
        if from == to {
            return;
        }
        if !from.is_empty() {
            self.back.push(from.to_string());
        }
        self.ahead.clear();
    }
    pub fn back(&mut self, from: &str) -> Option<String> {
        let to = self.back.pop()?;
        self.ahead.push(from.to_string());
        Some(to)
    }
    pub fn forward(&mut self, from: &str) -> Option<String> {
        let to = self.ahead.pop()?;
        self.back.push(from.to_string());
        Some(to)
    }
    pub fn can_back(&self) -> bool {
        !self.back.is_empty()
    }
    pub fn can_forward(&self) -> bool {
        !self.ahead.is_empty()
    }
}

/// A name that is not yet in `taken`: `base`, `base (2)`, `base (3)`…, with `ext` kept.
pub fn unique_name(base: &str, ext: &str, taken: &[String]) -> String {
    for n in 0.. {
        let name = if n == 0 { format!("{base}{ext}") } else { format!("{base} ({}){ext}", n + 1) };
        let lower = name.to_lowercase();
        if !taken.iter().any(|t| t.to_lowercase() == lower) {
            return name;
        }
    }
    unreachable!()
}

/// A new name for something in `dest`, with a number when the name is used already.
pub fn free_name(dir: &str, old: &str, taken: &[String]) -> String {
    let old_path = std::path::Path::new(old);
    let (base, ext) = match old_path.extension().and_then(|e| e.to_str()) {
        Some(e) => (old_path.file_stem().and_then(|s| s.to_str()).unwrap_or(old).to_string(), format!(".{e}")),
        None => (old_path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| old.to_string()), String::new()),
    };
    let _ = dir;
    unique_name(&base, &ext, taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, folder: bool, size: u64, modified: i64) -> Item {
        Item { name: name.into(), path: format!(r"C:\x\{name}"), folder, size, modified, hidden: false }
    }

    #[test]
    fn folders_stay_on_top_in_both_directions() {
        let mut v = vec![item("b.txt", false, 30, 5), item("Zeta", true, 0, 1), item("a.doc", false, 10, 9), item("Alpha", true, 0, 2)];
        order(&mut v, Sort::Name, true);
        assert_eq!(v.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Alpha", "Zeta", "a.doc", "b.txt"]);
        order(&mut v, Sort::Name, false);
        assert_eq!(v.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Zeta", "Alpha", "b.txt", "a.doc"]);
        order(&mut v, Sort::Size, true);
        assert_eq!(v.iter().filter(|i| !i.folder).map(|i| i.name.as_str()).collect::<Vec<_>>(), ["a.doc", "b.txt"]);
        order(&mut v, Sort::Modified, false);
        assert_eq!(v.iter().filter(|i| !i.folder).map(|i| i.name.as_str()).collect::<Vec<_>>(), ["a.doc", "b.txt"]);
        order(&mut v, Sort::Kind, true);
        assert_eq!(v.iter().filter(|i| !i.folder).map(|i| i.name.as_str()).collect::<Vec<_>>(), ["a.doc", "b.txt"]);
        assert!(v[0].folder && v[1].folder);
    }

    #[test]
    fn search_asks_for_every_word() {
        let v = vec![item("Holiday Photo.png", false, 1, 1), item("Notes.txt", false, 1, 1)];
        assert_eq!(filter(&v, "photo").len(), 1);
        assert_eq!(filter(&v, "PHOTO hol").len(), 1);
        assert!(filter(&v, "photo notes").is_empty());
        assert_eq!(filter(&v, "  ").len(), 2);
        assert_eq!(kind("Archive.TAR.GZ"), "gz");
        assert_eq!(kind("README"), "");
    }

    #[test]
    fn paths_split_into_crumbs_and_back() {
        let c = crumbs(r"C:\Users\Ola\Documents");
        assert_eq!(c.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["C:", "Users", "Ola", "Documents"]);
        assert_eq!(c.last().unwrap().1, r"C:\Users\Ola\Documents");
        assert_eq!(c[0].1, r"C:\");
        assert_eq!(crumbs(r"C:\").iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), [r"C:\"]);
        assert_eq!(parent(r"C:\Users\Ola"), Some(r"C:\Users".into()));
        assert_eq!(parent(r"C:\Users"), Some(r"C:\".into()));
        assert_eq!(parent(r"C:\"), None);
        assert_eq!(parent(r"c:\"), None);
        assert_eq!(parent(r"\\server\share\dir"), Some(r"\\server\share".into()));
        assert_eq!(parent(r"\\server\share"), None);
        let u = crumbs(r"\\server\share\dir\file");
        assert_eq!(u[0].1, r"\\server\share");
        assert_eq!(u.last().unwrap().1, r"\\server\share\dir\file");
        assert_eq!(join(r"C:\", "x"), r"C:\x");
        assert_eq!(join(r"C:\Users", "x"), r"C:\Users\x");
    }

    #[test]
    fn history_goes_back_and_forward() {
        let mut h = History::default();
        h.go(r"C:\a", r"C:\a\b");
        h.go(r"C:\a\b", r"C:\a\c");
        assert!(h.can_back() && !h.can_forward());
        assert_eq!(h.back(r"C:\a\c"), Some(r"C:\a\b".into()));
        assert_eq!(h.back(r"C:\a\b"), Some(r"C:\a".into()));
        assert_eq!(h.back(r"C:\a"), None);
        assert_eq!(h.forward(r"C:\a"), Some(r"C:\a\b".into()));
        // A new place drops what was ahead.
        h.go(r"C:\a\b", r"D:\x");
        assert!(!h.can_forward());
    }

    #[test]
    fn new_names_do_not_collide() {
        let taken = vec!["New folder".to_string(), "new folder (2)".to_string(), "Report.txt".to_string()];
        assert_eq!(unique_name("New folder", "", &taken), "New folder (3)");
        assert_eq!(unique_name("Report", ".txt", &taken), "Report (2).txt");
        assert_eq!(free_name(r"C:\", r"C:\x\Report.txt", &taken), "Report (2).txt");
    }
}
