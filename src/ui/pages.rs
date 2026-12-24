use super::*;
use std::path::PathBuf;
struct Sample {
    pid: u32,
    born: u64,
    ticks: u64,
    at: std::time::Instant,
}
thread_local! {
    static SAMPLING:Cell<bool>=const{Cell::new(false)};
    static PREVIOUS:RefCell<Vec<Sample>>=const{RefCell::new(Vec::new())};
    static PROFILE:RefCell<Option<PathBuf>>=const{RefCell::new(None)};
    static SAVED:Cell<(u32,u32)>=const{Cell::new((0,0))};
    static DOWNLOADS:RefCell<Vec<(u32,String)>>=const{RefCell::new(Vec::new())};
    static HISTORY:RefCell<Vec<String>>=const{RefCell::new(Vec::new())};
    static BOOKS:RefCell<Vec<String>>=const{RefCell::new(Vec::new())};
    static DIRTY:Cell<bool>=const{Cell::new(false)};
    static METRICS:RefCell<Vec<String>>=const{RefCell::new(Vec::new())};
}
pub const CATEGORIES: [&str; 5] = ["General", "Appearance", "Tabs", "Privacy", "About"];
pub const HOME: i32 = 16;
const ROUTES: [(i32, &str, &str); 9] = [
    (HOME, "home", "Home"),
    (4, "downloads", "Downloads"),
    (0, "", "New tab"),
    (20, "settings", "Settings"),
    (30, "history", "History"),
    (31, "bookmarks", "Bookmarks"),
    (32, "performance", "Resource monitor"),
    (33, "about", "About Bedrock"),
    (35, "tabs", "All tabs"),
];
pub fn identify(s: &str) -> Option<i32> {
    let (scheme, rest) = s.split_once(':')?;
    if !scheme.eq_ignore_ascii_case("bedrock") || !rest.starts_with('/') {
        return None;
    }
    ROUTES
        .iter()
        .find(|r| r.0 != 0 && rest.trim_matches('/').eq_ignore_ascii_case(r.1))
        .map(|r| r.0)
}
pub fn route(id: i32) -> &'static str {
    match id {
        HOME => "bedrock:/home",
        4 => "bedrock:/downloads",
        20 => "bedrock:/settings",
        30 => "bedrock:/history",
        31 => "bedrock:/bookmarks",
        32 => "bedrock:/performance",
        33 => "bedrock:/about",
        35 => "bedrock:/tabs",
        _ => "",
    }
}
pub fn screen_title(id: i32) -> &'static str {
    ROUTES.iter().find(|r| r.0 == id).map_or("New tab", |r| r.2)
}
pub fn query() -> String {
    caption(29).to_lowercase()
}
pub const AD_BLOCKER: i32 = 57;
pub const ALLOW_ADS: u32 = 4096;
pub fn sync_adblock() {
    engine::set_adblock(!flag(ALLOW_ADS))
}
pub fn option(id: i32) -> Option<(usize, &'static str, u32)> {
    Some(match id {
        14 => (1, "Compact toolbar", 1),
        15 => (0, "Completely blank new tab", 2),
        40 => (1, "Theme", 0),
        41 => (1, "Accent color", 0),
        42 => (1, "Interface scale", 0),
        43 => (4, "About Bedrock", 0),
        44 => (2, "Vertical tabs", 16),
        45 => (1, "Show home button", 32),
        46 => (2, "Icon-only sidebar", 64),
        47 => (1, "Larger text", 128),
        49 => (2, "Reduce motion", 2048),
        AD_BLOCKER => (3, "Adblocker", ALLOW_ADS),
        48 => (3, "Do not keep window history", 1024),
        _ => return None,
    })
}
pub fn is_setting(id: i32) -> bool {
    option(id).is_some()
}
fn read_bounded(path: PathBuf, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut data = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut data)
        .ok()?;
    (data.len() as u64 <= limit).then_some(data)
}
pub fn load_prefs() -> Option<PathBuf> {
    if PRIVATE.get() {
        PREFS.set(1024);
        return None;
    }
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Bedrock");
    if let Some(b) = read_bounded(path.join("appearance"), 8) {
        if let [first] = b.as_slice() {
            PREFS.set((*first & 3) as u32)
        }
        if let Ok(bytes) = <[u8; 8]>::try_from(b.as_slice()) {
            PREFS.set(u32::from_le_bytes(bytes[..4].try_into().unwrap()) & 8191);
            ACCENT.set(u32::from_le_bytes(bytes[4..].try_into().unwrap()) & 0xffffff)
        }
    }
    if let Some(data) =
        read_bounded(path.join("bookmarks"), 500 * 8193).and_then(|b| String::from_utf8(b).ok())
    {
        BOOKS.set(
            data.lines()
                .take(500)
                .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
                .filter_map(Destination::parse)
                .map(|d| d.address().into())
                .collect(),
        );
    }
    Some(path)
}
pub fn init_prefs() {
    PROFILE.set(load_prefs());
    sync_adblock();
    SAVED.set((PREFS.get(), ACCENT.get()));
}
fn replace_file(path: PathBuf, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    use std::io::Write;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(data.as_ref())?;
    tmp.persist(path)?;
    Ok(())
}
pub fn save_prefs() {
    let path = PROFILE.with_borrow(Clone::clone);
    let initial = SAVED.get();
    let Some(path) = path else { return };
    let now = (PREFS.get(), ACCENT.get());
    if now == initial && !DIRTY.get() {
        return;
    }
    let save = || -> std::io::Result<()> {
        std::fs::create_dir_all(&path)?;
        if now != initial {
            replace_file(
                path.join("appearance"),
                [now.0.to_le_bytes(), now.1.to_le_bytes()].concat(),
            )?
        }
        if DIRTY.get() {
            replace_file(path.join("bookmarks"), BOOKS.with_borrow(|b| b.join("\n")))?
        }
        Ok(())
    };
    if save().is_ok() {
        SAVED.set(now);
        DIRTY.set(false)
    } else {
        unsafe {
            MessageBoxW(
                null_mut(),
                w!("Could not save your preferences or bookmarks."),
                w!("Bedrock"),
                MB_ICONWARNING,
            );
        }
    }
}
pub fn remember(url: &str) {
    if PRIVATE.get() || flag(1024) || !url.starts_with("http") {
        return;
    }
    HISTORY.with_borrow_mut(|v| {
        if v.first().is_none_or(|s| s != url) {
            v.insert(0, url.into());
            v.truncate(500)
        }
    })
}
pub fn bookmarked() -> bool {
    let url = active_address();
    BOOKS.with_borrow(|b| b.contains(&url))
}
pub fn bookmark() {
    let url = active_address();
    if page().is_none()
        || !(url.starts_with("https://") || url.starts_with("http://"))
        || Destination::parse(&url).is_none()
    {
        return;
    }
    BOOKS.with_borrow_mut(|v| {
        if let Some(i) = v.iter().position(|s| *s == url) {
            v.remove(i);
        } else if v.len() < 500 {
            v.insert(0, url)
        } else {
            return;
        }
        DIRTY.set(true)
    });
    invalidate(control(17))
}
pub fn monitor_visible(visible: bool) {
    if SAMPLING.replace(visible) == visible {
        return;
    }
    PREVIOUS.with_borrow_mut(Vec::clear);
    unsafe {
        KillTimer(root(), 705);
        if visible {
            refresh_metrics();
            SetTimer(root(), 705, 1000, None);
        } else {
            METRICS.with_borrow_mut(Vec::clear);
        }
    }
}
pub fn refresh_metrics() {
    use windows_sys::Win32::System::{Diagnostics::ToolHelp::*, ProcessStatus::*, Threading::*};
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            METRICS.set(vec!["Snapshot unavailable".into()]);
            return;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut all = Vec::new();
        let mut ok = Process32FirstW(snap, &mut entry);
        while ok != 0 {
            all.push((entry.th32ParentProcessID, entry.th32ProcessID));
            ok = Process32NextW(snap, &mut entry)
        }
        CloseHandle(snap);
        let mut ids = vec![std::process::id()];
        let mut i = 0;
        let mut total = 0usize;
        let mut private_ws = 0usize;
        let mut now = FILETIME::default();
        windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime(&mut now);
        let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
        let mut rows = vec![String::new()];
        let mut missing = 0;
        let mut complete = true;
        let mut samples = Vec::new();
        let cores = GetActiveProcessorCount(0xffff).max(1);
        while i < ids.len() {
            let pid = ids[i];
            for &(parent, child) in &all {
                if parent == pid && !ids.contains(&child) {
                    ids.push(child)
                }
            }
            let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
            let mut stats = PROCESS_MEMORY_COUNTERS_EX2::default();
            let size = std::mem::size_of_val(&stats) as u32;
            stats.cb = size;
            let name = if i == 0 {
                "Bedrock host"
            } else {
                "Child process"
            };
            let address = (&mut stats as *mut PROCESS_MEMORY_COUNTERS_EX2).cast();
            let legacy = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            let measured = !h.is_null()
                && (K32GetProcessMemoryInfo(h, address, size) != 0 || {
                    complete = false;
                    stats.cb = legacy;
                    K32GetProcessMemoryInfo(h, address, legacy) != 0
                });
            if measured {
                total += stats.PrivateUsage;
                private_ws += stats.PrivateWorkingSetSize;
                let mut times = [FILETIME::default(); 4];
                let [start, end, kernel, user] = &mut times;
                let cpu = if GetProcessTimes(h, start, end, kernel, user) != 0 {
                    let age = ticks(now).saturating_sub(ticks(*start)).max(1);
                    let current = Sample {
                        pid,
                        born: ticks(*start),
                        ticks: ticks(*kernel) + ticks(*user),
                        at: std::time::Instant::now(),
                    };
                    let interval = PREVIOUS.with_borrow(|old| {
                        old.iter()
                            .find(|x| x.pid == pid && x.born == current.born)
                            .and_then(|x| {
                                let elapsed = current.at.duration_since(x.at).as_secs_f64();
                                (elapsed > 0.).then(|| {
                                    current.ticks.saturating_sub(x.ticks) as f64
                                        / (100000. * elapsed)
                                })
                            })
                    });
                    let usage = interval.map_or_else(
                        || "sampling".to_owned(),
                        |cpu| format!("{cpu:.1}% core / {:.2}% system", cpu / cores as f64),
                    );
                    let life = current.ticks as f64 * 100. / age as f64;
                    samples.push(current);
                    format!(
                        "CPU interval {usage}   ·   lifetime {life:.1}% core   ·   {} s",
                        age / 10000000
                    )
                } else {
                    String::from("CPU unavailable")
                };
                rows.push(format!(
                    "{name}    ·    PID {pid}    ·    {:.1} MiB    ·    {cpu}",
                    stats.PrivateUsage as f64 / 1048576.
                ));
            } else {
                missing += 1;
                rows.push(format!("{name}    ·    PID {pid}     Unavailable"))
            }
            if !h.is_null() {
                CloseHandle(h);
            }
            i += 1;
        }
        PREVIOUS.set(samples);
        let ws = if !complete || private_ws == 0 || missing != 0 {
            String::from("unavailable")
        } else {
            format!("{:.1} MiB", private_ws as f64 / 1048576.)
        };
        rows[0] = format!(
            "Private commit {:.1} MiB   ·   Private working set {ws}   ·   {missing} unavailable",
            total as f64 / 1048576.
        );
        rows.extend(tab_rows());
        METRICS.set(rows);
    }
}
fn rows(kind: i32) -> Vec<String> {
    match kind {
        30 => HISTORY.with_borrow(Clone::clone),
        31 => BOOKS.with_borrow(Clone::clone),
        4 => DOWNLOADS.with_borrow(|d| d.iter().map(|(_, s)| s.clone()).collect()),
        32 => METRICS.with_borrow(Clone::clone),
        35 => matching_tabs().into_iter().map(|(_, s)| s).collect(),
        _ => vec![],
    }
}
fn row_limit(h: i32) -> usize {
    ((h - px(125)) / px(37)).clamp(0, 24) as usize
}
pub fn scroll(up: bool) {
    let n = if screen() == 20 {
        setting_ids()
            .len()
            .saturating_sub(((bounds()[3] - px(122)) / px(49)).max(1) as usize)
            + 1
    } else {
        rows(screen()).len().saturating_sub(row_limit(bounds()[3])) + 1
    };
    OFFSET.set(if up {
        OFFSET.get().saturating_sub(3)
    } else {
        (OFFSET.get() + 3).min(n.saturating_sub(1))
    });
    layout()
}
pub fn row_click(i: usize) {
    let j = OFFSET.get() + i;
    match screen() {
        35 => {
            if let Some((i, _)) = matching_tabs().get(j) {
                select(*i)
            }
        }
        30 | 31 => {
            if let Some(url) = rows(screen()).get(j) {
                visit(url)
            }
        }
        _ => {}
    }
}
pub fn internal_layout(kind: i32) {
    let (left, x, width) = columns();
    let [_, y, w, h] = bounds();
    let settings = kind == 20;
    if kind == 35 {
        place(29, left + px(11), y + px(84), px(230), px(22))
    } else if settings {
        place(29, left + px(11), y + px(94), px(153), px(22))
    } else {
        show(29, false)
    }
    for id in 70..75 {
        if settings {
            place(
                id,
                left,
                y + px(126) + ((h - px(126)) / 5).clamp(px(22), px(40)) * (id - 70),
                px(176),
                ((h - px(126)) / 5).clamp(px(22), px(36)),
            );
            invalidate(control(id))
        } else {
            show(id, false)
        }
    }
    let options = if settings { setting_ids() } else { Vec::new() };
    let visible = ((h - px(122)) / px(49)).max(1) as usize;
    let start = OFFSET.get().min(options.len().saturating_sub(visible));
    for id in OPTIONS {
        if let Some(line) = options
            .iter()
            .skip(start)
            .take(visible)
            .position(|row| *row == id)
        {
            place(id, x, y + px(122 + line as i32 * 49), width, px(44));
            invalidate(control(id));
            enable(id, id != 48 || !PRIVATE.get());
        } else {
            show(id, false)
        }
    }
    if kind == 32 {
        place(34, left + px(275), y + px(40), px(34), px(34))
    } else {
        show(34, false)
    }
    let data = rows(kind);
    let list = matches!(kind, 4 | 30 | 31 | 32 | 35);
    let limit = row_limit(h);
    if list {
        OFFSET.set(OFFSET.get().min(data.len().saturating_sub(limit)))
    } else if settings {
        OFFSET.set(start)
    }
    for i in 0..24 {
        let id = 100 + i as i32;
        let row = data.get(OFFSET.get() + i);
        if list && i < limit && (row.is_some() || i == 0) {
            set_text(id, row.map_or("No entries yet", String::as_str));
            place(
                id,
                left,
                y + px(124 + i as i32 * 37),
                w - 2 * (left - bounds()[0]),
                px(35),
            );
            enable(id, row.is_some() && kind != 32 && kind != 4);
            invalidate(control(id));
        } else {
            show(id, false)
        }
    }
}
const OPTIONS: [i32; 13] = [40, 41, 42, 14, 45, 47, 15, 44, 46, 49, AD_BLOCKER, 48, 43];
fn setting_ids() -> Vec<i32> {
    let q = query();
    OPTIONS
        .into_iter()
        .filter(|id| {
            let (cat, label, _) = option(*id).unwrap();
            if q.is_empty() {
                cat == CATEGORY.get()
            } else {
                label.to_lowercase().contains(&q)
                    || (*id == AD_BLOCKER && "ad blocker adblock".contains(&q))
            }
        })
        .collect()
}
pub fn download(id: u32, status: &str, bytes: i64, name: &str) {
    let size = if bytes < 0 {
        "size unavailable".to_string()
    } else if bytes < 1048576 {
        format!("{bytes} B")
    } else {
        format!("{:.1} MiB", bytes as f64 / 1048576.)
    };
    let label = format!(
        "{status}    {size}    {}",
        (if name.is_empty() { "Download" } else { name })
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect::<String>()
    );
    let changed = DOWNLOADS.with_borrow_mut(|d| {
        if let Some((_, value)) = d.iter_mut().find(|r| r.0 == id) {
            if *value == label {
                return false;
            }
            *value = label
        } else {
            d.insert(0, (id, label));
            d.truncate(100)
        }
        true
    });
    if changed && screen() == 4 {
        internal_layout(4)
    }
}
fn matching_tabs() -> Vec<(usize, String)> {
    let q = query();
    tab_rows()
        .into_iter()
        .enumerate()
        .filter(|(_, name)| q.is_empty() || name.to_lowercase().contains(&q))
        .collect()
}
pub fn suggest(prefix: &str) -> Option<String> {
    if prefix.len() < 3 || !prefix.is_ascii() || prefix.contains(char::is_whitespace) {
        return None;
    }
    let lookup = |list: &Vec<String>| {
        list.iter().find_map(|s| {
            let candidate = if prefix.contains(':') {
                s.as_str()
            } else {
                s.strip_prefix("https://")?
            };
            candidate
                .get(..prefix.len())
                .filter(|p| p.eq_ignore_ascii_case(prefix) && candidate.len() > prefix.len())
                .map(|_| candidate.to_owned())
        })
    };
    BOOKS
        .with_borrow(lookup)
        .or_else(|| HISTORY.with_borrow(lookup))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn internal_only() {
        for (id, _, _) in ROUTES.into_iter().filter(|r| r.0 != 0) {
            assert_eq!(identify(route(id)), Some(id));
        }
        for s in [
            "https://bedrock/settings",
            "javascript:bedrock:/settings",
            "bedrock:/settings?command=1",
        ] {
            assert_eq!(identify(s), None)
        }
    }
    #[test]
    fn local_completion() {
        HISTORY.set(vec!["https://www.example.org/page".into()]);
        assert_eq!(suggest("www.ex").as_deref(), Some("www.example.org/page"));
        assert_eq!(suggest("org"), None);
        assert_eq!(suggest("ww"), None);
        HISTORY.take();
    }
}
