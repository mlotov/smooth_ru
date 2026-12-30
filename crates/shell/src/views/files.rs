//! The file panel: places, drives, breadcrumbs, a folder of things, and what can be done with them.
use crate::state::*;
use crate::ui::*;
use smooth_core::files::{self as fl, Item, Sort};
use smooth_core::i18n::{plural, tr};
use smooth_core::{date, rect, Rect};

pub const W: f32 = 1000.0;
pub const H: f32 = 660.0;
const NAV: f32 = 190.0;
const DETAILS: f32 = 236.0;
const ROW: f32 = 36.0;
const TILE_W: f32 = 104.0;
const TILE_H: f32 = 92.0;

fn place_name(key: &str) -> &'static str {
    match key {
        "home" => tr("Home folder"),
        "desktop" => tr("Desktop"),
        "documents" => tr("Documents"),
        "downloads" => tr("Downloads"),
        "pictures" => tr("Pictures"),
        "music" => tr("Music"),
        "videos" => tr("Videos"),
        _ => tr("Folder"),
    }
}
fn place_glyph(key: &str) -> char {
    match key {
        "desktop" => g::SCREEN,
        "documents" => g::FILE,
        "downloads" => g::DOWNLOAD,
        "pictures" => g::PICTURE,
        "music" => g::HEADPHONES,
        "videos" => g::PLAY,
        _ => g::FOLDER,
    }
}

fn visible(st: &State) -> Vec<&Item> {
    let query = st.draft(Field::FileSearch);
    let show_hidden = st.winset.hidden_files;
    let show_system = st.winset.system_files;
    st.files.items.iter().filter(|i| (show_hidden || !i.hidden || show_system) && fl::matches(&i.name, query)).collect()
}

/// Sorted and filtered, as the list shows them.
fn listed(st: &State) -> Vec<Item> {
    let mut v: Vec<Item> = visible(st).into_iter().cloned().collect();
    fl::order(&mut v, st.files.sort, st.files.asc);
    v
}

fn grid_cols(w: f32) -> usize {
    ((w - 8.0) / TILE_W).floor().max(1.0) as usize
}

fn content_height(st: &State, w: f32) -> f32 {
    let n = listed(st).len();
    let h = if st.files.grid {
        let cols = grid_cols(w);
        n.div_ceil(cols) as f32 * TILE_H
    } else {
        n as f32 * ROW
    };
    h.max(90.0)
}

struct Slots {
    nav: Rect,
    top: Rect,
    row2: Rect,
    edit: Rect,
    list: Rect,
    details: Rect,
    foot: Rect,
}

fn slots(st: &State, area: Rect) -> Slots {
    let mut a = area.inset(14.0, 14.0);
    let nav = a.cut_left(NAV);
    let mut right = a.inset(16.0, 0.0);
    let top = right.cut_top(38.0);
    right.cut_top(6.0);
    let row2 = right.cut_top(34.0);
    right.cut_top(8.0);
    let edit = if st.files.editing.is_some() {
        let e = right.cut_top(36.0);
        right.cut_top(8.0);
        e
    } else {
        rect(right.x, right.y, right.w, 0.0)
    };
    let foot = right.cut_bottom(24.0);
    right.cut_bottom(6.0);
    let details = if st.files.details.is_some() {
        let d = right.cut_right(DETAILS);
        right.cut_right(12.0);
        d
    } else {
        rect(right.right(), right.y, 0.0, 0.0)
    };
    Slots { nav, top, row2, edit, list: right, details, foot }
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let area = ui.p.area();
    let sl = slots(st, area);
    nav(ui, sl.nav);
    ui.p.fill(rect(sl.nav.right() + 6.0, area.y + 30.0, 1.0, area.h - 60.0), 0.0, ui.c.line);
    top_row(ui, sl.top);
    second_row(ui, sl.row2);
    if let Some(edit) = &st.files.editing {
        edit_row(ui, sl.edit, edit.create);
    }
    if st.files.details.is_some() {
        details(ui, sl.details);
    }
    foot(ui, sl.foot);
    ui.out.body = Some((sl.list, content_height(st, sl.list.w)));
}

