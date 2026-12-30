//! Finding files through an index that is there already. Nothing is indexed here.
mod everything;
pub use everything::search as everything;

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Arc;
use windows::core::*;
use windows::Storage::Search::*;
use windows::Storage::*;
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};

/// Somebody watches a folder for as long as this is kept.
pub struct Watch(Arc<OwnedHandle>);
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(HANDLE(self.0.as_raw_handle()));
        }
    }
}
/// Reports whenever something in a folder is written, renamed or deleted; sleeps in between.
pub fn watch(dir: &std::path::Path, mut post: impl FnMut() + Send + 'static) -> Option<Watch> {
    let end = Arc::new(unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, true, false, None).ok()?.0) });
    let (dir, kept) = (HSTRING::from(dir.as_os_str()), Watch(end.clone()));
    crate::util::thread("files-watch", move || unsafe {
        let Ok(h) = FindFirstChangeNotificationW(&dir, false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE) else { return };
        while WaitForMultipleObjects(&[HANDLE(end.as_raw_handle()), h], false, INFINITE).0 == WAIT_OBJECT_0.0 + 1 {
            // Asked for again first, so that nothing is missed in between.
            let more = FindNextChangeNotification(h).is_ok();
            post();
            if !more {
                break;
            }
        }
        let _ = FindCloseChangeNotification(h);
    });
    Some(kept)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub folder: bool,
}

/// Files and folders under the user's profile whose name contains every word of `query`.
pub fn search(query: &str, max: usize) -> Result<Vec<Hit>> {
    let Some((home, names)) = home().zip(names(query)) else { return Ok(vec![]) };
    find(&home, &names, max)
}
/// The same everywhere else, for those who let Windows index more than their own folders. A disk it does not index has
/// nothing to say, and says so at once.
pub fn elsewhere(query: &str, max: usize) -> Vec<Hit> {
    let Some((home, names)) = home().zip(names(query)) else { return vec![] };
    let filter = format!("{names} AND NOT System.ItemPathDisplay:~<\"{home}\\\"");
    let mut out = vec![];
    for disk in crate::stats::fixed() {
        if out.len() < max {
            out.extend(find(&format!("{disk}:\\"), &filter, max - out.len()).unwrap_or_default());
        }
    }
    out
}

/// What programs keep for themselves, and shortcuts to apps, which are found as apps.
const OF_NO_USE: [&str; 5] = [r"\appdata\", r"\start menu\", r"\node_modules\", r"\.git\", r"\__pycache__\"];
fn of_use(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    !path.is_empty() && !OF_NO_USE.iter().any(|p| path.contains(p))
}

fn home() -> Option<String> {
    std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty())
}
/// What was typed, without the signs that mean something in a question.
fn words(query: &str) -> impl Iterator<Item = String> + '_ {
    query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':', '\0'], "")).filter(|w| !w.is_empty())
}
/// The question to the index: every word somewhere in the name.
fn names(query: &str) -> Option<String> {
    let names = words(query).map(|w| format!("System.FileName:~=\"{w}\"")).collect::<Vec<_>>().join(" AND ");
    (!names.is_empty()).then_some(names)
}
fn find(dir: &str, filter: &str, max: usize) -> Result<Vec<Hit>> {
    let o = QueryOptions::new()?;
    o.SetFolderDepth(FolderDepth::Deep)?;
    o.SetIndexerOption(IndexerOption::OnlyUseIndexer)?;
    o.SetUserSearchFilter(&HSTRING::from(filter))?;
    let sort = o.SortOrder()?;
    sort.Clear()?;
    sort.Append(&SortEntry { PropertyName: h!("System.DateModified").clone(), AscendingOrder: false })?;
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir))?.join()?;
    // More than needed, as the folders of programs can fill the first ones.
    let items = dir.CreateItemQueryWithOptions(&o)?.GetItemsAsync(0, 4 * max as u32)?.join()?;
    Ok(items
        .into_iter()
        .filter_map(|i| Some(Hit { name: i.Name().ok()?.to_string(), path: i.Path().ok()?.to_string(), folder: i.IsOfType(StorageItemTypes::Folder).unwrap_or(false) }))
        .filter(|h| of_use(&h.path))
        .take(max)
        .collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn watches_a_folder_until_nobody_wants_to_know() {
        use std::sync::mpsc::{channel, RecvTimeoutError};
        let dir = std::env::temp_dir().join(format!("smooth-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = channel();
        let watch = super::watch(&dir, move || tx.send(()).unwrap_or_default());
        // It takes a moment until somebody looks.
        let heard = (0..100).any(|i| {
            std::fs::write(dir.join("a.json"), i.to_string()).unwrap();
            rx.recv_timeout(std::time::Duration::from_millis(100)).is_ok()
        });
        assert!(heard);
        drop(watch);
        // The thread has gone, and what it had to tell with it.
        let end = std::iter::repeat_with(|| rx.recv_timeout(std::time::Duration::from_secs(20))).find_map(|r| r.err());
        assert_eq!(end, Some(RecvTimeoutError::Disconnected));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn leaves_out_what_programs_keep_for_themselves() {
        for p in [r"D:\app\node_modules\.bin\tsc.cmd", r"C:\Users\me\AppData\Local\Temp\x.txt", r"C:\repo\.git\HEAD", r"C:\py\__pycache__\a.pyc", ""] {
            assert!(!super::of_use(p), "{p}");
        }
        assert!([r"C:\Users\me\Desktop\.gitignore", r"C:\Users\me\Documents\node_modules.txt"].iter().all(|p| super::of_use(p)));
    }
}

// --- The folder panel: what is in a folder, where the usual places are, and changes to files. ---
use crate::util::{reg_text, take, text, to_local};
use smooth_core::files::Item;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::UI::Shell::*;

/// What is in a folder: files and folders alike, hidden ones included.
pub fn list(dir: &str) -> Result<Vec<Item>> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir)? {
        let Ok(e) = e else { continue };
        let Ok(m) = e.metadata() else { continue };
        let name = e.file_name().to_string_lossy().into_owned();
        out.push(Item {
            path: e.path().to_string_lossy().into_owned(),
            name,
            folder: m.is_dir(),
            size: if m.is_dir() { 0 } else { m.len() },
            modified: m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| to_local(d.as_secs() as i64)).unwrap_or(0),
            hidden: m.file_attributes() & 2 != 0,
        });
    }
    Ok(out)
}

