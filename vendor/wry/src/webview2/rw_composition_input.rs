// RW_KERNEL_MAX RC18 P3: spatial input on the HWND already owned by Wry.
// There is no additional WebView2 controller. Keyboard/IME are deliberately NOT
// synthesized into mouse events; native WebView2 focus remains responsible.
// This is a narrow implementation of mouse/wheel/leave/capture/focus; pointer,
// pen/touch, IME, drag/drop and cursor edge cases still require Windows QA.
use std::mem::size_of;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2CompositionController, ICoreWebView2Controller,
    COREWEBVIEW2_MOUSE_EVENT_KIND, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS,
    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
};
use windows::{
    core::Error,
    Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
};

const SUBCLASS_ID: usize = 0x5257_1803;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_RBUTTONDBLCLK: u32 = 0x0206;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_MBUTTONDBLCLK: u32 = 0x0209;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_XBUTTONDOWN: u32 = 0x020B;
const WM_XBUTTONUP: u32 = 0x020C;
const WM_XBUTTONDBLCLK: u32 = 0x020D;
const WM_MOUSEHWHEEL: u32 = 0x020E;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_SETFOCUS: u32 = 0x0007;
const WM_NCDESTROY: u32 = 0x0082;
const TME_LEAVE: u32 = 2;

#[repr(C)]
struct TrackMouseEvent {
    size: u32,
    flags: u32,
    target: HWND,
    hover_ms: u32,
}

#[link(name = "Comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(
        hwnd: HWND,
        proc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT>,
        id: usize,
        ref_data: usize,
    ) -> i32;
    fn RemoveWindowSubclass(
        hwnd: HWND,
        proc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT>,
        id: usize,
    ) -> i32;
    fn DefSubclassProc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
}
#[link(name = "User32")]
unsafe extern "system" {
    fn ScreenToClient(hwnd: HWND, point: *mut POINT) -> i32;
    fn SetCapture(hwnd: HWND) -> HWND;
    fn ReleaseCapture() -> i32;
    fn TrackMouseEvent(event: *mut TrackMouseEvent) -> i32;
    fn SetFocus(hwnd: HWND) -> HWND;
}

struct InputState {
    composition: ICoreWebView2CompositionController,
    base: ICoreWebView2Controller,
    installed: bool,
    tracking: bool,
    capture_depth: u32,
}

pub(super) struct WryCompositionInput {
    hwnd: HWND,
    state: Box<InputState>,
}

impl WryCompositionInput {
    pub(super) fn install(
        hwnd: HWND,
        composition: ICoreWebView2CompositionController,
        base: ICoreWebView2Controller,
    ) -> crate::Result<Self> {
        let mut state = Box::new(InputState {
            composition,
            base,
            installed: false,
            tracking: false,
            capture_depth: 0,
        });
        let ptr = (&mut *state as *mut InputState) as usize;
        let ok = unsafe { SetWindowSubclass(hwnd, Some(input_subclass), SUBCLASS_ID, ptr) };
        if ok == 0 { return Err(Error::from_thread().into()); }
        state.installed = true;
        Ok(Self { hwnd, state })
    }
    pub(super) fn detach(&mut self) {
        if self.state.installed {
            unsafe { RemoveWindowSubclass(self.hwnd, Some(input_subclass), SUBCLASS_ID); }
            self.state.installed = false;
        }
        if self.state.capture_depth != 0 {
            unsafe { ReleaseCapture(); }
            self.state.capture_depth = 0;
        }
    }
}
impl Drop for WryCompositionInput {
    fn drop(&mut self) { self.detach(); }
}