fn nav_spot(ui: &mut Ui, r: Rect, glyph: char, label: &str, sub: &str, path: &str, on: bool) {
    let c = ui.c;
    if on {
        ui.out.ring = Some((r, 10.0));
    }
    let s = ui.spot(r, label, 10.0, Act::Browse(path.into()));
    s.role = Role::Radio(on);
    let mut q = r.inset(10.0, 0.0);
    ui.p.icon(glyph, q.cut_left(18.0), 14.0, if on { c.accent } else { c.dim });
    q.cut_left(10.0);
    if sub.is_empty() {
        ui.text(label, q, 12.5, if on { 600 } else { 400 }, c.text);
    } else {
        ui.text(label, rect(q.x, q.y + 5.0, q.w, 18.0), 12.5, 400, c.text);
        ui.text(sub, rect(q.x, q.y + 23.0, q.w, 16.0), 11.0, 400, c.faint);
    }
}

fn section(ui: &Ui, a: &mut Rect, text: &str) {
    let r = a.cut_top(26.0);
    ui.text(text, r.inset(8.0, 0.0), 11.5, 600, ui.c.dim);
}

fn nav(ui: &mut Ui, a: Rect) {
    let st = ui.st;
    let c = ui.c;
    let mut a = a.inset(0.0, 4.0);
    let mut head = a.cut_top(38.0);
    ui.p.icon(g::FOLDER, head.cut_left(24.0).center(20.0, 20.0), 16.0, c.accent);
    head.cut_left(8.0);
    ui.text(tr("Files"), head, 15.0, 600, c.text);
    a.cut_top(4.0);
    section(ui, &mut a, tr("Folders"));
    let here = st.files.path.clone();
    for (key, path) in &st.files.places {
        let r = a.cut_top(34.0);
        let on = here.eq_ignore_ascii_case(path);
        nav_spot(ui, r, place_glyph(key), place_name(key), "", path, on);
    }
    section(ui, &mut a, tr("Quick access"));
    if st.cfg.files.pins.is_empty() {
        let r = a.cut_top(30.0);
        ui.text(tr("Right-click a folder to pin it here"), r.inset(8.0, 0.0), 11.5, 400, c.faint);
    }
    for p in &st.cfg.files.pins {
        let r = a.cut_top(34.0);
        let name = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.clone());
        let on = here.eq_ignore_ascii_case(p);
        nav_spot(ui, r, g::PIN, &name, "", p, on);
        if let Some(s) = ui.out.spots.last_mut() {
            s.alt = Act::FilePin(p.clone());
        }
    }
    section(ui, &mut a, tr("Drives"));
    for d in &st.files.drives {
        let label = format!("{} ({}:)", if d.label.is_empty() { tr("Local disk") } else { &d.label }, d.letter);
        let sub = format!("{} {}", bytes(d.free), tr("free"));
        let r = a.cut_top(44.0);
        let on = here.eq_ignore_ascii_case(&d.path);
        nav_spot(ui, r, if d.removable { g::PLACE } else { g::DISK }, &label, &sub, &d.path, on);
    }
}

