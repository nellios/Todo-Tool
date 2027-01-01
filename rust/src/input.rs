use crate::platform::{enqueue, Event};
use std::{cell::RefCell, collections::HashMap};
use windows::Win32::{
    Foundation::*,
    UI::{
        Input::{Ime::*, KeyboardAndMouse::*},
        Shell::*,
        WindowsAndMessaging::*,
    },
};

#[derive(Default)]
struct InputState {
    composing: bool,
    candidate_enter: bool,
}
thread_local! { static INPUTS: RefCell<HashMap<isize, InputState>> = RefCell::new(HashMap::new()); }

pub fn attach(hwnd: HWND) -> Result<(), String> {
    INPUTS.with(|inputs| {
        inputs
            .borrow_mut()
            .insert(hwnd.0 as isize, InputState::default());
    });
    unsafe {
        SetWindowSubclass(hwnd, Some(input_proc), 1, 0)
            .ok()
            .map_err(|error| error.to_string())
    }
}

pub fn composing(hwnd: HWND) -> bool {
    INPUTS.with(|inputs| {
        inputs
            .borrow()
            .get(&(hwnd.0 as isize))
            .is_some_and(|state| state.composing)
    })
}

unsafe extern "system" fn input_proc(
    hwnd: HWND,
    message: u32,
    parameter: WPARAM,
    data: LPARAM,
    _subclass: usize,
    _reference: usize,
) -> LRESULT {
    std::panic::catch_unwind(|| input_message(hwnd, message, parameter, data)).unwrap_or_else(
        |_| {
            eprintln!("Rust 输入回调异常，交回原生控件");
            DefSubclassProc(hwnd, message, parameter, data)
        },
    )
}

unsafe fn input_message(hwnd: HWND, message: u32, parameter: WPARAM, data: LPARAM) -> LRESULT {
    let key = parameter.0 as u16;
    if message == WM_NCDESTROY {
        INPUTS.with(|inputs| {
            inputs.borrow_mut().remove(&(hwnd.0 as isize));
        });
        let _ = RemoveWindowSubclass(hwnd, Some(input_proc), 1);
        return DefSubclassProc(hwnd, message, parameter, data);
    }
    if message == WM_GETDLGCODE && [VK_RETURN.0, VK_ESCAPE.0].contains(&key) {
        return LRESULT(DLGC_WANTALLKEYS as isize);
    }
    let mut consume = false;
    let mut submit = false;
    let native_composing = if message == WM_KEYDOWN && key == VK_RETURN.0 {
        let context = ImmGetContext(hwnd);
        if !context.0.is_null() {
            let active = ImmGetCompositionStringW(context, GCS_COMPSTR, None, 0) > 0;
            let _ = ImmReleaseContext(hwnd, context);
            active
        } else {
            false
        }
    } else {
        false
    };
    let parent = if message == WM_SETFOCUS || message == WM_KEYDOWN && key == VK_ESCAPE.0 {
        GetParent(hwnd).unwrap_or_default()
    } else {
        HWND::default()
    };
    INPUTS.with(|inputs| {
        let mut inputs = inputs.borrow_mut();
        let Some(state) = inputs.get_mut(&(hwnd.0 as isize)) else {
            return;
        };
        match message {
            WM_KILLFOCUS => {
                state.composing = false;
                state.candidate_enter = false;
            }
            WM_SETFOCUS if !crate::menu::tracking() => enqueue(Event::Recent(parent)),
            WM_IME_STARTCOMPOSITION => state.composing = true,
            WM_IME_ENDCOMPOSITION => state.composing = false,
            WM_KEYUP if key == VK_RETURN.0 => state.candidate_enter = false,
            WM_KEYDOWN if key == VK_RETURN.0 => {
                if state.composing || native_composing {
                    state.candidate_enter = true;
                } else {
                    consume = true;
                    submit = !state.candidate_enter && data.0 & (1 << 30) == 0;
                }
            }
            WM_CHAR if key == 13 => consume = true,
            WM_KEYDOWN if key == VK_ESCAPE.0 && !state.composing => {
                enqueue(Event::Escape(parent));
                consume = true;
            }
            _ => {}
        }
    });
    if submit {
        enqueue(Event::Submit(hwnd));
    }
    if consume {
        LRESULT(0)
    } else {
        DefSubclassProc(hwnd, message, parameter, data)
    }
}
