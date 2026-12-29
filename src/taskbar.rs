//! Explorer thumbnail buttons. The window thread forwards commands to the existing player.
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::Win32::{
    Foundation::{HINSTANCE, HWND},
    System::Com::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
thread_local! {
    static SENDER:std::cell::RefCell<Option<Sender<u32>>> =const {std::cell::RefCell::new(None)};
}
unsafe extern "system" fn hook(
    window: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    w: usize,
    l: isize,
    id: usize,
    created: usize,
) -> isize {
    let click = msg == WM_COMMAND && (w >> 16) as u32 == THBN_CLICKED;
    if click || msg as usize == created {
        let value = if click { (w & 0xffff) as u32 } else { 0 };
        SENDER.with(|cell| {
            if let Some(tx) = cell.borrow().as_ref() {
                let _ = tx.send(value);
            }
        });
        // Schedule a wake even if playback is paused and the window is minimized.
        let _ = PostMessageW(
            HWND(window as isize),
            WM_NULL,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        );
        if click {
            return 0;
        }
    }
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(window, Some(hook), id);
    }
    DefSubclassProc(window, msg, w, l)
}

pub struct Bar {
    hwnd: HWND,
    rx: Receiver<u32>,
    api: Option<ITaskbarList3>,
    playing: Option<bool>,
}
impl Bar {
    pub fn new(window: &Window) -> Option<Self> {
        let RawWindowHandle::Win32(h) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let hwnd = HWND(h.hwnd.get());
        let (tx, rx) = channel();
        // Subclass is attached and invoked on the same GUI thread, with no borrowed pointers.
        unsafe {
            let created = RegisterWindowMessageW(windows::core::w!("TaskbarButtonCreated"));
            if created == 0 || SetWindowSubclass(hwnd.0 as _, Some(hook), 1, created as usize) == 0
            {
                return None;
            }
            if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                RemoveWindowSubclass(hwnd.0 as _, Some(hook), 1);
                return None;
            }
        }
        SENDER.with(|s| s.replace(Some(tx)));
        Some(Self {
            hwnd,
            rx,
            api: None,
            playing: None,
        })
    }
    pub fn update(&mut self, app: &mut crate::App) {
        while let Ok(cmd) = self.rx.try_recv() {
            match cmd {
                0 => unsafe {
                    self.api = CoCreateInstance::<_, ITaskbarList3>(
                        &TaskbarList,
                        None,
                        CLSCTX_INPROC_SERVER,
                    )
                    .and_then(|t| {
                        t.HrInit()?;
                        Ok(t)
                    })
                    .ok();
                    self.playing = None;
                },
                1 => app.engine.send(crate::Command::Prev),
                2 => app.toggle(),
                3 => app.engine.send(crate::Command::Next),
                _ => {}
            }
        }
        let Some(api) = &self.api else { return };
        let playing = app.now.playing;
        if self.playing == Some(playing) {
            return;
        }
        let mut buttons = [THUMBBUTTON::default(); 3];
        for (i, b) in buttons.iter_mut().enumerate() {
            b.dwMask = THB_ICON | THB_TOOLTIP;
            b.iId = i as u32 + 1;
            let name = [
                "Anterior",
                if playing { "Pausa" } else { "Reproducir" },
                "Siguiente",
            ][i];
            for (c, v) in b.szTip.iter_mut().zip(name.encode_utf16()) {
                *c = v;
            }
            let mut pixels = [0u8; 32 * 32 * 4];
            let mut mask = [255u8; 32 * 4];
            for y in 0..32usize {
                for x in 0..32usize {
                    let u = if i == 0 { 31 - x } else { x };
                    let v = y.abs_diff(16);
                    let solid = if i == 1 && playing {
                        ((7..14).contains(&u) || (18..25).contains(&u)) && v <= 10
                    } else {
                        ((6..25).contains(&u) && v * 5 <= (25 - u) * 3)
                            || (i != 1 && (24..28).contains(&u) && v <= 11)
                    };
                    if solid {
                        let k = y * 32 + x;
                        pixels[4 * k..4 * k + 4].copy_from_slice(&[215, 226, 95, 255]);
                        mask[k / 8] &= !(128 >> (k % 8));
                    }
                }
            }
            b.hIcon = unsafe {
                CreateIcon(
                    HINSTANCE::default(),
                    32,
                    32,
                    1,
                    32,
                    mask.as_ptr(),
                    pixels.as_ptr(),
                )
            }
            .unwrap_or_default();
        }
        unsafe {
            let result = if self.playing.is_some() {
                api.ThumbBarUpdateButtons(self.hwnd, &buttons)
            } else {
                api.ThumbBarAddButtons(self.hwnd, &buttons)
            };
            for b in buttons {
                if !b.hIcon.is_invalid() {
                    let _ = DestroyIcon(b.hIcon);
                }
            }
            if result.is_ok() {
                self.playing = Some(playing)
            } else {
                self.api = None
            }
        }
    }
}
impl Drop for Bar {
    fn drop(&mut self) {
        SENDER.with(|s| s.replace(None));
        unsafe {
            RemoveWindowSubclass(self.hwnd.0 as _, Some(hook), 1);
            self.api = None;
            CoUninitialize();
        }
    }
}
