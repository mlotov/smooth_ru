//! Settings of Windows that can be read and changed without administrator rights:
//! colours and effects, what Explorer shows, and how the mouse and the keyboard feel.
use windows::core::{BOOL, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::WindowsAndMessaging::*;

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowsSettings {
    /// Apps of Windows in the dark, as Smooth.
    pub dark: bool,
    pub transparency: bool,
    pub animations: bool,
    /// Explorer shows hidden files.
    pub hidden_files: bool,
    /// Explorer shows the files of Windows itself.
    pub system_files: bool,
    /// Explorer shows extensions: `report.txt`, not `report`.
    pub extensions: bool,
    /// 1 (slowest) to 20 (fastest).
    pub mouse_speed: u32,
    /// Milliseconds before a second click counts as a double click.
    pub double_click: u32,
    /// 0 to 3: how long a key waits before it repeats.
    pub repeat_delay: u32,
    /// 0 (slowest) to 31 (fastest).
    pub repeat_speed: u32,
}

fn get(action: SYSTEM_PARAMETERS_INFO_ACTION, default: u32) -> u32 {
    let mut v = default;
    unsafe {
        let _ = SystemParametersInfoW(action, 0, Some(&mut v as *mut u32 as *mut _), Default::default());
    }
    v
}

pub fn settings() -> WindowsSettings {
    let hidden = crate::util::reg_u32(HKEY_CURRENT_USER, ADVANCED, "Hidden").unwrap_or(0);
    let mut anim = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default());
    }
    WindowsSettings {
        dark: crate::util::reg_u32(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme") == Some(0),
        transparency: crate::util::reg_u32(HKEY_CURRENT_USER, PERSONALIZE, "EnableTransparency") != Some(0),
        animations: anim.as_bool(),
        hidden_files: hidden & 1 != 0,
        system_files: hidden & 2 != 0,
        extensions: crate::util::reg_u32(HKEY_CURRENT_USER, ADVANCED, "HideFileExt").unwrap_or(1) == 0,
        mouse_speed: get(SPI_GETMOUSESPEED, 10).clamp(1, 20),
        double_click: unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }.clamp(200, 900),
        repeat_delay: get(SPI_GETKEYBOARDDELAY, 1).clamp(0, 3),
        repeat_speed: get(SPI_GETKEYBOARDSPEED, 31).clamp(0, 31),
    }
}

fn broadcast(what: &str) {
    unsafe {
        let p = HSTRING::from(what);
        let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(p.as_ptr() as isize), SMTO_ABORTIFHUNG, 1500, None);
    }
}

/// Dark or light apps of Windows: Explorer, Settings and the taskbar follow it.
pub fn set_dark(dark: bool) {
    let v = if dark { 0 } else { 1 };
    let _ = crate::util::reg_set_u32(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme", v);
    let _ = crate::util::reg_set_u32(HKEY_CURRENT_USER, PERSONALIZE, "SystemUsesLightTheme", v);
    broadcast("ImmersiveColorSet");
}

pub fn set_transparency(on: bool) {
    let _ = crate::util::reg_set_u32(HKEY_CURRENT_USER, PERSONALIZE, "EnableTransparency", on as u32);
    broadcast("ImmersiveColorSet");
}

pub fn set_animations(on: bool) {
    let flags = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, on as u32, None, flags);
    }
}

fn set_hidden_bit(bit: u32, on: bool) {
    let cur = crate::util::reg_u32(HKEY_CURRENT_USER, ADVANCED, "Hidden").unwrap_or(0);
    let want = if on { cur | bit } else { cur & !bit };
    let _ = crate::util::reg_set_u32(HKEY_CURRENT_USER, ADVANCED, "Hidden", want);
    notify_explorer();
}
/// Explorer shows hidden files.
pub fn set_hidden_files(on: bool) {
    set_hidden_bit(1, on);
}
/// Explorer shows the files of Windows itself.
pub fn set_system_files(on: bool) {
    set_hidden_bit(2, on);
}
/// Explorer shows extensions of files.
pub fn set_extensions(on: bool) {
    let _ = crate::util::reg_set_u32(HKEY_CURRENT_USER, ADVANCED, "HideFileExt", (!on) as u32);
    notify_explorer();
}

fn notify_explorer() {
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    broadcast("Environment");
}

pub fn set_mouse_speed(speed: u32) {
    let speed = speed.clamp(1, 20);
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETMOUSESPEED, 0, Some(speed as usize as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }
}

pub fn set_double_click(ms: u32) {
    let ms = ms.clamp(200, 900);
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETDOUBLECLICKTIME, ms, None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }
}

pub fn set_repeat_delay(delay: u32) {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETKEYBOARDDELAY, delay.min(3), None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }
}

pub fn set_repeat_speed(speed: u32) {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETKEYBOARDSPEED, speed.min(31), None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }
}