fn top_row(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let c = ui.c;
    let mut r = r;
    let can_back = st.files.history.can_back();
    let can_fwd = st.files.history.can_forward();
    let mut b = r.cut_left(32.0).inset(3.0, 3.0);
    let s = ui.icon_button(b, g::BACK, tr("Back"), Act::FileBack);
    if !can_back {
        s.glow = None;
    }
    b = r.cut_left(32.0).inset(3.0, 3.0);
    let s = ui.icon_button(b, g::RIGHT, tr("Forward"), Act::FileForward);
    if !can_fwd {
        s.glow = None;
    }
    b = r.cut_left(32.0).inset(3.0, 3.0);
    ui.icon_button(b, g::UP, tr("Up"), Act::FileUp);
    r.cut_left(6.0);
    let search = r.cut_right(180.0);
    r.cut_right(8.0);
    ui.field(search, Field::FileSearch, tr("Search this folder"), Some(g::SEARCH), 13.0);
    // Breadcrumbs: as many of the last parts as fit.
    let crumbs = fl::crumbs(&st.files.path);
    let mut shown: Vec<(String, String)> = vec![];
    let mut w = 0.0;
    for (label, path) in crumbs.into_iter().rev() {
        let part = ui.p.measure(&label, 13.0, 400) + 22.0;
        if w + part > r.w {
            break;
        }
        w += part;
        shown.push((label, path));
    }
    shown.reverse();
    let mut x = r.x;
    let mut first = true;
    for (label, path) in shown {
        let lw = ui.p.measure(&label, 13.0, 400) + 12.0;
        if !first {
            ui.p.icon(g::RIGHT, rect(x, r.cy() - 6.0, 12.0, 12.0), 10.0, c.faint);
            x += 14.0;
        }
        first = false;
        let cr = rect(x, r.y, lw, r.h);
        ui.spot(cr, &label, 8.0, Act::Browse(path));
        ui.text(&label, cr, 13.0, 400, c.text);
        x += lw;
    }
}

fn sort_button(ui: &mut Ui, r: Rect, label: &str, by: Sort, cur: (Sort, bool)) {
    let on = cur.0 == by;
    let text = if on { format!("{label} {}", if cur.1 { "↑" } else { "↓" }) } else { label.to_string() };
    let w = ui.p.measure(&text, 12.0, 600) + 22.0;
    let br = rect(r.x, r.y + 3.0, w, 28.0);
    ui.button(br, None, &text, if on { Kind::Normal } else { Kind::Quiet }, Act::FileSort(by));
}

fn second_row(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let mut r = r;
    let b = r.cut_left(122.0).inset(0.0, 1.0);
    ui.button(b, Some(g::ADD), tr("New folder"), Kind::Normal, Act::FileNew);
    r.cut_left(8.0);
    if let Some(clip) = &st.files.clip {
        let label = if clip.cut { tr("Move here") } else { tr("Paste") };
        let b = r.cut_left(112.0).inset(0.0, 1.0);
        ui.button(b, Some(g::PASTE), label, Kind::Normal, Act::FilePaste);
        r.cut_left(8.0);
    }
    r.cut_left(8.0);
    let cur = (st.files.sort, st.files.asc);
    for (label, by) in [(tr("Name"), Sort::Name), (tr("Size"), Sort::Size), (tr("Modified"), Sort::Modified), (tr("Kind"), Sort::Kind)] {
        let w = ui.p.measure(label, 12.0, 600) + 30.0;
        sort_button(ui, r.cut_left(w), label, by, cur);
    }
    let toggle = r.cut_right(34.0).inset(3.0, 1.0);
    let glyph = if st.files.grid { g::FOLDER } else { g::APPS };
    ui.icon_button(toggle, glyph, if st.files.grid { tr("List") } else { tr("Icons") }, Act::FileView);
    let refresh = r.cut_right(34.0).inset(3.0, 1.0);
    ui.icon_button(refresh, g::RESTART, tr("Refresh"), Act::FileRefresh);
}