/// A usual folder of Windows, by a name of our own.
pub fn known(which: &str) -> Option<String> {
    let id = match which {
        "home" => &FOLDERID_Profile,
        "desktop" => &FOLDERID_Desktop,
        "documents" => &FOLDERID_Documents,
        "downloads" => &FOLDERID_Downloads,
        "pictures" => &FOLDERID_Pictures,
        "music" => &FOLDERID_Music,
        "videos" => &FOLDERID_Videos,
        _ => return None,
    };
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(take).filter(|p| !p.is_empty()) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drive {
    pub path: String,
    /// Letter, as `C`.
    pub letter: char,
    pub label: String,
    pub total: u64,
    pub free: u64,
    pub removable: bool,
}

/// Fixed and removable drives that are ready to be used.
pub fn drives() -> Vec<Drive> {
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let mut out = vec![];
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = char::from(b'A' + i as u8);
        let path = format!("{letter}:\\");
        let kind = unsafe { GetDriveTypeW(&HSTRING::from(&path)) };
        if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
            continue;
        }
        let (mut total, mut free) = (0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(&HSTRING::from(&path), None, Some(&mut total), Some(&mut free)) }.is_err() {
            // An empty card reader is not a place to go.
            continue;
        }
        let mut buf = [0u16; 261];
        let label = unsafe { GetVolumeInformationW(&HSTRING::from(&path), Some(&mut buf), None, None, None, None) }.map(|_| text(&buf)).unwrap_or_default();
        out.push(Drive { path, letter, label, total, free, removable: kind == DRIVE_REMOVABLE });
    }
    out
}

/// Characters that cannot be part of a name in Windows.
fn bad_name(c: char) -> bool {
    matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

fn base(path: &str) -> String {
    Path::new(path).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
}

fn taken(dir: &str) -> Vec<String> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        for e in std::fs::read_dir(src)? {
            let e = e?;
            copy_tree(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(src, dst).map(|_| ())
    }
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    norm(a) == norm(b)
}

/// Make a folder in `dir`; the name is made unique when it is taken already.
pub fn make_dir(dir: &str, name: &str) -> std::result::Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().any(bad_name) {
        return Err(smooth_core::i18n::tr("That is not a name for a folder").into());
    }
    let name = smooth_core::files::unique_name(name, "", &taken(dir));
    let path = smooth_core::files::join(dir, &name);
    std::fs::create_dir(&path).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Rename one thing, keeping it in its folder.
pub fn rename(path: &str, new_name: &str) -> std::result::Result<String, String> {
    let new_name = new_name.trim();
    if new_name.is_empty() || new_name.chars().any(bad_name) {
        return Err(smooth_core::i18n::tr("That is not a name for a file").into());
    }
    let old = Path::new(path);
    let Some(dir) = old.parent() else { return Err(smooth_core::i18n::tr("That did not work").into()) };
    let to = dir.join(new_name);
    if old.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(new_name)) {
        return Ok(path.into());
    }
    if to.exists() {
        return Err(smooth_core::i18n::tr("Something with that name is already there").into());
    }
    std::fs::rename(old, &to).map_err(|e| e.to_string())?;
    Ok(to.to_string_lossy().into_owned())
}

