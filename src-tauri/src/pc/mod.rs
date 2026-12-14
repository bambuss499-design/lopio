//! PC control primitives shared by the tools.

pub mod apps;
pub mod capture;
pub mod input;
pub mod uia;

use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON};

pub fn esc_pressed() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000 != 0 }
}

pub fn left_button_down() -> bool {
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0 }
}

/// Stop instantly when the user presses Esc or grabs the mouse.
/// `holding` = our tool is currently holding the left button down: then a
/// *release* means the user took over; otherwise a *press* means they did.
pub fn interrupted(holding: bool) -> bool {
    if esc_pressed() {
        return true;
    }
    if holding {
        !left_button_down()
    } else {
        left_button_down()
    }
}

pub const STOPPED_MSG: &str = "Stopped — you pressed Esc or grabbed the mouse";
