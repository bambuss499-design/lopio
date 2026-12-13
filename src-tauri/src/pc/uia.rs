//! Read the UI with Windows UI Automation: an indented tree of visible
//! elements (control type, name, rectangle) the model can reason over.

use windows::core::BSTR;
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTreeWalker,
    UIA_CONTROLTYPE_ID,
};

const MAX_NODES: usize = 220;
const MAX_DEPTH: usize = 10;

fn control_type_name(ct: i32) -> &'static str {
    match ct {
        50000 => "Button",
        50001 => "Calendar",
        50002 => "CheckBox",
        50003 => "ComboBox",
        50004 => "Edit",
        50005 => "Hyperlink",
        50006 => "Image",
        50007 => "ListItem",
        50008 => "List",
        50009 => "Menu",
        50010 => "MenuItem",
        50011 => "ProgressBar",
        50012 => "RadioButton",
        50013 => "ScrollBar",
        50014 => "Slider",
        50015 => "Spinner",
        50016 => "StatusBar",
        50017 => "Tab",
        50018 => "TabItem",
        50019 => "Text",
        50020 => "ToolBar",
        50021 => "ToolTip",
        50022 => "Tree",
        50023 => "TreeItem",
        50024 => "Custom",
        50025 => "Group",
        50026 => "Thumb",
        50027 => "DataGrid",
        50028 => "DataItem",
        50029 => "Document",
        50030 => "SplitButton",
        50031 => "Window",
        50032 => "Pane",
        50033 => "Header",
        50034 => "HeaderItem",
        50035 => "Table",
        50036 => "TitleBar",
        50037 => "Separator",
        _ => "Element",
    }
}

fn bstr(s: BSTR) -> String {
    s.to_string()
}

unsafe fn walk(
    walker: &IUIAutomationTreeWalker,
    element: &IUIAutomationElement,
    depth: usize,
    out: &mut String,
    nodes: &mut usize,
) {
    if *nodes >= MAX_NODES || depth > MAX_DEPTH {
        return;
    }
    let name = element.CurrentName().map(bstr).unwrap_or_default();
    let ct = element.CurrentControlType().unwrap_or(UIA_CONTROLTYPE_ID(0));
    let rect = element.CurrentBoundingRectangle().unwrap_or(RECT::default());
    let offscreen = element.CurrentIsOffscreen().unwrap_or(BOOL(0)).as_bool();

    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    let interesting = !name.trim().is_empty()
        || matches!(ct.0, 50000 | 50002 | 50003 | 50004 | 50005 | 50008 | 50018 | 50019 | 50031);
    if interesting && w > 0 && h > 0 {
        let indent = "  ".repeat(depth);
        let nm = name.replace('\n', " ").trim().to_string();
        out.push_str(&format!(
            "{indent}[{}] {} ({}x{} at {},{}){}\n",
            control_type_name(ct.0),
            if nm.is_empty() { "—" } else { &nm },
            w,
            h,
            rect.left,
            rect.top,
            if offscreen { " [offscreen]" } else { "" }
        ));
        *nodes += 1;
    }

    // Children, then siblings.
    if let Ok(child) = walker.GetFirstChildElement(element) {
        walk(walker, &child, depth + 1, out, nodes);
    }
    let mut sibling = element.clone();
    while let Ok(next) = walker.GetNextSiblingElement(&sibling) {
        if *nodes >= MAX_NODES {
            break;
        }
        walk(walker, &next, depth + 1, out, nodes);
        sibling = next;
    }
}

/// The on-screen UI as indented text, in absolute virtual-desktop pixels.
pub fn read_screen() -> Result<String, String> {
    unsafe {
        // Ignore the result: the thread may already be initialized.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("UI Automation unavailable: {e}"))?;
        let root = automation
            .GetRootElement()
            .map_err(|e| format!("Cannot access the desktop: {e}"))?;
        let walker = automation
            .ControlViewWalker()
            .map_err(|e| format!("UI tree walker failed: {e}"))?;
        let mut out = String::new();
        let mut nodes = 0usize;
        walk(&walker, &root, 0, &mut out, &mut nodes);
        if out.trim().is_empty() {
            Ok("No UI elements could be read from the screen.".into())
        } else {
            Ok(format!(
                "UI elements (absolute screen coordinates, {nodes} shown):\n{out}"
            ))
        }
    }
}
