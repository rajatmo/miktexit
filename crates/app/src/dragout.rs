//! Dragging the typeset equation out of the window into another program.
//!
//! What is dragged is a file, which every program that takes pictures
//! accepts. On Windows the shell does the work: it makes the data object
//! for the file and runs the drag. The window toolkit has no way to start
//! a drag, and on Linux there is no such shortcut, so there this is not
//! available.

use std::path::Path;

/// True where a drag can be started.
pub const AVAILABLE: bool = cfg!(windows);

/// Drags `file` from under the mouse, whose button must be down, and
/// returns when the user lets go: `true` if it was dropped somewhere that
/// took it. The window does not run while the drag lasts.
#[cfg(windows)]
pub fn drag_file(file: &Path) -> Result<bool, String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_NONE};
    use windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
    use windows::Win32::UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop};

    let describe = |e: windows::core::Error| format!("drag: {}", e.message());
    // SAFETY: plain calls into the shell on the thread that owns the
    // window, which the window toolkit has already set up for OLE (it
    // registers the window as a drop target). The interfaces are released
    // when they go out of scope.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(file.as_os_str()), None).map_err(describe)?;
        let data: IDataObject = item.BindToHandler(None, &BHID_DataObject).map_err(describe)?;
        let effect = SHDoDragDrop(GetActiveWindow(), &data, None, DROPEFFECT_COPY).map_err(describe)?;
        Ok(effect != DROPEFFECT_NONE)
    }
}

#[cfg(not(windows))]
pub fn drag_file(_file: &Path) -> Result<bool, String> {
    Err("dragging out is not available on this system".into())
}