fn edit_row(ui: &mut Ui, r: Rect, create: bool) {
    let st = ui.st;
    let c = ui.c;
    let label = if create { tr("New folder") } else { tr("New name") };
    let lw = ui.p.measure(label, 13.0, 600) + 12.0;
    ui.text(label, rect(r.x, r.y, lw, r.h), 13.0, 600, c.dim);
    let fr = rect(r.x + lw, r.y + 2.0, (r.w - lw - 120.0).min(420.0), 32.0);
    ui.field(fr, Field::FileName, tr("Name"), None, 13.0);
    let ok = rect(fr.right() + 6.0, fr.y, 52.0, fr.h);
    ui.button(ok, None, tr("OK"), Kind::Primary, Act::Submit(Field::FileName));
    let no = rect(ok.right() + 6.0, fr.y, 60.0, fr.h);
    ui.button(no, None, tr("Cancel"), Kind::Quiet, Act::FileCancel);
    let _ = st;
}

fn details(ui: &mut Ui, d: Rect) {
    let c = ui.c;
    ui.p.fill(d, 16.0, c.card);
    let Some(item) = &ui.st.files.details else { return };
    let mut a = d.inset(14.0, 14.0);
    let pic = a.cut_top(96.0);
    let r = rect(pic.cx() - 40.0, pic.y + 4.0, 80.0, 80.0);
    if item.folder {
        ui.p.icon(g::FOLDER, r, 48.0, c.accent);
    } else {
        ui.picture(&IconRef::File(format!("preview:{}", item.path)), r);
    }
    a.cut_top(4.0);
    let nr = a.cut_top(40.0);
    ui.para(&item.name, rect(nr.x, nr.y, nr.w, 40.0), 13.5, c.text);
    a.cut_top(4.0);
    let kind = if item.folder { tr("Folder").to_string() } else { format!("{} {}", tr("File"), fl::kind(&item.name).to_uppercase()) };
    let sub = if item.folder { kind } else { format!("{} · {}", kind, bytes(item.size)) };
    ui.text(&sub, a.cut_top(18.0), 11.5, 400, c.dim);
    a.cut_top(4.0);
    if item.modified > 0 {
        ui.text(&date::stamp(item.modified), a.cut_top(18.0), 11.5, 400, c.faint);
    }
    a.cut_top(8.0);
    let path_h = ui.p.shared().measure(&item.path, 11.0, 400, Some(a.w)).1.min(64.0);
    ui.para(&item.path, rect(a.x, a.y, a.w, path_h), 11.0, c.faint);
    a.cut_top(path_h + 8.0);
    let button = |ui: &mut Ui, a: &mut Rect, label: &str, kind: Kind, act: Act| {
        let b = a.cut_top(32.0).inset(0.0, 2.0);
        ui.button(b, None, label, kind, act);
    };
    button(ui, &mut a, tr("Open"), Kind::Primary, Act::FileOpen(item.path.clone()));
    a.cut_top(2.0);
    button(ui, &mut a, tr("Rename"), Kind::Normal, Act::FileRename(item.path.clone()));
    a.cut_top(2.0);
    button(ui, &mut a, tr("Copy the path"), Kind::Normal, Act::Copy(item.path.clone()));
    if item.folder {
        a.cut_top(2.0);
        let pinned = ui.st.cfg.files.pins.iter().any(|p| p.eq_ignore_ascii_case(&item.path));
        button(ui, &mut a, if pinned { tr("Remove from quick access") } else { tr("Pin to quick access") }, Kind::Normal, Act::FilePin(item.path.clone()));
    }
    a.cut_top(2.0);
    let b = a.cut_top(32.0).inset(0.0, 2.0);
    ui.button(b, None, tr("Delete"), Kind::Quiet, Act::FileDelete(item.path.clone()));
    let b = a.cut_top(32.0).inset(0.0, 2.0);
    ui.button(b, None, tr("Close"), Kind::Quiet, Act::FileDetails(item.path.clone()));
}

