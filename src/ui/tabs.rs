use super::*;
use engine::Page;

#[derive(Default)]
struct Tab {
    address: String,
    name: String,
    pinned: bool,
    muted: bool,
    loading: bool,
    page: Option<(i32, Page)>,
}
#[derive(Default)]
struct Strip {
    items: Vec<Tab>,
    selected: usize,
    closed: Vec<String>,
}
impl Strip {
    fn find(&self, id: i32) -> Option<usize> {
        self.items
            .iter()
            .position(|t| t.page.as_ref().is_some_and(|p| p.0 == id))
    }
    fn active(&self) -> Option<&Tab> {
        self.items.get(self.selected)
    }
}
thread_local! {
    static STRIP:RefCell<Strip>=RefCell::new(Strip::default());
}
pub fn page() -> Option<Page> {
    STRIP.with_borrow(|s| s.active()?.page.as_ref().map(|p| p.1.clone()))
}

fn label(i: usize, name: &str, _insert: bool) {
    STRIP.with_borrow_mut(|s| {
        s.items[i].name = name.chars().filter(|c| !c.is_control()).take(96).collect()
    });
    invalidate(control(6));
    if screen() == 35 {
        internal_layout(35);
    }
}
pub fn tab_title(id: i32, text: &str) {
    if let Some(i) = STRIP.with_borrow(|s| s.find(id)) {
        label(i, if text.is_empty() { "Web page" } else { text }, false)
    }
}
pub fn address(id: i32, url: String) {
    let active = STRIP.with_borrow_mut(|s| {
        let i = s.find(id)?;
        s.items[i].address = url;
        (i == s.selected).then(|| s.items[i].address.clone())
    });
    if let Some(value) = active {
        if !DRAFT.get() {
            location(&value);
        }
        invalidate(root());
        invalidate(control(17))
    }
}
pub fn attach(page: Page, url: &str) {
    let id = page.id();
    let i = STRIP.with_borrow_mut(|s| {
        let i = s.selected;
        s.items[i] = Tab {
            pinned: s.items[i].pinned,
            address: url.into(),
            page: Some((id, page)),
            ..Default::default()
        };
        i
    });
    label(i, url, false);
    location(url);
    layout();
}
pub fn count() -> usize {
    STRIP.with_borrow(|s| s.items.len())
}
pub fn new(settings: bool) {
    open(if settings { 20 } else { 0 })
}
pub fn open(kind: i32) {
    let target = route(kind);
    if kind != 0 {
        if let Some(i) = STRIP.with_borrow(|s| {
            s.items
                .iter()
                .position(|t| t.address == target && t.page.is_none())
        }) {
            select(i);
            return;
        }
        if screen() == 0 && count() > 0 {
            let i = index();
            STRIP.with_borrow_mut(|s| s.items[i].address = target.into());
            label(i, screen_title(kind), false);
            select(i);
            return;
        }
    }
    let i = count();
    STRIP.with_borrow_mut(|s| {
        s.items.push(Tab {
            address: target.into(),
            name: screen_title(kind).into(),
            ..Default::default()
        })
    });
    let same_blank = i > 0 && kind == 0 && screen() == 0 && !fullscreen();
    select_view(i, same_blank);
}
pub fn cycle(reverse: bool) {
    let n = count();
    if n > 0 {
        select(STRIP.with_borrow(|s| (s.selected + if reverse { n - 1 } else { 1 }) % n))
    }
}
pub fn select(index: usize) {
    select_view(index, false)
}
fn select_view(index: usize, same_blank: bool) {
    if index >= count() {
        return;
    }
    if fullscreen() {
        command(39)
    }
    stop_find();
    if let Some(p) = page() {
        p.visible(false)
    }
    let url = STRIP.with_borrow_mut(|s| {
        s.selected = index;
        s.items[index].address.clone()
    });
    unsafe {
        OFFSET.set(0);
        set_text(27, "");
        if GetWindowTextLengthW(control(29)) > 0 {
            set_text(29, "");
        }
        location(&url);
        SetFocus(edit());
        SendMessageW(edit(), EM_SETSEL, 0, -1);
    }
    title("Bedrock");
    if same_blank {
        if !vertical() {
            layout_horizontal_tabs(tab_right(dimensions().0), top());
        }
        invalidate(control(6));
        return;
    }
    monitor_visible(screen() == 32);
    layout();
    if let Some(p) = page() {
        p.visible(true)
    }
}
pub fn close_current() {
    if let Some(p) = page() {
        p.close()
    } else {
        remove(STRIP.with_borrow(|s| s.selected))
    }
}
pub fn close_window() {
    let pages: Vec<_> = STRIP.with_borrow(|s| {
        s.items
            .iter()
            .filter_map(|t| t.page.as_ref().map(|p| p.1.clone()))
            .collect()
    });
    if pages.is_empty() {
        finish();
        return;
    }
    for i in (0..count()).rev() {
        if STRIP.with_borrow(|s| s.items[i].page.is_none()) {
            remove(i)
        }
    }
    for p in pages {
        p.close()
    }
}
pub fn request_teardown(id: i32) {
    unsafe {
        PostMessageW(root(), WM_APP + 1, id as usize, 0);
    }
}
pub fn teardown(id: i32) {
    let page = STRIP.with_borrow(|s| Some(s.items[s.find(id)?].page.as_ref()?.1.clone()));
    if let Some(p) = page {
        p.finish_close()
    }
}
pub fn closed(id: i32) {
    if let Some(i) = STRIP.with_borrow(|s| s.find(id)) {
        remove(i)
    }
}
fn finish() {
    if engine::ready() {
        engine::finish()
    } else {
        unsafe { PostQuitMessage(0) }
    }
}
fn remove(i: usize) {
    let (active, selected, removed) = STRIP.with_borrow_mut(|s| {
        let active = i == s.selected;
        let removed = s.items.remove(i);
        if !PRIVATE.get() && !flag(1024) {
            if s.closed.len() == 20 {
                s.closed.remove(0);
            }
            s.closed.push(removed.address.clone());
        }
        if i < s.selected || s.selected >= s.items.len() {
            s.selected = s.selected.saturating_sub(1)
        }
        (active, s.selected, removed)
    });
    drop(removed);
    invalidate(control(6));
    if count() == 0 {
        finish()
    } else if active {
        select(selected)
    } else {
        layout()
    }
}
pub fn index() -> usize {
    STRIP.with_borrow(|s| s.selected)
}
pub fn active_address() -> String {
    STRIP.with_borrow(|s| s.active().map(|t| t.address.clone()).unwrap_or_default())
}
pub fn screen() -> i32 {
    STRIP.with_borrow(|s| {
        s.active()
            .map(|t| {
                if t.page.is_some() {
                    -1
                } else {
                    identify(&t.address).unwrap_or(0)
                }
            })
            .unwrap_or(0)
    })
}
pub fn loading() -> bool {
    STRIP.with_borrow(|s| s.active().is_some_and(|t| t.loading))
}
pub fn state(id: i32, busy: bool, back: bool, forward: bool) {
    let current = STRIP.with_borrow_mut(|s| {
        let Some(i) = s.find(id) else { return false };
        s.items[i].loading = busy;
        if !busy && !PRIVATE.get() {
            remember(&s.items[i].address);
        }
        i == s.selected
    });
    if current {
        if !busy && !DRAFT.get() && caption(10) != active_address() {
            location(&active_address());
        }
        enable(1, back);
        enable(2, forward);
        invalidate(control(3))
    }
    if !busy && screen() == 30 {
        internal_layout(30);
    }
    invalidate(control(6));
}
pub fn reopen() {
    if let Some(url) = STRIP.with_borrow_mut(|s| s.closed.pop()) {
        if url.is_empty() {
            new(false)
        } else {
            visit(&url)
        }
    }
}
pub fn visit(url: &str) {
    if let Some(id) = identify(url) {
        open(id)
    } else if Destination::parse(url).is_some() {
        new(false);
        location(url);
        submit(10)
    }
}
pub fn close_at(i: usize) {
    let p = STRIP.with_borrow(|s| {
        s.items
            .get(i)
            .and_then(|t| t.page.as_ref().map(|p| p.1.clone()))
    });
    if let Some(p) = p {
        p.close()
    } else if i < count() {
        remove(i)
    }
}
pub fn tab_action(cmd: usize) {
    let i = index();
    match cmd {
        201 => {
            let url = active_address();
            if url.is_empty() {
                new(false)
            } else {
                visit(&url)
            }
        }
        202 => {
            STRIP.with_borrow_mut(|s| {
                let mut item = s.items.remove(i);
                item.pinned = !item.pinned;
                let at = s.items.partition_point(|t| t.pinned);
                s.items.insert(at, item);
                s.selected = at;
            });
            invalidate(control(6))
        }
        203 => {
            if let Some(p) = page() {
                let muted = p.mute();
                STRIP.with_borrow_mut(|s| s.items[i].muted = muted);
                invalidate(control(6))
            }
        }
        204 | 205 => {
            for j in (0..count()).rev() {
                if (j > i || cmd == 204 && j < i) && !STRIP.with_borrow(|s| s.items[j].pinned) {
                    close_at(j)
                }
            }
        }
        _ => {}
    }
}
thread_local! {static DRAG:Cell<Option<usize>>=const{Cell::new(None)};}
fn slots(w: i32, h: i32) -> (usize, i32, usize) {
    let n = count().max(1);
    let extent = if vertical() {
        px(35)
    } else {
        (w / n as i32).clamp(px(106), px(234))
    };
    let visible = ((if vertical() { h } else { w }) / extent).max(1) as usize;
    let first = (index() + 1).saturating_sub(visible);
    (first, extent, visible)
}
pub fn paint_strip(c: &Canvas, w: i32, h: i32) {
    let (first, extent, visible) = slots(w, h);
    let side = vertical();
    let (mx, my) = cursor(control(6));
    c.shape(0, 0, w, h, 0, color(if side { 1 } else { 0 }));
    STRIP.with_borrow(|s| {
        for (j, t) in s.items.iter().skip(first).take(visible).enumerate() {
            let (x, y, tw, th) = if side {
                (0, j as i32 * extent, w, extent)
            } else {
                (j as i32 * extent, 0, extent, h)
            };
            let hot = mx >= x && mx < x + tw && my >= y && my < y + th;
            let active = j + first == s.selected;
            let bg = color(if active {
                2
            } else if hot {
                3
            } else if side {
                1
            } else {
                0
            });
            c.shape(x + 2, y + 2, tw - 4, th - 4, px(8), bg);
            let fg = color(if active { 5 } else { 6 });
            let mid = y + th / 2;
            if t.pinned || t.muted || t.loading || t.page.is_some() || !t.address.is_empty() {
                c.icon(
                    if t.muted {
                        21
                    } else if t.pinned {
                        20
                    } else if t.loading {
                        2
                    } else if t.page.is_some() {
                        16
                    } else {
                        match identify(&t.address) {
                            Some(HOME) => 9,
                            Some(4) => 33,
                            Some(30) => 12,
                            Some(31) => 27,
                            Some(32) => 36,
                            Some(33) => 14,
                            _ => 11,
                        }
                    },
                    x + px(20),
                    mid,
                    px(16),
                    fg,
                    bg,
                )
            } else {
                c.mark(x + px(20), mid, px(15))
            }
            if tw > px(64) {
                c.text(&t.name, (x + px(36), y, tw - px(68), th), 0, fg, 0);
                if active || hot {
                    c.icon(3, x + tw - px(18), mid, px(15), fg, bg)
                }
            }
        }
    })
}
pub fn pointer(h: HWND, m: u32, l: isize) {
    unsafe {
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let (first, size, visible) = slots(r.right, r.bottom);
        let (x, y) = point(l);
        let pos = if vertical() { y } else { x };
        let j = first + pos.max(0) as usize / size as usize;
        if m == WM_LBUTTONUP {
            DRAG.set(None);
            ReleaseCapture();
            return;
        }
        if m == WM_CAPTURECHANGED {
            DRAG.set(None);
            return;
        }
        if j >= first + visible || j >= count() || pos < 0 {
            return;
        }
        match m {
            WM_LBUTTONDOWN
                if (!vertical() && x % size > size - px(30))
                    || (vertical() && r.right > px(64) && x > r.right - px(30)) =>
            {
                close_at(j)
            }
            WM_MBUTTONUP => close_at(j),
            WM_LBUTTONDOWN => {
                select(j);
                DRAG.set(Some(j));
                SetCapture(h);
            }
            WM_RBUTTONUP => {
                select(j);
                menu(true)
            }
            WM_MOUSEMOVE => {
                if let Some(i) = DRAG.get() {
                    if i != j && i < count() {
                        STRIP.with_borrow_mut(|s| {
                            if s.items[i].pinned == s.items[j].pinned {
                                let tab = s.items.remove(i);
                                s.items.insert(j, tab);
                                s.selected = j;
                                DRAG.set(Some(j));
                            }
                        });
                    }
                }
                invalidate(h)
            }
            _ => {}
        }
    }
}
pub fn tab_rows() -> Vec<String> {
    STRIP.with_borrow(|s| {
        s.items
            .iter()
            .map(|t| {
                format!(
                    "{}     {}",
                    if t.loading {
                        "Loading"
                    } else if t.page.is_none() {
                        "Native"
                    } else {
                        "Web"
                    },
                    t.name
                )
            })
            .collect()
    })
}
