use super::*;
const MENU: &[(i32, &str, &str, usize)] = &[
    (20, "Settings", "", 11),
    (7, "New tab", "Ctrl+T", 5),
    (21, "New private window", "Ctrl+Shift+N", 26),
    (36, "Reopen closed tab", "Ctrl+Shift+T", 12),
    (30, "History", "Ctrl+H", 12),
    (4, "Downloads", "Ctrl+J", 33),
    (54, "Find in page", "Ctrl+F", 6),
    (31, "Bookmarks", "Ctrl+Shift+B", 27),
    (32, "Resource monitor", "", 36),
    (50, "Zoom in", "", 5),
    (51, "Zoom out", "", 17),
    (52, "Reset zoom", "", 6),
    (39, "Fullscreen", "F11", 35),
    (8, "Close tab", "Ctrl+W", 3),
    (53, "Exit", "", 3),
    (201, "Duplicate tab", "", 19),
    (202, "Pin / unpin", "", 20),
    (203, "Mute / unmute", "", 21),
    (204, "Close other tabs", "", 3),
    (205, "Close tabs to the right", "", 3),
];
pub fn menu(tab: bool) {
    unsafe {
        let popup = CreatePopupMenu();
        if popup.is_null() {
            return;
        }
        let mut r = RECT::default();
        GetWindowRect(control(5), &mut r);
        let mut p = POINT {
            x: r.right,
            y: r.bottom + px(6),
        };
        if tab {
            GetCursorPos(&mut p);
        }
        for &(id, label, _, _) in MENU {
            if tab != (id >= 200) && !(tab && id == 8) {
                continue;
            }
            if matches!(id, 39 | 54 | 50..=52 | 203) && page().is_none() {
                continue;
            }
            if PRIVATE.get() && matches!(id, 30 | 36) {
                continue;
            }
            let mut s = wide(label);
            let item = MENUITEMINFOW {
                cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_ID | MIIM_FTYPE | MIIM_STRING | MIIM_DATA,
                fType: MFT_OWNERDRAW,
                wID: id as u32,
                dwItemData: id as usize,
                dwTypeData: s.as_mut_ptr(),
                ..Default::default()
            };
            InsertMenuItemW(popup, u32::MAX, 1, &item);
        }
        let id = TrackPopupMenu(
            popup,
            TPM_RETURNCMD | if tab { 0 } else { TPM_RIGHTALIGN },
            p.x,
            p.y,
            0,
            root(),
            null(),
        );
        DestroyMenu(popup);
        if id != 0 {
            PostMessageW(root(), WM_COMMAND, id as usize, 0);
        }
    }
}
pub fn draw_menu(item: &DRAWITEMSTRUCT) {
    let Some(&(_, name, key, icon)) = MENU.iter().find(|r| r.0 == item.itemID as i32) else {
        return;
    };
    let c = Canvas(item.hDC);
    let r = item.rcItem;
    let h = r.bottom - r.top;
    let w = r.right - r.left;
    let bg = color(if item.itemState & ODS_SELECTED != 0 {
        3
    } else {
        1
    });
    unsafe {
        let saved = SaveDC(c.0);
        c.shape(r.left, r.top, w, h, 0, bg);
        c.icon(icon, r.left + px(17), r.top + h / 2, px(17), color(6), bg);
        c.text(
            name,
            (r.left + px(35), r.top, w - px(38), h),
            0,
            color(5),
            0,
        );
        c.text(key, (r.left, r.top, w - px(13), h), 0, color(6), DT_RIGHT);
        RestoreDC(c.0, saved);
    }
}
fn toggle_full() {
    unsafe {
        let mut r = RECT::default();
        if let Some(prev) = FULL.take() {
            r = prev
        } else {
            GetWindowRect(root(), &mut r);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(
                MonitorFromWindow(root(), MONITOR_DEFAULTTONEAREST),
                &mut info,
            ) == 0
            {
                return;
            }
            FULL.set(Some(r));
            r = info.rcMonitor;
        }
        SetWindowPos(
            root(),
            null_mut(),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOZORDER | SWP_FRAMECHANGED,
        );
        layout();
    }
}
pub fn command(id: i32) {
    unsafe {
        match id {
            5 => menu(false),
            301..=308 => select((id - 301) as usize),
            309 => select(count().saturating_sub(1)),
            48 if PRIVATE.get() => {}
            7 => new(false),
            9 => open(HOME),
            8 => close_current(),
            17 => bookmark(),
            19 => command(46),
            4 | 20 | 30..=33 | 35 => open(id),
            21 => {
                if let Ok(exe) = std::env::current_exe() {
                    if std::process::Command::new(exe)
                        .arg("private")
                        .spawn()
                        .is_err()
                    {
                        title("Could not open private window | Bedrock")
                    }
                }
            }
            22 => cycle(false),
            23 => cycle(true),
            24 => {
                ShowWindow(root(), SW_MINIMIZE);
            }
            25 => {
                ShowWindow(root(), if maximized() { SW_RESTORE } else { SW_MAXIMIZE });
                invalidate(control(25));
            }
            26 | 53 => close_window(),
            34 => {
                refresh_metrics();
                layout()
            }
            36 => reopen(),
            54 => {
                if page().is_some() {
                    if fullscreen() {
                        toggle_full()
                    }
                    FIND.set(true);
                    layout();
                    SetFocus(control(28));
                    SendMessageW(control(28), EM_SETSEL, 0, -1);
                }
            }
            55 => {
                stop_find();
                layout();
                if let Some(p) = page() {
                    p.visible(true)
                }
            }
            37 => {
                if FIND.get() {
                    stop_find();
                    layout()
                }
                SetFocus(edit());
                SendMessageW(edit(), EM_SETSEL, 0, -1);
            }
            39 if page().is_some() || fullscreen() => toggle_full(),
            40 => {
                PREFS.set(PREFS.get() & !12 | ((mode() + 1) % 3) << 2);
                restyle()
            }
            41 => {
                use windows_sys::Win32::UI::Controls::Dialogs::*;
                let mut palette = [0xffffff; 16];
                let mut chooser = CHOOSECOLORW {
                    lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
                    hwndOwner: root(),
                    lpCustColors: palette.as_mut_ptr(),
                    Flags: CC_FULLOPEN | CC_RGBINIT,
                    rgbResult: color(8).swap_bytes() >> 8,
                    ..Default::default()
                };
                if ChooseColorW(&mut chooser) != 0 {
                    ACCENT.set((chooser.rgbResult.swap_bytes() >> 8).max(1));
                    restyle()
                }
            }
            42 => {
                PREFS.set(PREFS.get() & !768 | ((scale_index() as u32 + 1) % 3) << 8);
                restyle()
            }
            43 => open(33),
            70..=74 => {
                OFFSET.set(0);
                CATEGORY.set((id - 70) as usize);
                set_text(29, "");
                layout()
            }
            100..=123 => row_click((id - 100) as usize),
            201..=205 => tab_action(id as usize),
            _ => {
                if let Some((_, _, bit)) = option(id) {
                    PREFS.set(PREFS.get() ^ bit);
                    if id == AD_BLOCKER {
                        sync_adblock()
                    }
                    if bit == 128 {
                        restyle()
                    } else {
                        layout()
                    }
                } else if let Some(p) = page() {
                    let _ = match id {
                        1 => p.back(),
                        2 => p.forward(),
                        3 if loading() => p.stop(),
                        3 | 56 => p.reload(),
                        50..=52 => {
                            p.tools(id);
                            Ok(())
                        }
                        _ => Ok(()),
                    };
                }
            }
        }
    }
}
pub fn stop_find() {
    if FIND.replace(false) {
        if let Some(p) = page() {
            p.find("", false, true)
        }
        set_text(28, "");
    }
}
