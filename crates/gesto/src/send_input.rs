use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, SendInput};

/// `dwExtraInfo` of every event Gesto generates ("GEST").
pub(crate) const MARKER: usize = 0x4745_5354;

/// Inserts the events into the input stream in one piece and returns how many were accepted.
pub(crate) fn send_input(inputs: &[INPUT]) -> usize {
    // SAFETY: The slice is valid for the call, and the size is that of its elements.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    sent as usize
}