fn transfer(paths: &[String], dest: &str, cut: bool) -> std::result::Result<(), String> {
    let dest_dir = Path::new(dest);
    if !dest_dir.is_dir() {
        return Err(smooth_core::i18n::tr("That folder is no longer there").into());
    }
    for p in paths {
        let src = Path::new(p);
        if !src.exists() {
            return Err(format!("{}: {}", base(p), smooth_core::i18n::tr("It is no longer there")));
        }
        if src.is_dir() && dest_dir.starts_with(src) {
            continue;
        }
        let name = if cut && !same_dir(src.parent().unwrap_or(Path::new("")), dest_dir) && !dest_dir.join(base(p)).exists() {
            base(p)
        } else {
            let mut list = taken(dest);
            if cut && same_dir(src.parent().unwrap_or(Path::new("")), dest_dir) {
                // Moving a thing onto its own folder changes nothing.
                continue;
            }
            let old = base(p);
            let (stem, ext) = match old.rsplit_once('.') {
                Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
                _ => (old.clone(), String::new()),
            };
            list.push(old);
            smooth_core::files::unique_name(&stem, &ext, &list)
        };
        let to = dest_dir.join(&name);
        if cut {
            if std::fs::rename(src, &to).is_err() {
                // Another drive: copy, then take the original away.
                copy_tree(src, &to).map_err(|e| format!("{name}: {e}"))?;
                if src.is_dir() {
                    std::fs::remove_dir_all(src).map_err(|e| format!("{name}: {e}"))?;
                } else {
                    std::fs::remove_file(src).map_err(|e| format!("{name}: {e}"))?;
                }
            }
        } else {
            copy_tree(src, &to).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(())
}

/// Copy things into a folder; a name that is used already gets a number.
pub fn copy_into(paths: &[String], dest: &str) -> std::result::Result<(), String> {
    transfer(paths, dest, false)
}
/// Move things into a folder; a name that is used already gets a number.
pub fn move_into(paths: &[String], dest: &str) -> std::result::Result<(), String> {
    transfer(paths, dest, true)
}

/// Put things into the Recycle Bin, or remove them for good. Folders go with everything in them.
pub fn delete(paths: &[String], permanent: bool) -> std::result::Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    if !permanent {
        let list: Vec<String> = paths.iter().filter(|p| Path::new(p).exists()).cloned().collect();
        if list.is_empty() {
            return Ok(());
        }
        // SHFileOperationW wants a thread of its own with a single-threaded apartment.
        let r = std::thread::Builder::new()
            .name("recycle".into())
            .stack_size(512 * 1024)
            .spawn(move || unsafe {
                use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let mut from: Vec<u16> = vec![];
                for p in &list {
                    from.extend(p.encode_utf16());
                    from.push(0);
                }
                from.push(0);
                let mut op = SHFILEOPSTRUCTW {
                    wFunc: FO_DELETE,
                    pFrom: windows::core::PCWSTR(from.as_ptr()),
                    fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_NOERRORUI.0 | FOF_SILENT.0) as u16,
                    ..Default::default()
                };
                let code = SHFileOperationW(&mut op);
                let aborted = op.fAnyOperationsAborted.as_bool();
                CoUninitialize();
                if code == 0 && !aborted {
                    Ok(())
                } else {
                    Err(code)
                }
            })
            .map_err(|e| e.to_string())?
            .join();
        return match r {
            Ok(Ok(())) => Ok(()),
            _ => Err(smooth_core::i18n::tr("Windows did not allow it").into()),
        };
    }
    for p in paths {
        let path = Path::new(p);
        if path.is_dir() {
            std::fs::remove_dir_all(path).map_err(|e| format!("{}: {e}", base(p)))?;
        } else if path.exists() {
            std::fs::remove_file(path).map_err(|e| format!("{}: {e}", base(p)))?;
        }
    }
    Ok(())
}

/// What Windows says about itself, for the settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub windows: String,
    pub edition: String,
    pub version: String,
    pub build: String,
    pub computer: String,
    pub cpu: String,
    pub ram_total_mb: u64,
    pub ram_free_mb: u64,
}

pub fn about() -> About {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    unsafe {
        let _ = GlobalMemoryStatusEx(&mut m);
    }
    let mut windows = reg_text(HKEY_LOCAL_MACHINE, key, "ProductName").unwrap_or_default();
    let edition = reg_text(HKEY_LOCAL_MACHINE, key, "EditionID").unwrap_or_default();
    // Windows 11 still calls itself "Windows 10" in this value.
    if crate::util::win11() && windows.starts_with("Windows 10") {
        windows = windows.replacen("Windows 10", "Windows 11", 1);
    }
    let build = reg_text(HKEY_LOCAL_MACHINE, key, "CurrentBuildNumber").unwrap_or_default();
    let ubr = crate::util::reg_u32(HKEY_LOCAL_MACHINE, key, "UBR").unwrap_or(0);
    About {
        windows,
        edition,
        version: reg_text(HKEY_LOCAL_MACHINE, key, "DisplayVersion").unwrap_or_default(),
        build: if build.is_empty() { String::new() } else { format!("{build}.{ubr}") },
        computer: std::env::var("COMPUTERNAME").unwrap_or_default(),
        cpu: reg_text(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default().trim().to_string(),
        ram_total_mb: m.ullTotalPhys / (1024 * 1024),
        ram_free_mb: m.ullAvailPhys / (1024 * 1024),
    }
}