fn foot(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let c = ui.c;
    let n = listed(st).len();
    let items = plural(n as u64, "item", "items");
    ui.text(&items, rect(r.x, r.y, 160.0, r.h), 11.5, 400, c.faint);
    if let Some(clip) = &st.files.clip {
        let name = clip.paths.first().map(|p| std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).unwrap_or_default();
        let text = if clip.cut { tr("Moving: {}").replace("{}", &name) } else { tr("Copied: {}").replace("{}", &name) };
        ui.right(&text, rect(r.right() - 380.0, r.y, 380.0, r.h), 11.5, 400, c.dim);
    }
    if st.files.loading {
        ui.text(tr("Reading the folder…"), rect(r.x + 120.0, r.y, 220.0, r.h), 11.5, 400, c.faint);
    }
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let c = ui.c;
    let a = ui.p.area();
    if let Some(e) = &st.files.error {
        ui.empty(a, g::FOLDER, tr("This folder cannot be opened"), e);
        return;
    }
    let items = listed(st);
    if items.is_empty() {
        if st.files.loading && st.files.items.is_empty() {
            ui.empty(a, g::FOLDER, tr("Reading the folder…"), "");
        } else if !st.draft(Field::FileSearch).trim().is_empty() {
            ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::FileSearch));
        } else {
            ui.empty(a, g::FOLDER, tr("This folder is empty"), "");
        }
        return;
    }
    if st.files.grid {
        let mut a = a;
        let cols = grid_cols(a.w);
        for row in items.chunks(cols) {
            let line = a.cut_top(TILE_H);
            for (i, item) in row.iter().enumerate() {
                let r = rect(line.x + i as f32 * TILE_W, line.y, TILE_W, TILE_H).inset(3.0, 2.0);
                let on = st.files.details.as_ref().is_some_and(|d| d.path.eq_ignore_ascii_case(&item.path));
                if on {
                    ui.out.ring = Some((r, 13.0));
                }
                let s = ui.spot(r, &item.name, 13.0, Act::FileOpen(item.path.clone()));
                s.drag = Some(format!("file:{}", item.path));
                s.alt = Act::Open(What::Menu(Menu::FileEntry(item.path.clone())));
                let ir = rect(r.cx() - 20.0, r.y + 10.0, 40.0, 40.0);
                if item.folder {
                    ui.p.icon(g::FOLDER, ir, 30.0, c.accent);
                } else {
                    ui.picture(&IconRef::File(item.path.clone()), ir);
                }
                ui.p.clip(rect(r.x + 2.0, r.bottom() - 32.0, r.w - 4.0, 30.0));
                ui.center(&item.name, rect(r.x, r.bottom() - 26.0, r.w, 16.0), 11.5, 400, c.text);
                ui.p.unclip();
            }
        }
        return;
    }
    let mut a = a;
    for item in &items {
        let r = a.cut_top(ROW).inset(0.0, 1.0);
        let on = st.files.details.as_ref().is_some_and(|d| d.path.eq_ignore_ascii_case(&item.path));
        if on {
            ui.out.ring = Some((r, 11.0));
        }
        let s = ui.spot(r, &item.name, 11.0, Act::FileOpen(item.path.clone()));
        s.drag = Some(format!("file:{}", item.path));
        s.alt = Act::Open(What::Menu(Menu::FileEntry(item.path.clone())));
        let mut q = r.inset(9.0, 0.0);
        let ir = rect(q.x, q.cy() - 11.0, 22.0, 22.0);
        if item.folder {
            ui.p.icon(g::FOLDER, ir, 18.0, c.accent);
        } else {
            ui.picture(&IconRef::File(item.path.clone()), ir);
        }
        q.cut_left(30.0);
        let meta_w: f32 = 260.0;
        let mut meta = q.cut_right(meta_w.min(q.w * 0.6));
        if item.modified > 0 {
            ui.right(&date::stamp(item.modified), meta.cut_right(150.0), 11.5, 400, c.faint);
        }
        if !item.folder && item.size > 0 {
            ui.right(&bytes(item.size), meta, 11.5, 400, c.dim);
        }
        let name_color = if item.hidden { c.dim } else { c.text };
        ui.text(&item.name, q, 13.0, 400, name_color);
    }
}