fn mouse_kind(message: u32) -> bool {
    matches!(message, WM_MOUSEMOVE|WM_MOUSELEAVE|WM_MOUSEWHEEL|WM_MOUSEHWHEEL|
        WM_LBUTTONDOWN|WM_LBUTTONUP|WM_LBUTTONDBLCLK|
        WM_RBUTTONDOWN|WM_RBUTTONUP|WM_RBUTTONDBLCLK|
        WM_MBUTTONDOWN|WM_MBUTTONUP|WM_MBUTTONDBLCLK|
        WM_XBUTTONDOWN|WM_XBUTTONUP|WM_XBUTTONDBLCLK)
}
fn button_down(message: u32) -> bool {
    matches!(message, WM_LBUTTONDOWN|WM_RBUTTONDOWN|WM_MBUTTONDOWN|WM_XBUTTONDOWN)
}
fn button_up(message: u32) -> bool {
    matches!(message, WM_LBUTTONUP|WM_RBUTTONUP|WM_MBUTTONUP|WM_XBUTTONUP)
}
fn signed16(word: usize) -> i32 { (word as u16 as i16) as i32 }

unsafe extern "system" fn input_subclass(
    hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM, _: usize, data: usize,
) -> LRESULT {
    if data == 0 { return unsafe { DefSubclassProc(hwnd, message, wp, lp) }; }
    // Subclass ref_data is the InputState pointer installed by SetWindowSubclass.
    // It remains alive until the subclass is removed on its owning HWND thread.
    let state = unsafe { &mut *(data as *mut InputState) };
    if message == WM_NCDESTROY {
        state.installed = false;
        unsafe { RemoveWindowSubclass(hwnd, Some(input_subclass), SUBCLASS_ID) };
        return unsafe { DefSubclassProc(hwnd, message, wp, lp) };
    }
    if message == WM_CAPTURECHANGED { state.capture_depth = 0; }
    if message == WM_SETFOCUS {
        let _ = unsafe { state.base.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
    }
    if !mouse_kind(message) { return unsafe { DefSubclassProc(hwnd, message, wp, lp) }; }

    let mut point = POINT {
        x: signed16(lp.0 as usize),
        y: signed16((lp.0 as usize) >> 16),
    };
    let mut keys = (wp.0 as u32) & 0xFFFF;
    let mut mouse_data = 0u32;
    if message == WM_MOUSEWHEEL || message == WM_MOUSEHWHEEL {
        // Wheel LPARAM is in screen coordinates, all other mouse LPARAMs are client.
        let _ = unsafe { ScreenToClient(hwnd, &mut point) };
        mouse_data = (wp.0 >> 16) as u16 as i16 as i32 as u32;
    } else if matches!(message, WM_XBUTTONDOWN|WM_XBUTTONUP|WM_XBUTTONDBLCLK) {
        mouse_data = ((wp.0 >> 16) as u16) as u32;
    } else if message == WM_MOUSELEAVE {
        state.tracking = false;
        point.x = 0;
        point.y = 0;
        keys = 0;
    } else if message == WM_MOUSEMOVE && !state.tracking {
        let mut event = TrackMouseEvent {
            size: size_of::<TrackMouseEvent>() as u32,
            flags: TME_LEAVE,
            target: hwnd,
            hover_ms: 0,
        };
        if unsafe { TrackMouseEvent(&mut event) } != 0 { state.tracking = true; }
    }
    if button_down(message) {
        state.capture_depth = state.capture_depth.saturating_add(1);
        unsafe { SetCapture(hwnd) };
        unsafe { SetFocus(hwnd) };
    }
    if button_up(message) {
        state.capture_depth = state.capture_depth.saturating_sub(1);
        if state.capture_depth == 0 { unsafe { ReleaseCapture() }; }
    }
    // The WebView2 Win32 bindings use transparent i32 newtypes for these values;
    // supported messages and key bits have exactly the WebView2 numeric encoding.
    let kind = COREWEBVIEW2_MOUSE_EVENT_KIND(message as i32);
    let virtual_keys = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(keys as i32);
    if unsafe { state.composition.SendMouseInput(kind, virtual_keys, mouse_data, point) }.is_ok() {
        return LRESULT(0);
    }
    // Fail open to Wry's original message chain if the WebView2 host rejects it.
    unsafe { DefSubclassProc(hwnd, message, wp, lp) }
}
