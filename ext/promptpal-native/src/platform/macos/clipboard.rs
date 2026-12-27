//! Pastes into the app in front, and puts back what the clipboard held. All
//! of it runs on the main thread.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardTypeString};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
};
use objc2_foundation::{NSArray, NSData, NSString};

/// Every type of every item.
type Items = Vec<Vec<(Retained<NSString>, Retained<NSData>)>>;

struct Saved {
    items: Items,
    /// The clipboard's, right after our own write.
    change_count: isize,
}

thread_local! {
    static SAVED: RefCell<Option<Saved>> = const { RefCell::new(None) };
}

/// Puts `text` on the clipboard and presses ⌘V. `false`: the user has to
/// press it, so the text stays there. With `restore`, call
/// [`restore_clipboard`] once the app has read it.
pub fn paste(text: &str, restore: bool) -> bool {
    let board = NSPasteboard::generalPasteboard();
    let may_paste = super::pasting_allowed();
    let items = if may_paste && restore {
        read_items(&board)
    } else {
        vec![]
    };
    board.clearContents();
    // SAFETY: a constant of AppKit.
    board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
    if !may_paste || !press_command_v() {
        return false;
    }
    SAVED.set(Some(Saved {
        items,
        change_count: board.changeCount(),
    }));
    true
}

/// Leaves the clipboard alone when something was copied since.
pub fn restore_clipboard() {
    let Some(saved) = SAVED.take() else {
        return;
    };
    let board = NSPasteboard::generalPasteboard();
    if saved.items.is_empty() || board.changeCount() != saved.change_count {
        return;
    }
    let items: Vec<_> = saved
        .items
        .iter()
        .map(|types| {
            let item = NSPasteboardItem::new();
            for (kind, data) in types {
                item.setData_forType(data, kind);
            }
            ProtocolObject::from_retained(item)
        })
        .collect();
    board.clearContents();
    board.writeObjects(&NSArray::from_retained_slice(&items));
}

fn read_items(board: &NSPasteboard) -> Items {
    let Some(items) = board.pasteboardItems() else {
        return vec![];
    };
    items
        .to_vec()
        .into_iter()
        .map(|item| {
            item.types()
                .to_vec()
                .into_iter()
                .filter_map(|kind| item.dataForType(&kind).map(|data| (kind, data)))
                .collect::<Vec<_>>()
        })
        .filter(|types| !types.is_empty())
        .collect()
}

fn press_command_v() -> bool {
    const KEY_V: u16 = 9;
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState);
    let key = |down| CGEvent::new_keyboard_event(source.as_deref(), KEY_V, down);
    let (Some(down), Some(up)) = (key(true), key(false)) else {
        return false;
    };
    for event in [&down, &up] {
        CGEvent::set_flags(Some(event), CGEventFlags::MaskCommand);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(event));
    }
    true
}
