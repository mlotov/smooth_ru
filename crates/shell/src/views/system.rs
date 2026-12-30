//! The settings of Windows, inside Smooth. Every control changes something at once.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::i18n::{long_date, plural, tr};
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 920.0;
pub const H: f32 = 640.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: SysPage) -> (char, &'static str) {
    match p {
        SysPage::Home => (g::SETTINGS, tr("All settings")),
        SysPage::Control => (g::SETTINGS, tr("Control Panel")),
        SysPage::Personalisation => (g::BRUSH, tr("Personalisation")),
        SysPage::System => (g::INFO, tr("System")),
        SysPage::Explorer => (g::FOLDER, tr("Explorer")),
        SysPage::Devices => (g::KEYBOARD, tr("Mouse and keyboard")),
        SysPage::Network => (g::WIFI[4], tr("Network and internet")),
        SysPage::Apps => (g::APPS, tr("Apps")),
        SysPage::Accounts => (g::PERSON, tr("Accounts")),
        SysPage::Language => (g::GLOBE, tr("Time and language")),
        SysPage::Accessibility => (g::ACCESS, tr("Accessibility")),
        SysPage::Privacy => (g::SHIELD, tr("Privacy")),
    }
}

/// The name of a section, for the title of the window.
pub fn title(p: SysPage) -> &'static str {
    page(p).1
}

#[allow(dead_code)]
fn searching(st: &State) -> bool {
    !st.draft(Field::SysSearch).trim().is_empty()
}

