//! What Smooth lends to other windows: coloured title bars and borders, and the dark or light
//! mode of the apps of Windows.
use std::sync::Mutex;
use windows::core::{BOOL, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Colours of a title bar, as `0xrrggbb`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub dark: bool,
    pub caption: u32,
    pub text: u32,
    pub border: u32,
}

/// The style each window got last, so that only changed ones are told again.
static APPLIED: Mutex<Vec<(isize, Style)>> = Mutex::new(Vec::new());
/// The app theme of Windows before Smooth changed it.
static APPS_LIGHT: Mutex<Option<u32>> = Mutex::new(None);

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
/// `DWMWA_COLOR_DEFAULT`: let Windows pick.
const DEFAULT: u32 = 0xFFFF_FFFF;

fn colorref(rgb: u32) -> u32 {
    let (r, g, b) = ((rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255);
    (b << 16) | (g << 8) | r
}

unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL {
    unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
    true.into()
}

fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4);
    }
    v != 0
}

/// Visible top-level windows of other programs, with a title of their own.
fn windows() -> Vec<HWND> {
    let mut all: Vec<HWND> = Vec::with_capacity(128);
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut all as *mut _ as isize));
    }
    let me = unsafe { GetCurrentProcessId() };
    all.into_iter()
        .filter(|h| unsafe {
            if !IsWindowVisible(*h).as_bool() || cloaked(*h) {
                return false;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(*h, Some(&mut pid));
            if pid == me {
                return false;
            }
            let mut b = [0u16; 128];
            let n = GetClassNameW(*h, &mut b);
            let class = String::from_utf16_lossy(&b[..n.max(0) as usize]);
            if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return false;
            }
            GetWindowTextLengthW(*h) > 0
        })
        .collect()
}

fn paint(h: HWND, s: &Style) {
    unsafe {
        let dark = BOOL(s.dark as i32);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        for (attr, rgb) in [(DWMWA_CAPTION_COLOR, s.caption), (DWMWA_TEXT_COLOR, s.text), (DWMWA_BORDER_COLOR, s.border)] {
            let c = colorref(rgb);
            let _ = DwmSetWindowAttribute(h, attr, &c as *const _ as _, 4);
        }
    }
}

fn clear(h: HWND) {
    unsafe {
        for attr in [DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_BORDER_COLOR] {
            let c = DEFAULT;
            let _ = DwmSetWindowAttribute(h, attr, &c as *const _ as _, 4);
        }
        // Back to the mode the apps of Windows have.
        let light = crate::util::reg_u32(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme").unwrap_or(1);
        let dark = BOOL((light == 0) as i32);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
    }
}

/// Give every window the title bar of `style`. Cheap to call often: only windows without it are painted.
pub fn follow(style: &Style) {
    let mut applied = APPLIED.lock().unwrap();
    let live = windows();
    let mut seen: Vec<isize> = Vec::with_capacity(live.len());
    for h in live {
        let key = h.0 as isize;
        seen.push(key);
        if applied.iter().any(|(k, s)| *k == key && s == style) {
            continue;
        }
        paint(h, style);
        applied.retain(|(k, _)| *k != key);
        applied.push((key, *style));
    }
    applied.retain(|(k, _)| seen.contains(k));
}

/// Take back what `follow` did.
pub fn release() {
    let mut applied = APPLIED.lock().unwrap();
    if applied.is_empty() {
        return;
    }
    for (k, _) in applied.drain(..) {
        clear(hwnd(k));
    }
}

fn hwnd(h: isize) -> HWND {
    HWND(h as _)
}

fn broad() {
    unsafe {
        let p = HSTRING::from("ImmersiveColorSet");
        let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(p.as_ptr() as isize), SMTO_ABORTIFHUNG, 1500, None);
    }
}

/// Make the apps of Windows dark or light, or with `None` give back the choice the user had.
/// Explorer and Settings follow this one.
pub fn apps_theme(dark: Option<bool>) {
    let mut remembered = APPS_LIGHT.lock().unwrap();
    match dark {
        Some(d) => {
            let want = if d { 0 } else { 1 };
            let cur = crate::util::reg_u32(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme");
            if cur == Some(want) {
                return;
            }
            if remembered.is_none() {
                *remembered = Some(cur.unwrap_or(!want));
            }
            let _ = crate::util::reg_set_u32(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme", want);
            broad();
        }
        None => {
            if let Some(was) = remembered.take() {
                let _ = crate::util::reg_set_u32(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme", was);
                broad();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn colours_go_to_windows_in_its_own_order() {
        assert_eq!(super::colorref(0x112233), 0x00332211);
        assert_eq!(super::colorref(0x000000), 0);
        assert_eq!(super::colorref(0xffffff), 0x00ffffff);
    }
}
