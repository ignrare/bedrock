mod menus;
mod pages;
mod paint;
mod tabs;
use crate::engine;
use menus::*;
use navigation::runtime::{BrowserSurface, Capability, Runtime};
use navigation::{BrowserEngine, Destination};
pub use pages::download;
use pages::*;
use paint::*;
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use tabs::*;
pub use tabs::{address, attach, closed, request_teardown, state, tab_title};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            Accessibility::*,
            Controls::*,
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};
thread_local! {
    static LINK:RefCell<Option<(Destination,bool)>>=const{RefCell::new(None)};
    static DRAFT:Cell<bool>=const{Cell::new(false)};
    static PREFS:Cell<u32>=const{Cell::new(0)};
    static ACCENT:Cell<u32>=const{Cell::new(0)};
    static PRIVATE:Cell<bool>=const{Cell::new(false)};
    static ROOT:Cell<HWND>=const{Cell::new(null_mut())};
    static FIND:Cell<bool>=const{Cell::new(false)};
    static FIRST:RefCell<Option<Destination>>=const{RefCell::new(None)};
    static FULL:Cell<Option<RECT>>=const{Cell::new(None)};
    static OFFSET:Cell<usize>=const{Cell::new(0)};
    static CATEGORY:Cell<usize>=const{Cell::new(1)};
}
pub fn queue_link(dest: Destination, background: bool) {
    if LINK.with_borrow(Option::is_none) && unsafe { PostMessageW(root(), WM_APP + 2, 0, 0) } != 0 {
        LINK.set(Some((dest, background)))
    }
}
fn flag(b: u32) -> bool {
    PREFS.get() & b != 0
}
fn mode() -> u32 {
    (PREFS.get() >> 2 & 3).min(2)
}
fn scale_index() -> usize {
    ((PREFS.get() >> 8) & 3).min(2) as usize
}
fn vertical() -> bool {
    flag(16) && !fullscreen()
}
fn fullscreen() -> bool {
    FULL.get().is_some()
}
fn maximized() -> bool {
    unsafe { IsZoomed(root()) != 0 }
}
fn top() -> i32 {
    px(if flag(1) { 35 } else { 42 })
}
fn root() -> HWND {
    ROOT.get()
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn edit() -> HWND {
    control(10)
}
fn point(l: isize) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}
fn cursor(h: HWND) -> (i32, i32) {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        ScreenToClient(h, &mut p);
        (p.x, p.y)
    }
}
fn set_text(id: i32, text: &str) {
    unsafe {
        SetWindowTextW(control(id), wide(text).as_ptr());
    }
}
fn caption(id: i32) -> String {
    let mut buf = [0u16; 8194];
    let len = unsafe { GetWindowTextW(control(id), buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len as usize])
}
fn enable(id: i32, value: bool) {
    unsafe {
        EnableWindow(control(id), value as i32);
    }
}
pub fn title(s: &str) {
    unsafe {
        let label = if PRIVATE.get() {
            format!("Private | {s}")
        } else {
            s.to_owned()
        };
        SetWindowTextW(root(), wide(&label).as_ptr());
    }
}
pub fn location(s: &str) {
    set_text(10, s);
    DRAFT.set(false)
}
fn px(n: i32) -> i32 {
    unsafe { n * GetDpiForWindow(root()).max(96) as i32 * [100, 110, 125][scale_index()] / 9600 }
}
fn dimensions() -> (i32, i32) {
    unsafe {
        let mut r = RECT::default();
        GetClientRect(root(), &mut r);
        (r.right, r.bottom)
    }
}
pub fn bounds() -> [i32; 4] {
    let (w, h) = dimensions();
    let x = if vertical() {
        px(if flag(64) || w < px(900) { 50 } else { 210 })
    } else {
        0
    };
    let y = if fullscreen() {
        0
    } else {
        top() + px(if flag(1) { 39 } else { 48 })
    };
    [x, y, (w - x).max(0), (h - y).max(0)]
}
pub fn move_child(handle: usize, [x, y, w, h]: [i32; 4]) {
    unsafe {
        SetWindowPos(
            handle as HWND,
            null_mut(),
            x,
            y,
            w.max(1),
            h.max(1),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}
fn control(id: i32) -> HWND {
    unsafe { GetDlgItem(root(), id) }
}
pub fn show_child(handle: usize, visible: bool) {
    unsafe {
        let h = handle as HWND;
        if (GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE != 0) != visible {
            ShowWindow(h, if visible { SW_SHOWNA } else { SW_HIDE });
        }
    }
}
pub fn destroy_child(handle: usize) {
    unsafe {
        if IsChild(root(), handle as HWND) != 0 {
            DestroyWindow(handle as HWND);
        }
    }
}
fn show(id: i32, on: bool) {
    show_child(control(id) as usize, on)
}
fn place(id: i32, x: i32, y: i32, w: i32, h: i32) {
    move_child(control(id) as usize, [x, y, w, h]);
    show(id, true)
}
fn bar() -> [i32; 4] {
    let left = px(if flag(32) { 161 } else { 126 });
    let height = px(if flag(1) { 29 } else { 34 });
    [
        left,
        top() + (bounds()[1] - top() - height) / 2,
        (dimensions().0 - left - px(125)).max(1),
        height,
    ]
}
fn shows_home(kind: i32) -> bool {
    kind == HOME || (kind == 0 && !flag(2))
}
fn search_box() -> [i32; 4] {
    let [x, y, w, h] = bounds();
    let width = (w - px(48)).clamp(0, px(680));
    [
        x + (w - width) / 2,
        y + (h * 52 / 100).max(px(112)),
        width,
        px(58),
    ]
}
fn columns() -> (i32, i32, i32) {
    let [x, _, w, _] = bounds();
    let margin = ((w - px(890)) / 2).max(px(12));
    (x + margin, x + margin + px(228), w - 2 * margin - px(228))
}
fn tab_right(width: i32) -> i32 {
    width - px(if PRIVATE.get() { 230 } else { 160 })
}
fn layout_horizontal_tabs(right: i32, t: i32) {
    let strip = (right - px(156)).min(px(234) * count() as i32).max(px(96));
    place(6, px(44), px(3), strip, t - px(4));
    place(7, px(48) + strip, px(5), px(31), t - px(10));
}
fn layout() {
    if root().is_null() || control(10).is_null() {
        return;
    }
    let [x, y, _, h] = bounds();
    let (width, _) = dimensions();
    let t = top();
    let web = page();
    let full = fullscreen();
    if full {
        show(28, false)
    }
    for id in [1, 2, 3, 4, 5, 6, 7, 9, 10, 17, 19, 24, 25, 26, 35] {
        show(id, !full)
    }
    if !full {
        let right = tab_right(width);
        if vertical() {
            place(6, px(4), y + px(4), x - px(8), h - px(8));
            place(7, px(47), 3, px(32), t - 6);
            place(19, px(84), 3, px(32), t - 6);
        } else {
            show(19, false);
            layout_horizontal_tabs(right, t);
        }
        place(35, right - px(33), px(4), px(31), t - px(8));
        for id in 24..=26 {
            place(id, width - (27 - id) * px(46), 0, px(46), t)
        }
        let s = px(if flag(1) { 29 } else { 34 });
        let row = (t + y - s) / 2;
        for (i, id) in [1, 2, 3, 9].into_iter().enumerate() {
            place(id, px(9 + i as i32 * 35), row, s, s)
        }
        show(9, flag(32));
        let [l, b, w, bh] = bar();
        let finding = FIND.get() && web.is_some();
        let id = if finding { 28 } else { 10 };
        show(if finding { 10 } else { 28 }, false);
        place(id, l + px(35), b + (bh - px(21)) / 2, w - px(46), px(21));
        for (i, id) in [5, 4, 17].into_iter().enumerate() {
            place(id, width - px(43 + i as i32 * 36), row, s, s)
        }
        let (back, fwd) = web.as_ref().map(|p| p.history()).unwrap_or_default();
        enable(1, back);
        enable(2, fwd);
        enable(3, web.is_some());
        enable(17, web.is_some());
    }
    let kind = screen();
    if shows_home(kind) && !full {
        let [l, b, w, bh] = search_box();
        place(27, l + px(54), b + (bh - px(24)) / 2, w - px(76), px(24));
    } else {
        show(27, false)
    }
    internal_layout(kind);
    if let Some(p) = web {
        p.resize(bounds())
    }
    invalidate(root());
    invalidate(control(6));
    invalidate(control(17));
    invalidate(control(3));
}
fn submit(id: i32) {
    let text = caption(id);
    if let Some(kind) = identify(text.trim()) {
        open(kind);
        return;
    }
    let Some(dest) = Destination::parse(&text) else {
        title("Enter a web address or search | Bedrock");
        return;
    };
    DRAFT.set(false);
    title("Bedrock");
    if screen() > 0 && screen() != HOME {
        new(false)
    }
    if let Some(page) = page() {
        if page.navigate(&dest).is_err() {
            title("Navigation failed | Bedrock")
        }
    } else if engine::ready() {
        if !engine::create(root() as usize, &dest) {
            title("Unable to create tab | Bedrock")
        }
    } else {
        FIRST.set(Some(dest))
    }
}
pub fn shortcut(key: i32) -> bool {
    unsafe {
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        let alt = GetKeyState(VK_MENU as i32) < 0;
        let shift = GetKeyState(VK_SHIFT as i32) < 0;
        if ctrl && alt {
            return false;
        }
        let id = match key as u16 {
            VK_1..=VK_9 if ctrl && !shift => 301 + (key as usize - VK_1 as usize),
            VK_ADD | VK_OEM_PLUS if ctrl => 50,
            VK_SUBTRACT | VK_OEM_MINUS if ctrl => 51,
            VK_0 if ctrl => 52,
            VK_N if ctrl && shift => 21,
            VK_T if ctrl && shift => 36,
            VK_T if ctrl => 7,
            VK_W if ctrl => 8,
            VK_TAB if ctrl => {
                if shift {
                    23
                } else {
                    22
                }
            }
            VK_L if ctrl => 37,
            VK_D if alt => 37,
            VK_D if ctrl => 17,
            VK_J if ctrl => 4,
            VK_F if ctrl => 54,
            VK_ESCAPE if FIND.get() => 55,
            VK_H if ctrl => 30,
            VK_B if ctrl && shift => 31,
            VK_F11 => 39,
            VK_F5 => 56,
            VK_R if ctrl => 56,
            VK_LEFT if alt => 1,
            VK_RIGHT if alt => 2,
            VK_ESCAPE if fullscreen() => 39,
            VK_F10 => 5,
            _ => return false,
        };
        PostMessageW(root(), WM_COMMAND, id, 0) != 0
    }
}
unsafe extern "system" fn input(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    _id: usize,
    _data: usize,
) -> isize {
    let id = GetDlgCtrlID(h);
    let native = matches!(id, 10 | 27 | 28 | 29);
    if id == 10 && m == WM_KEYDOWN && w == VK_ESCAPE as usize && !FIND.get() && !fullscreen() {
        KillTimer(root(), 703);
        location(&active_address());
        SendMessageW(h, EM_SETSEL, 0, -1);
        return 0;
    }
    if (m == WM_KEYDOWN || m == WM_SYSKEYDOWN) && shortcut(w as i32) {
        return 0;
    }
    if m == WM_KEYDOWN && w == VK_TAB as usize {
        let next = GetNextDlgTabItem(root(), h, (GetKeyState(VK_SHIFT as i32) < 0) as i32);
        if !next.is_null() {
            SetFocus(next);
        }
        return 0;
    }
    if m == WM_CHAR && w == 13 {
        if matches!(id, 10 | 27) {
            submit(id)
        } else if id == 28 {
            if let Some(p) = page() {
                p.find(&caption(28), true, GetKeyState(VK_SHIFT as i32) >= 0)
            }
        } else if !native && id != 6 {
            PostMessageW(root(), WM_COMMAND, id as usize, 0);
        }
        return 0;
    }
    if m == WM_SETFOCUS || m == WM_KILLFOCUS {
        invalidate(root());
        invalidate(h)
    }
    if native && m == WM_PAINT {
        let ret = DefSubclassProc(h, m, w, l);
        if GetWindowTextLengthW(h) == 0 {
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            let dc = GetDC(h);
            let saved = SaveDC(dc);
            let c = Canvas(dc);
            c.shape(0, 0, r.right, r.bottom, 0, color(2));
            c.text(
                match id {
                    10 => "Search or enter an address",
                    28 => "Find in page   /   Enter for next, Esc to exit",
                    27 => "Search DuckDuckGo or enter an address",
                    _ if screen() == 35 => "Search tabs",
                    _ => "Search settings",
                },
                (3, 0, r.right - 4, r.bottom),
                if id == 27 { 2 } else { 1 },
                color(6),
                0,
            );
            RestoreDC(dc, saved);
            ReleaseDC(h, dc);
        }
        return ret;
    }
    if id == 10
        && matches!(
            m,
            WM_CHAR | WM_KEYDOWN | WM_PASTE | WM_KILLFOCUS | WM_SETTEXT | WM_IME_STARTCOMPOSITION
        )
    {
        KillTimer(root(), 703);
        if m == WM_CHAR && (32..127).contains(&w) {
            SetTimer(root(), 703, 155, None);
        }
    }
    if native {
        return DefSubclassProc(h, m, w, l);
    }
    if m == WM_PAINT {
        draw(h, id);
        return 0;
    }
    if m == WM_ERASEBKGND {
        return 1;
    }
    if m == WM_MOUSEMOVE || m == WM_MOUSELEAVE {
        hover(h, m == WM_MOUSELEAVE)
    }
    if id == 6 {
        match m {
            WM_NCHITTEST => {
                let (x, y) = point(l);
                let mut pt = POINT { x, y };
                ScreenToClient(root(), &mut pt);
                if !maximized() && (pt.y < px(6) || pt.x < px(6) || pt.y >= dimensions().1 - px(6))
                {
                    return HTTRANSPARENT as isize;
                }
                return HTCLIENT as isize;
            }
            WM_LBUTTONDBLCLK => {
                pointer(h, WM_LBUTTONDOWN, l);
                return 0;
            }
            TCM_GETITEMCOUNT => return count() as isize,
            TCM_GETCURSEL => return index() as isize,
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP
            | WM_CAPTURECHANGED => {
                pointer(h, m, l);
                return 0;
            }
            WM_KEYDOWN if w == VK_LEFT as usize || w == VK_RIGHT as usize => {
                cycle(w == VK_LEFT as usize);
                return 0;
            }
            _ => {}
        }
    }
    if m == WM_LBUTTONDOWN || m == WM_LBUTTONUP || m == WM_ENABLE {
        invalidate(h)
    }
    DefSubclassProc(h, m, w, l)
}
unsafe extern "system" fn window(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_NCCALCSIZE if w == 0 => return 0,
        WM_NCCALCSIZE if w != 0 => {
            if IsZoomed(h) != 0 && !fullscreen() {
                let r = &mut (*(l as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                let dpi = GetDpiForWindow(h);
                let n = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi)
                    + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                InflateRect(r, -n, -n);
            }
            return 0;
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if shortcut(w as i32) => return 0,
        WM_GETMINMAXINFO => {
            let mm = &mut *(l as *mut MINMAXINFO);
            mm.ptMinTrackSize = POINT {
                x: px(680).max(680),
                y: px(490).max(490),
            };
            return 0;
        }
        WM_NCHITTEST if h == root() && !fullscreen() => {
            let (x, y) = point(l);
            let mut p = POINT { x, y };
            ScreenToClient(h, &mut p);
            let (width, height) = dimensions();
            let e = px(6);
            if !maximized() {
                let hit = match (p.x < e, p.x >= width - e, p.y < e, p.y >= height - e) {
                    (true, _, true, _) => HTTOPLEFT,
                    (_, true, true, _) => HTTOPRIGHT,
                    (true, _, _, true) => HTBOTTOMLEFT,
                    (_, true, _, true) => HTBOTTOMRIGHT,
                    (true, _, _, _) => HTLEFT,
                    (_, true, _, _) => HTRIGHT,
                    (_, _, true, _) => HTTOP,
                    (_, _, _, true) => HTBOTTOM,
                    _ => 0,
                };
                if hit != 0 {
                    return hit as isize;
                }
            }
            if p.y < top() {
                if p.x < px(41) {
                    return HTSYSMENU as isize;
                }
                let child = ChildWindowFromPointEx(h, p, CWP_SKIPINVISIBLE);
                if child == control(25) {
                    return HTMAXBUTTON as isize;
                }
                if child == h || child.is_null() {
                    return HTCAPTION as isize;
                }
            }
            return HTCLIENT as isize;
        }
        WM_NCLBUTTONDOWN if w == HTMAXBUTTON as usize => {
            PostMessageW(h, WM_COMMAND, 25, 0);
            return 0;
        }
        WM_LBUTTONDOWN if shows_home(screen()) => {
            let (x, y) = point(l);
            let [left, top, width, height] = search_box();
            if (left..left + width).contains(&x) && (top..top + height).contains(&y) {
                SetFocus(control(27));
                return 0;
            }
        }
        WM_PAINT if root() == h => {
            draw(h, 0);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_CTLCOLOREDIT => return edit_color(w as HDC, GetDlgCtrlID(l as HWND)),
        WM_SIZE if h == root() => {
            if screen() == 32 {
                monitor_visible(w != SIZE_MINIMIZED as usize);
            }
            if w != SIZE_MINIMIZED as usize {
                layout();
            }
            return 0;
        }
        WM_DPICHANGED => {
            let r = *(l as *const RECT);
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            restyle();
            return 0;
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED if h == root() => {
            restyle();
            return 0;
        }
        WM_MEASUREITEM if w == 0 => {
            let item = &mut *(l as *mut MEASUREITEMSTRUCT);
            item.itemWidth = px(240) as u32;
            item.itemHeight = px(32) as u32;
            return 1;
        }
        WM_DRAWITEM if w == 0 => {
            draw_menu(&*(l as *const DRAWITEMSTRUCT));
            return 1;
        }
        WM_MOUSEWHEEL => {
            let up = ((w >> 16) as i16) > 0;
            if screen() > 0 {
                scroll(up)
            } else if count() > 1 {
                cycle(up)
            }
            return 0;
        }
        m if m == WM_APP + 2 => {
            if let Some((dest, background)) = LINK.take() {
                if count() > 0 && engine::ready() {
                    let original = index();
                    new(false);
                    if !engine::create(h as usize, &dest) {
                        close_current();
                    }
                    if background {
                        select(original)
                    }
                }
            }
            return 0;
        }
        m if m == WM_APP + 1 => {
            teardown(w as i32);
            return 0;
        }
        WM_COMMAND if w >> 16 == 0 => {
            let before = (PREFS.get(), ACCENT.get());
            command(w as i32);
            if !PRIVATE.get() && (before != (PREFS.get(), ACCENT.get()) || w == 17) {
                SetTimer(h, 704, 350, None);
            }
            return 0;
        }
        WM_COMMAND if w & 65535 == 10 && w >> 16 == EN_CHANGE as usize => {
            DRAFT.set(true);
            return 0;
        }
        WM_TIMER if w == 705 => {
            if screen() == 32 && IsIconic(h) == 0 {
                refresh_metrics();
                internal_layout(32);
            }
            return 0;
        }
        WM_TIMER if w == 704 => {
            KillTimer(h, 704);
            save_prefs();
            return 0;
        }
        WM_TIMER if w == 703 => {
            KillTimer(h, 703);
            let field = edit();
            let len = GetWindowTextLengthW(field);
            let caret = SendMessageW(field, EM_GETSEL, 0, 0);
            if GetFocus() == field && len > 0 && caret == ((len as isize) << 16 | len as isize) {
                if let Some(value) = suggest(&caption(10)) {
                    location(&value);
                    DRAFT.set(true);
                    SendMessageW(field, EM_SETSEL, len as usize, -1);
                }
            }
            return 0;
        }
        WM_TIMER if w == 702 => {
            tick();
            return 0;
        }
        WM_COMMAND if w & 65535 == 28 && w >> 16 == EN_CHANGE as usize && FIND.get() => {
            if let Some(p) = page() {
                p.find(&caption(28), false, true)
            }
            return 0;
        }
        WM_COMMAND if w & 65535 == 29 && w >> 16 == EN_CHANGE as usize => {
            OFFSET.set(0);
            layout();
            return 0;
        }
        WM_CLOSE => {
            close_window();
            return 0;
        }
        WM_DESTROY => return 0,
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
}
fn restyle() {
    theme();
    fonts(false);
    layout();
    unsafe {
        RedrawWindow(root(), null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}
pub fn run(instance: usize, private: bool, runtime: impl Runtime<Surface = usize>) -> i32 {
    unsafe {
        if !runtime.capabilities().contains(&Capability::NativeChild) {
            return 9;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_TAB_CLASSES,
        });
        let class = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(window),
            hInstance: instance as _,
            lpszClassName: w!("BedrockFrame"),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(instance as _, 1 as _),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return 5;
        }
        let h = CreateWindowExW(
            0,
            class.lpszClassName,
            w!("Bedrock"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1120,
            760,
            null_mut(),
            null_mut(),
            instance as _,
            null(),
        );
        if h.is_null() {
            return 6;
        }
        ROOT.set(h);
        PRIVATE.set(private);
        title("Bedrock");
        init_prefs();
        for id in (1..=35)
            .chain(40..=49)
            .chain([AD_BLOCKER])
            .chain(70..75)
            .chain(100..124)
        {
            let label = match id {
                1 => "Back",
                2 => "Forward",
                3 => "Reload",
                4 => "Downloads",
                5 => "Browser menu",
                6 => "Tabs",
                7 => "New tab",
                9 => "Home",
                10 => "Address and search",
                17 => "Bookmark",
                19 => "Collapse sidebar",
                24 => "Minimize",
                25 => "Maximize or restore",
                26 => "Close window",
                27 => "Search the web",
                28 => "Find in page",
                29 => "Search settings",
                34 => "Refresh",
                35 => "All tabs",
                70..=74 => CATEGORIES[(id - 70) as usize],
                100..=123 => "",
                _ => {
                    if let Some((_, s, _)) = option(id) {
                        s
                    } else {
                        continue;
                    }
                }
            };
            let (kind, style) = match id {
                6 => (w!("SysTabControl32"), TCS_SINGLELINE),
                10 | 27 | 28 | 29 => (w!("EDIT"), ES_AUTOHSCROLL as u32),
                _ => (w!("BUTTON"), BS_FLAT as u32),
            };
            let child = CreateWindowExW(
                0,
                kind,
                wide(label).as_ptr(),
                WS_CHILD | WS_TABSTOP | style,
                0,
                0,
                0,
                0,
                h,
                id as _,
                instance as _,
                null(),
            );
            if child.is_null() || SetWindowSubclass(child, Some(input), 1, 0) == 0 {
                return 7;
            }
            if matches!(id, 10 | 27 | 28 | 29) {
                SetWindowTextW(child, w!(""));
                SendMessageW(
                    child,
                    EM_SETLIMITTEXT,
                    if matches!(id, 10 | 27) { 8192 } else { 2048 },
                    0,
                );
                SendMessageW(
                    child,
                    EM_SETCUEBANNER,
                    1,
                    match id {
                        10 => w!("Search or enter an address"),
                        27 => w!("Search DuckDuckGo or enter an address"),
                        _ => w!("Search settings"),
                    } as isize,
                );
            }
        }
        theme();
        fonts(false);
        new(false);
        SetWindowPos(
            h,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );
        ShowWindow(h, SW_SHOW);
        SetFocus(edit());
        let mut msg = MSG::default();
        let code = loop {
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                break 0;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if let Some(dest) = FIRST.take() {
                show(27, false);
                break runtime.run(h as usize, dest);
            }
        };
        if code != 0 {
            MessageBoxW(
                h,
                w!("CEF could not start. Check the runtime and close any other Bedrock window."),
                w!("Bedrock"),
                MB_ICONERROR,
            );
        }
        if IsWindow(h) != 0 {
            DestroyWindow(h);
        }
        save_prefs();
        fonts(true);
        code
    }
}