pub fn draw(ui: &mut Ui, p: SysPage) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    ui.p.icon(g::SETTINGS, top.cut_left(22.0).center(20.0, 20.0), 16.0, c.accent);
    top.cut_left(10.0);
    ui.text(tr("Windows settings"), top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    for x in SysPage::ALL {
        let r = nav.cut_top(38.0).inset(0.0, 1.0);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::System(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    if matches!(p, SysPage::Home | SysPage::Apps) {
        a.cut_top(4.0);
        let sr = a.cut_top(36.0);
        let hint = if p == SysPage::Apps { tr("Search apps") } else { tr("Search settings") };
        ui.field(sr, Field::SysSearch, hint, Some(g::SEARCH), 13.0);
        a.cut_top(8.0);
    }
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: SysPage) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn info(&mut self, title: &str, sub: &str) {
        let _ = self.row(title, sub, 0.0);
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 68.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    /// A row with one or two buttons on the right.
    fn actions(&mut self, title: &str, sub: &str, a: (&str, Act), b: Option<(&str, Act)>) {
        let wa = self.ui.p.measure(a.0, 13.0, 600) + 28.0;
        let wb = b.as_ref().map_or(0.0, |x| self.ui.p.measure(x.0, 13.0, 600) + 28.0 + 8.0);
        let w = wa + wb;
        let Some(q) = self.row(title, sub, w) else { return };
        let mut x = q.right();
        if let Some((label, act)) = b {
            let bw = self.ui.p.measure(label, 13.0, 600) + 28.0;
            x -= bw;
            self.ui.button(rect(x, q.cy() - 16.0, bw, 32.0), None, label, Kind::Normal, act).detail = title.into();
            x -= 8.0;
        }
        x -= wa;
        let kind = if wb > 0.0 { Kind::Quiet } else { Kind::Normal };
        self.ui.button(rect(x, q.cy() - 16.0, wa, 32.0), None, a.0, kind, a.1).detail = title.into();
    }
    fn slider_row(&mut self, title: &str, sub: &str, value: f32, slide: Slide, shown: &str) {
        let tw = 54.0;
        if let Some(q) = self.row(title, sub, 210.0 + tw + 8.0) {
            let r = rect(q.right() - tw - 8.0 - 200.0, q.cy() - 13.0, 200.0, 26.0);
            self.ui.slider(r, value.clamp(0.0, 1.0), None, title, slide);
            self.ui.right(shown, rect(q.right() - tw, q.y, tw, q.h), 12.5, 400, self.ui.c.text);
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

fn rows(l: &mut List, p: SysPage) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    let ws = st.winset;
    match p {
        SysPage::Home => {
            let q = st.draft(Field::SysSearch).trim().to_string();
            l.note(tr("Changes here are applied to Windows at once. There is no need to leave Smooth."));
            let mut any = false;
            for x in SysPage::ALL.into_iter().filter(|x| *x != SysPage::Home) {
                let (_, name) = page(x);
                let fits = q.is_empty() || smooth_core::search::score(&q, name).is_some() || smooth_core::search::score(&q, desc(x)).is_some();
                if !fits {
                    continue;
                }
                any = true;
                l.button(name, desc(x), tr("Open"), Act::Open(What::System(x)));
            }
            if !any {
                l.info(tr("Nothing found"), &q);
            }
        }
        SysPage::Control => {
            l.section(tr("System and Security"));
            l.button(tr("System"), tr("Windows, computer, memory, screens, power plans"), tr("Open"), Act::Open(What::System(SysPage::System)));
            l.button(tr("Windows Update"), tr("Windows Update"), tr("Open in Windows"), Act::Url("ms-settings:windowsupdate".into()));
            l.section(tr("Network and Internet"));
            l.button(tr("Network and internet"), tr("Wi-Fi, Bluetooth, connection"), tr("Open"), Act::Open(What::System(SysPage::Network)));
            l.section(tr("Hardware and Sound"));
            l.button(tr("Mouse and keyboard"), tr("Mouse speed, double click, keyboard repeat, sound"), tr("Open"), Act::Open(What::System(SysPage::Devices)));
            l.button(tr("Display"), tr("Screens"), tr("Open in Windows"), Act::Url("ms-settings:display".into()));
            l.button(tr("Sound devices and volume"), tr("Output, microphone and the volume of each program"), tr("Open in Windows"), Act::Url("ms-settings:sound".into()));
            l.button(tr("Printers and scanners"), tr("Printers and scanners"), tr("Open in Windows"), Act::Url("ms-settings:printers".into()));
            l.section(tr("Programs"));
            l.button(tr("Apps"), tr("Installed apps and how to remove them"), tr("Open"), Act::Open(What::System(SysPage::Apps)));
            l.section(tr("User Accounts"));
            l.button(tr("Accounts"), tr("User, computer, start with Windows"), tr("Open"), Act::Open(What::System(SysPage::Accounts)));
            l.section(tr("Appearance and Personalisation"));
            l.button(tr("Personalisation"), tr("Dark mode, transparency, theme of Smooth"), tr("Open"), Act::Open(What::System(SysPage::Personalisation)));
            l.section(tr("Clock and Region"));
            l.button(tr("Time and language"), tr("Time, clock, language, keyboard layouts"), tr("Open"), Act::Open(What::System(SysPage::Language)));
            l.section(tr("Ease of Access"));
            l.button(tr("Accessibility"), tr("Animations, size of the interface"), tr("Open"), Act::Open(What::System(SysPage::Accessibility)));
            l.section(tr("Privacy"));
            l.button(tr("Privacy and security"), tr("What Smooth remembers and what it sends"), tr("Open"), Act::Open(What::System(SysPage::Privacy)));
            l.section(tr("Night light"));
            l.button(tr("Night light"), tr("Night light"), tr("Open in Windows"), Act::Url("ms-settings:nightlight".into()));
        }
        SysPage::Personalisation => {
            l.section(tr("Windows"));
            l.switch(tr("Dark mode"), tr("Apps of Windows: Explorer, Settings and the taskbar"), ws.dark, Act::Win(WinSet::Dark));
            l.switch(tr("Transparency effects"), tr("Blur behind the Start menu and other windows of Windows"), ws.transparency, Act::Win(WinSet::Transparency));
            l.section("Smooth");
            l.pick(
                tr("Theme"),
                tr("How the glass of Smooth is coloured"),
                picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto),
            );
            l.toggle(tr("Colour all windows"), tr("Title bars, Explorer and Settings follow the theme of Smooth"), cfg.look.all_windows, |c| c.look.all_windows ^= true);
        }
        SysPage::System => {
            let a = &st.about;
            l.section(tr("This PC"));
            l.info(tr("Windows"), &[a.windows.as_str(), a.version.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" "));
            l.info(tr("Build"), &a.build);
            l.info(tr("Computer"), &a.computer);
            l.info(tr("User"), &st.user);
            l.info(tr("Processor"), &a.cpu);
            l.info(tr("Memory"), &format!("{} {} / {}", bytes(a.ram_free_mb << 20), tr("free"), bytes(a.ram_total_mb << 20)));
            let mons = smooth_platform::util::monitors();
            let text = mons.iter().map(|m| format!("{}×{} · {}%", m.w, m.h, (m.scale * 100.0).round() as u32)).collect::<Vec<_>>().join(", ");
            l.info(tr("Screens"), &format!("{} · {}", plural(mons.len() as u64, "screen", "screens"), text));
            l.section(tr("Power"));
            for plan in &st.plans {
                let id = plan.id;
                let sub = if plan.active { tr("In use") } else { "" };
                l.button(&plan.name, sub, if plan.active { tr("In use") } else { tr("Use") }, Act::Plan(id));
            }
            l.section(tr("Tools"));
            l.button(tr("Task Manager"), tr("Processes, memory and startup"), tr("Open"), Act::Url("taskmgr.exe".into()));
            l.button(tr("Restart Explorer"), tr("Applies changes of the taskbar and of file names"), tr("Restart"), Act::RestartExplorer);
        }
        SysPage::Explorer => {
            l.section(tr("What Explorer shows"));
            l.switch(tr("Hidden files"), tr("Files that programs mark as hidden"), ws.hidden_files, Act::Win(WinSet::HiddenFiles));
            l.switch(tr("Protected system files"), tr("Files of Windows itself, normally out of sight"), ws.system_files, Act::Win(WinSet::SystemFiles));
            l.switch(tr("File name extensions"), tr("report.txt instead of report"), ws.extensions, Act::Win(WinSet::Extensions));
            l.note(tr("Explorer windows that are open change at once, or when they are opened again. The Files panel of Smooth follows these switches too."));
            l.button(tr("Restart Explorer"), tr("If an open window did not pick up the change"), tr("Restart"), Act::RestartExplorer);
        }
        SysPage::Devices => {
            l.section(tr("Mouse"));
            l.slider_row(
                tr("Pointer speed"),
                tr("How far the pointer moves for the same hand movement"),
                (ws.mouse_speed.saturating_sub(1)) as f32 / 19.0,
                Slide::MouseSpeed,
                &ws.mouse_speed.to_string(),
            );
            l.slider_row(
                tr("Double-click speed"),
                tr("The longest pause between two clicks that still counts as a double click"),
                (ws.double_click.saturating_sub(200)) as f32 / 700.0,
                Slide::DoubleClick,
                &format!("{} ms", ws.double_click),
            );
            l.section(tr("Keyboard"));
            l.slider_row(tr("Repeat delay"), tr("How long a key waits before it repeats while held"), ws.repeat_delay as f32 / 3.0, Slide::RepeatDelay, &ws.repeat_delay.to_string());
            l.slider_row(tr("Repeat speed"), tr("How fast a held key repeats"), ws.repeat_speed as f32 / 31.0, Slide::RepeatSpeed, &ws.repeat_speed.to_string());
            l.section(tr("Sound"));
            l.button(tr("Sound devices and volume"), tr("Output, microphone and the volume of each program"), tr("Open"), Act::Open(What::Quick(Quick::Sound)));
        }
        SysPage::Network => {
            l.section(tr("Status"));
            let name = if st.net.online && !st.net.name.is_empty() { st.net.name.clone() } else { tr("Not connected").to_string() };
            l.info(tr("Connection"), &name);
            l.switch(tr("Wi-Fi"), tr("Wireless networks"), st.net.wifi.unwrap_or(false), Act::Wifi(!st.net.wifi.unwrap_or(false)));
            l.switch(tr("Bluetooth"), tr("Devices near this computer"), st.net.bluetooth.unwrap_or(false), Act::Bluetooth(!st.net.bluetooth.unwrap_or(false)));
            l.button(tr("Wi-Fi networks"), tr("Join a network; the password is asked only when it is needed"), tr("Open"), Act::Open(What::Quick(Quick::Wifi)));
            l.button(tr("Bluetooth devices"), tr("Connected devices and their batteries"), tr("Open"), Act::Open(What::Quick(Quick::Bluetooth)));
            l.button(tr("Sound and notifications"), tr("What Windows tells about the network"), tr("Open"), Act::Open(What::Quick(Quick::Main)));
        }
        SysPage::Apps => {
            let q = st.draft(Field::SysSearch).trim().to_string();
            let apps: Vec<_> = st.apps.iter().filter(|a| smooth_core::files::matches(&a.name, &q)).collect();
            let n = apps.len();
            l.section(&plural(n as u64, "app installed", "apps installed"));
            if apps.is_empty() {
                l.info(tr("Nothing found"), &q);
            }
            for a in apps {
                let id = a.id.clone();
                let sub = if a.id.starts_with("steam:") { "Steam".to_string() } else { a.target.clone() };
                let sub = if sub.eq_ignore_ascii_case(&a.name) { String::new() } else { sub };
                let gone = if matches!(a.remove, smooth_core::removal::Remove::No) { None } else { Some((tr("Uninstall…"), Act::Open(What::Menu(Menu::Uninstall(id.clone()))))) };
                l.actions(&a.name, &sub, (tr("Open"), Act::Launch(id)), gone);
            }
        }
        SysPage::Accounts => {
            l.section(tr("Windows"));
            l.info(tr("User"), &st.user);
            l.info(tr("Computer"), &st.about.computer);
            l.section("Smooth");
            l.field(tr("What to call you"), tr("Shown on Start and in the greeting"), Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.switch(tr("Start with Windows"), tr("Starts Smooth when you sign in"), st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
        }
        SysPage::Language => {
            l.section(tr("Time"));
            let minutes = st.now.rem_euclid(86400) / 60;
            l.info(tr("Now"), &format!("{}, {}", long_date(st.today()), st.clock(minutes)));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.pick(
                tr("First day of the week"),
                "",
                picks!(cfg.general.week, general.week; tr("Automatic") => Week::Auto, tr("Monday") => Week::Monday, tr("Saturday") => Week::Saturday, tr("Sunday") => Week::Sunday),
            );
            l.section(tr("Language"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |x| x.name());
            let widest = all.iter().map(|x| x.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language of Smooth"), "", label, widest, Menu::Language);
            let size = st.size.unwrap_or(cfg.general.size);
            l.slider_row(tr("Size"), "", (size - General::SIZE_MIN) / (General::SIZE_MAX - General::SIZE_MIN), Slide::Size, &format!("{size}%"));
            l.section(tr("Keyboard layouts"));
            l.button(tr("Next layout"), tr("Switches the layout of the window in front"), tr("Switch"), Act::NextLayout);
            for l2 in &st.keyboard.layouts {
                let sub = if l2.id == st.keyboard.id { tr("In use") } else { "" };
                l.info(&l2.name, sub);
            }
        }
        SysPage::Accessibility => {
            l.section(tr("Seeing and moving"));
            l.switch(tr("Show animations"), tr("Windows animations, and the movement in Smooth"), ws.animations, Act::Win(WinSet::Animations));
            if !ws.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
            let size = st.size.unwrap_or(cfg.general.size);
            l.slider_row(tr("Size"), tr("Scales the bar, panels and text of Smooth"), (size - General::SIZE_MIN) / (General::SIZE_MAX - General::SIZE_MIN), Slide::Size, &format!("{size}%"));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.note(tr("Smooth follows the reduced motion setting of Windows, and the pointer and keyboard speeds are under Mouse and keyboard."));
        }
        SysPage::Privacy => {
            l.section("Smooth");
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.button(tr("Your data"), tr("Settings, notes, clipboard and screen time on this PC"), tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
        }
    }
}

fn desc(p: SysPage) -> &'static str {
    match p {
        SysPage::Home => "",
        SysPage::Control => tr("Classic settings of Windows"),
        SysPage::Personalisation => tr("Dark mode, transparency, theme of Smooth"),
        SysPage::System => tr("Windows, computer, memory, screens, power plans"),
        SysPage::Explorer => tr("Hidden files, file name extensions"),
        SysPage::Devices => tr("Mouse speed, double click, keyboard repeat, sound"),
        SysPage::Network => tr("Wi-Fi, Bluetooth, connection"),
        SysPage::Apps => tr("Installed apps and how to remove them"),
        SysPage::Accounts => tr("User, computer, start with Windows"),
        SysPage::Language => tr("Time, clock, language, keyboard layouts"),
        SysPage::Accessibility => tr("Animations, size of the interface"),
        SysPage::Privacy => tr("What Smooth remembers and what it sends"),
    }
}
