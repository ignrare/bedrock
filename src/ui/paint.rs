use super::*;
pub const DARK: [u32; 9] = [
    0x101113, 0x17181b, 0x202125, 0x292b30, 0x303238, 0xf1f1f3, 0xa0a2a9, 0x696c75, 0xd8d9df,
];
const LIGHT: [u32; 9] = [
    0xf5f6f7, 0xe9ebee, 0xffffff, 0xdfe2e7, 0xcdd1d7, 0x17181b, 0x535962, 0x838991, 0x343741,
];
thread_local! {
    static COLORS:Cell<[u32;9]>=const{Cell::new(DARK)};
    static FONTS:Cell<[HFONT;5]>=const{Cell::new([null_mut();5])};
    static ANIMATION:Cell<Option<std::time::Instant>>=const{Cell::new(None)};
    static HOT:Cell<HWND>=const{Cell::new(null_mut())};
}
pub fn color(i: usize) -> u32 {
    COLORS.get()[i]
}
fn bgr(n: u32) -> u32 {
    n.swap_bytes() >> 8
}
pub fn theme() {
    use windows_sys::Win32::System::Registry::*;
    unsafe {
        let mut light = 0u32;
        let mut len = 4;
        if mode() == 2 {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("AppsUseLightTheme"),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&mut light as *mut u32).cast(),
                &mut len,
            );
        }
        let mut p = if mode() == 1 || light != 0 {
            LIGHT
        } else {
            DARK
        };
        if ACCENT.get() != 0 {
            p[8] = ACCENT.get()
        }
        let mut hc = HIGHCONTRASTW {
            cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        if SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            (&mut hc as *mut HIGHCONTRASTW).cast(),
            0,
        ) != 0
            && hc.dwFlags & 1 != 0
        {
            p = [
                COLOR_WINDOW,
                COLOR_WINDOW,
                COLOR_WINDOW,
                COLOR_BTNFACE,
                COLOR_WINDOWTEXT,
                COLOR_WINDOWTEXT,
                COLOR_WINDOWTEXT,
                COLOR_GRAYTEXT,
                COLOR_HIGHLIGHT,
            ]
            .map(|i| bgr(GetSysColor(i)));
        }
        COLORS.set(p);
    }
}
pub fn fonts(clear: bool) {
    unsafe {
        let next = if clear {
            [null_mut(); 5]
        } else {
            [13, 14, 16, 27, 42].map(|n| {
                CreateFontW(
                    -px(n + if flag(128) { 2 } else { 0 }),
                    0,
                    0,
                    0,
                    if n >= 16 { 600 } else { 400 },
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    w!("Segoe UI"),
                )
            })
        };
        let old = FONTS.replace(next);
        if !clear {
            for id in [10, 27, 28, 29] {
                SendMessageW(
                    control(id),
                    WM_SETFONT,
                    next[if id == 27 { 2 } else { 1 }] as usize,
                    0,
                );
            }
        }
        for f in old {
            if !f.is_null() {
                DeleteObject(f);
            }
        }
    }
}
pub fn invalidate(h: HWND) {
    if !h.is_null() {
        unsafe {
            InvalidateRect(h, null(), 0);
        }
    }
}
pub fn hover(h: HWND, leave: bool) {
    if leave && HOT.get() != h {
        return;
    }
    let next = if leave { null_mut() } else { h };
    let old = HOT.replace(next);
    if old != next {
        invalidate(old);
        invalidate(next);
        unsafe {
            let mut animations = 0i32;
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut animations as *mut i32).cast(),
                0,
            );
            ANIMATION.set(None);
            KillTimer(root(), 702);
            if !leave && !flag(2048) && animations != 0 && GetDlgCtrlID(h) != 6 {
                ANIMATION.set(Some(std::time::Instant::now()));
                SetTimer(root(), 702, 16, None);
            }
        }
        if !leave {
            let mut t = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            unsafe {
                TrackMouseEvent(&mut t);
            }
        }
    }
}
pub struct Canvas(pub HDC);
impl Canvas {
    pub fn shape(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            SelectObject(self.0, GetStockObject(NULL_PEN));
            SelectObject(self.0, GetStockObject(DC_BRUSH));
            SetDCBrushColor(self.0, bgr(c));
            RoundRect(self.0, x, y, x + w + 1, y + h + 1, r * 2, r * 2);
        }
    }
    pub fn text(
        &self,
        label: &str,
        (x, y, w, h): (i32, i32, i32, i32),
        font: usize,
        c: u32,
        align: u32,
    ) {
        if w < 1 {
            return;
        }
        let mut buf = [0u16; 512];
        let mut n = 0;
        for v in label.encode_utf16().take(buf.len()) {
            buf[n] = v;
            n += 1;
        }
        let mut r = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            SelectObject(self.0, FONTS.get()[font]);
            SetTextColor(self.0, bgr(c));
            SetBkMode(self.0, TRANSPARENT as i32);
            DrawTextW(
                self.0,
                buf.as_mut_ptr(),
                n as i32,
                &mut r,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | align,
            );
        }
    }
    pub fn icon(&self, id: usize, x: i32, y: i32, size: i32, c: u32, bg: u32) {
        const A: &[u8] = include_bytes!("../../assets/symbols.bin");
        let mut pixels = [0u32; 48 * 48];
        let n = size.clamp(1, 48) as usize;
        let mask = &A[id * 2304..][..2304];
        for j in 0..n {
            for i in 0..n {
                let mut sum = 0;
                for dy in [1, 3] {
                    for dx in [1, 3] {
                        sum += mask[(4 * j + dy) * 12 / n * 48 + (4 * i + dx) * 12 / n] as u32;
                    }
                }
                let a = sum / 4;
                let mix = |s: u32| (((c >> s & 255) * a + (bg >> s & 255) * (255 - a)) / 255) << s;
                pixels[j * n + i] = mix(0) | mix(8) | mix(16);
            }
        }
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: 40,
                biWidth: n as i32,
                biHeight: -(n as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            StretchDIBits(
                self.0,
                x - size / 2,
                y - size / 2,
                size,
                size,
                0,
                0,
                n as i32,
                n as i32,
                pixels.as_ptr().cast(),
                &bi,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }
    pub fn mark(&self, x: i32, y: i32, size: i32) {
        unsafe {
            SelectObject(self.0, GetStockObject(NULL_PEN));
            SelectObject(self.0, GetStockObject(DC_BRUSH));
            for (offset, c) in [(12, 7), (0, 6), (-12, 5)] {
                let p = [(-24, 0), (0, -11), (24, 0), (0, 11)].map(|(a, b)| POINT {
                    x: x + a * size / 48,
                    y: y + (b + offset) * size / 48,
                });
                SetDCBrushColor(self.0, bgr(color(c)));
                Polygon(self.0, p.as_ptr(), 4);
            }
        }
    }
}
pub fn draw(h: HWND, id: i32) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(h, &mut ps);
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let (w, height) = (r.right, r.bottom);
        let buffered = id != 0;
        let mem = if buffered {
            CreateCompatibleDC(dc)
        } else {
            null_mut()
        };
        let bm = if buffered {
            CreateCompatibleBitmap(dc, w, height)
        } else {
            null_mut()
        };
        let target = if mem.is_null() || bm.is_null() {
            dc
        } else {
            mem
        };
        let saved = SaveDC(target);
        if target != dc {
            SelectObject(target, bm);
        }
        let canvas = Canvas(target);
        if id == 0 {
            body(&canvas, w, height)
        } else if id == 6 {
            tabs::paint_strip(&canvas, w, height)
        } else {
            button(
                &canvas,
                id,
                (w, height),
                HOT.get() == h,
                GetFocus() == h,
                SendMessageW(h, BM_GETSTATE, 0, 0) & 4 != 0,
                IsWindowEnabled(h) != 0,
            )
        }
        if target != dc {
            BitBlt(dc, 0, 0, w, height, target, 0, 0, SRCCOPY);
        }
        RestoreDC(target, saved);
        if !mem.is_null() {
            DeleteDC(mem);
        }
        if !bm.is_null() {
            DeleteObject(bm);
        }
        EndPaint(h, &ps);
    }
}
pub fn edit_color(dc: HDC, _id: i32) -> isize {
    unsafe {
        let c = bgr(color(2));
        SetBkColor(dc, c);
        SetDCBrushColor(dc, c);
        SetTextColor(dc, bgr(color(5)));
        GetStockObject(DC_BRUSH) as isize
    }
}
fn body(c: &Canvas, w: i32, h: i32) {
    let [x, y, aw, ah] = bounds();
    let top = top();
    c.shape(0, 0, w, h, 0, color(0));
    if fullscreen() && page().is_some() {
        return;
    }
    c.shape(0, top, w, y - top, 0, color(1));
    c.shape(0, y - 1, w, 1, 0, color(4));
    if vertical() {
        c.shape(0, y, x, h - y, 0, color(1));
    }
    c.mark(px(23), top / 2, px(22));
    if PRIVATE.get() {
        c.text(
            "Private",
            (w - px(213), 0, px(70), top),
            0,
            color(8),
            DT_CENTER,
        );
    }
    let [l, t, width, height] = bar();
    field(c, if FIND.get() { 28 } else { 10 }, l, t, width, height);
    let scheme = active_address();
    let icon = if FIND.get() {
        6
    } else if scheme.starts_with("https://") {
        15
    } else if scheme.starts_with("http://") {
        14
    } else {
        32
    };
    c.icon(icon, l + px(18), t + height / 2, px(17), color(6), color(2));
    if page().is_some() {
        return;
    }
    let screen = screen();
    if screen == 0 || screen == HOME {
        if !shows_home(screen) {
            return;
        }
        let [sx, sy, sw, sh] = search_box();
        let compact = sy - y < px(155);
        c.mark(
            sx + sw / 2,
            sy - px(if compact { 86 } else { 119 }),
            px(if compact { 38 } else { 58 }),
        );
        c.text(
            "Welcome to Bedrock",
            (
                sx,
                sy - px(if compact { 62 } else { 81 }),
                sw,
                px(if compact { 46 } else { 60 }),
            ),
            if compact || sw < px(450) { 3 } else { 4 },
            color(5),
            DT_CENTER,
        );
        field(c, 27, sx, sy, sw, sh);
        c.icon(6, sx + px(29), sy + sh / 2, px(24), color(6), color(2));
        if PRIVATE.get() {
            c.text(
                "Private browsing",
                (sx, sy + sh + px(25), sw, px(26)),
                2,
                color(5),
                DT_CENTER,
            );
            c.text(
                "Site data is isolated. Websites and network providers can still see activity.",
                (sx, sy + sh + px(54), sw, px(24)),
                0,
                color(6),
                DT_CENTER,
            );
        }
        return;
    }
    let (left, content, width) = columns();
    if screen == 20 {
        c.text(
            "Settings",
            (left, y + px(30), px(170), px(44)),
            3,
            color(5),
            0,
        );
        field(c, 29, left, y + px(88), px(176), px(34));
        c.shape(content - px(26), y + px(36), 1, ah - px(72), 0, color(4));
        c.text(
            if query().is_empty() {
                CATEGORIES[CATEGORY.get()]
            } else {
                "Search results"
            },
            (content, y + px(34), width, px(40)),
            3,
            color(5),
            0,
        );
        c.text(
            if PRIVATE.get() {
                "Changes apply to this private window only."
            } else if engine::extension_mode().is_some_and(|running| running == flag(ALLOW_ADS)) {
                "Restart Bedrock to apply Adblocker changes."
            } else if CATEGORY.get() == 3 && engine::ready() && engine::extension_mode().is_none() {
                "Adblocker is using native filtering."
            } else {
                "Changes save automatically."
            },
            (content, y + px(77), width, px(22)),
            0,
            color(6),
            0,
        );
    } else {
        let title = screen_title(screen);
        c.text(
            title,
            (left, y + px(34), aw - px(80), px(44)),
            3,
            color(5),
            0,
        );
        let note = match screen {
            4 => "Downloads in this window. Saved files remain on disk.",
            30 => "Recent pages in this window",
            31 => "Select a bookmark to open it",
            32 => "Private commit   /   CPU sampled every second   /   GPU unavailable",
            33 => "Bedrock Browser    0.2.1    /    Windows x64",
            _ => "",
        };
        c.text(
            note,
            (left, y + px(80), aw - px(80), px(24)),
            1,
            color(6),
            0,
        );
        if screen == 35 {
            field(c, 29, left, y + px(78), px(252), px(34));
        }
        if screen == 33 {
            for (i, s) in [
                "Chromium 158.0.8127.108   ·   CEF 158.0.7",
                "Native interface built with Rust and Win32",
                "Ad blocking uses EasyList domains. See EasyList-NOTICE.txt.",
                "License notices in CREDITS.html, Material-LICENSE.txt and CEF-LICENSE.txt",
            ]
            .iter()
            .enumerate()
            {
                c.text(
                    s,
                    (left, y + px(140 + 36 * i as i32), aw - px(100), px(30)),
                    1,
                    color(5),
                    0,
                );
            }
        }
    }
}
fn field(c: &Canvas, id: i32, x: i32, y: i32, w: i32, h: i32) {
    let focused = unsafe { GetFocus() == control(id) };
    c.shape(x, y, w, h, px(10), color(if focused { 8 } else { 4 }));
    c.shape(x + 1, y + 1, w - 2, h - 2, px(10) - 1, color(2));
}
fn button(
    c: &Canvas,
    id: i32,
    (w, h): (i32, i32),
    hot: bool,
    focus: bool,
    down: bool,
    enabled: bool,
) {
    let surface = if id >= 40 || matches!(id, 7 | 14 | 15 | 19 | 24..=26 | 34 | 35) {
        0
    } else {
        1
    };
    let fg = color(if !enabled {
        7
    } else if hot || focus {
        5
    } else {
        6
    });
    let base = color(surface);
    let selected = (70..75).contains(&id) && CATEGORY.get() == (id - 70) as usize;
    let bg = if down {
        color(4)
    } else if hot && id == 26 {
        0xb8313b
    } else if hot || focus {
        color(3)
    } else if selected || is_setting(id) {
        color(2)
    } else {
        base
    };
    let bg = if hot && !down && !focus {
        blend(base, bg)
    } else {
        bg
    };
    c.shape(0, 0, w, h, 0, base);
    c.shape(0, 0, w, h, px(7), if focus { color(8) } else { bg });
    if focus {
        c.shape(1, 1, w - 2, h - 2, px(6), bg);
    }
    if let Some((_, label, bit)) = option(id) {
        c.text(
            label,
            (px(16), 0, w - px(if bit > 0 { 76 } else { 92 }), h),
            1,
            color(5),
            0,
        );
        if bit > 0 {
            let on = if id == AD_BLOCKER {
                !flag(bit)
            } else {
                flag(bit)
            };
            c.shape(
                w - px(55),
                h / 2 - px(10),
                px(37),
                px(20),
                px(10),
                color(if on { 8 } else { 7 }),
            );
            c.shape(
                w - px(if on { 38 } else { 52 }),
                h / 2 - px(7),
                px(14),
                px(14),
                px(7),
                color(if on { 0 } else { 2 }),
            );
        } else {
            let value = match id {
                40 => ["Dark", "Light", "System"][mode() as usize],
                41 => "Choose…",
                42 => ["100%", "110%", "125%"][scale_index()],
                43 => "Open",
                _ => "",
            };
            c.text(value, (0, 0, w - px(18), h), 1, color(8), DT_RIGHT);
        }
        return;
    }
    if (70..75).contains(&id) {
        let n = (id - 70) as usize;
        c.icon([9, 32, 28, 26, 14][n], px(21), h / 2, px(18), fg, bg);
        c.text(
            CATEGORIES[n],
            (px(42), 0, w - px(48), h),
            1,
            color(if selected { 5 } else { 6 }),
            0,
        );
        return;
    }
    if id >= 100 {
        c.text(&caption(id), (px(12), 0, w - px(24), h), 1, color(5), 0);
        return;
    }
    let icon = match id {
        1 => 0,
        2 => 1,
        3 => {
            if loading() {
                3
            } else {
                2
            }
        }
        5 => 4,
        7 => 5,
        9 => 9,
        4 => 33,
        17 => {
            if bookmarked() {
                8
            } else {
                7
            }
        }
        19 => 28,
        24 => 17,
        25 => {
            if maximized() {
                19
            } else {
                18
            }
        }
        26 => 3,
        34 => 2,
        35 => 30,
        _ => 14,
    };
    c.icon(
        icon,
        w / 2,
        h / 2,
        px(if (24..=26).contains(&id) { 16 } else { 20 }),
        fg,
        bg,
    );
}
pub fn tick() {
    unsafe {
        if IsIconic(root()) != 0
            || ANIMATION
                .get()
                .is_none_or(|t| t.elapsed().as_millis() >= 120)
        {
            KillTimer(root(), 702);
            ANIMATION.set(None);
        }
        if IsIconic(root()) == 0 {
            invalidate(HOT.get())
        }
    }
}
fn blend(from: u32, to: u32) -> u32 {
    let Some(t) = ANIMATION.get() else { return to };
    let n = t.elapsed().as_millis().min(120) as u32;
    let channel = |i: u32| (((from >> i & 255) * (120 - n) + (to >> i & 255) * n) / 120) << i;
    channel(0) | channel(8) | channel(16)
}
