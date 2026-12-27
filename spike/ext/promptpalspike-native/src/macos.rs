//! macOS probes. All but the permission checks and `mouse_location` run on the
//! main thread.

use std::cell::{OnceCell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardTypeString, NSWorkspace};
use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType,
    CGPreflightListenEventAccess, CGPreflightPostEventAccess, CGRequestListenEventAccess,
    CGRequestPostEventAccess,
};
use objc2_foundation::{NSArray, NSData, NSString, NSURL};
use tokio::sync::mpsc::UnboundedSender;

use crate::{ScreenPoint, TapEvent};

struct Tap {
    events: UnboundedSender<TapEvent>,
    port: OnceCell<CFRetained<CFMachPort>>,
}

static STARTED: AtomicBool = AtomicBool::new(false);

/// Listen-only, so Input Monitoring is enough. An active tap, as the Swift app
/// has, needs "System & App Protection Override" since macOS 27.3. Without the
/// permission a tap can still be created but hears only this app, hence the
/// check first.
pub fn start_tap(events: UnboundedSender<TapEvent>) -> bool {
    if !listen_allowed() || STARTED.swap(true, Ordering::SeqCst) {
        return false;
    }
    let mask = (1u64 << CGEventType::FlagsChanged.0) | (1u64 << CGEventType::KeyDown.0);
    let tap = Box::into_raw(Box::new(Tap {
        events,
        port: OnceCell::new(),
    }));
    // SAFETY: `tap` lives until the process ends, unless creation fails, when
    // no callback can hold it.
    let port = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            mask,
            Some(on_event),
            tap.cast(),
        )
    };
    let source = port
        .as_ref()
        .and_then(|port| CFMachPort::new_run_loop_source(None, Some(port), 0));
    let (Some(port), Some(source), Some(run_loop)) = (port, source, CFRunLoop::main()) else {
        // SAFETY: made above by `Box::into_raw`, and no tap uses it.
        drop(unsafe { Box::from_raw(tap) });
        STARTED.store(false, Ordering::SeqCst);
        return false;
    };
    // SAFETY: a constant of CoreFoundation.
    run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    CGEvent::tap_enable(&port, true);
    // SAFETY: as above; the callback runs on this same main thread.
    let _ = unsafe { &*tap }.port.set(port);
    true
}

unsafe extern "C-unwind" fn on_event(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    info: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: `start_tap` passes a `Tap` that is never freed once a tap exists.
    let tap = unsafe { &*info.cast::<Tap>() };
    let sent = match kind {
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            if let Some(port) = tap.port.get() {
                CGEvent::tap_enable(port, true);
            }
            TapEvent::Reenabled
        }
        CGEventType::FlagsChanged => {
            // SAFETY: the system passes a live event.
            let flags = CGEvent::flags(Some(unsafe { event.as_ref() }));
            TapEvent::Option(flags.contains(CGEventFlags::MaskAlternate))
        }
        _ => TapEvent::OtherKey,
    };
    let _ = tap.events.send(sent);
    event.as_ptr()
}

pub fn listen_allowed() -> bool {
    CGPreflightListenEventAccess()
}

/// The request only lists the app: macOS 27.3 shows no prompt, so the settings
/// page is opened as well.
pub fn request_listen() {
    if CGRequestListenEventAccess() {
        return;
    }
    open_privacy_page("Privacy_ListenEvent");
}

pub fn post_allowed() -> bool {
    CGPreflightPostEventAccess()
}

/// On macOS 27.3 this anchor opens "System & App Protection Override".
pub fn request_post() {
    if !CGRequestPostEventAccess() {
        open_privacy_page("Privacy_Accessibility");
    }
}

fn open_privacy_page(anchor: &str) {
    let page = format!("x-apple.systempreferences:com.apple.preference.security?{anchor}");
    if let Some(url) = NSURL::URLWithString(&NSString::from_str(&page)) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

/// Every type of every clipboard item, and the change count of our own write.
struct Saved {
    items: Vec<Vec<(Retained<NSString>, Retained<NSData>)>>,
    change_count: isize,
}

thread_local! {
    static SAVED: RefCell<Option<Saved>> = const { RefCell::new(None) };
}

/// The Swift app's `ClipboardService.pasteText`, its restore split off.
pub fn paste(text: &str) -> bool {
    if !post_allowed() {
        return false;
    }
    let board = NSPasteboard::generalPasteboard();
    let items = board.pasteboardItems().map_or_else(Vec::new, |items| {
        let pairs = |item: Retained<NSPasteboardItem>| {
            let types = item.types().to_vec();
            types
                .into_iter()
                .filter_map(|kind| item.dataForType(&kind).map(|data| (kind, data)))
                .collect::<Vec<_>>()
        };
        items.to_vec().into_iter().map(pairs).collect()
    });
    board.clearContents();
    // SAFETY: a constant of AppKit.
    board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
    let change_count = board.changeCount();
    SAVED.set(Some(Saved {
        items,
        change_count,
    }));
    press_command_v()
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

pub fn restore_clipboard() -> bool {
    let Some(saved) = SAVED.take() else {
        return false;
    };
    let board = NSPasteboard::generalPasteboard();
    if saved.items.is_empty() || board.changeCount() != saved.change_count {
        return false;
    }
    let items: Vec<_> = saved
        .items
        .iter()
        .map(|pairs| {
            let item = NSPasteboardItem::new();
            for (kind, data) in pairs {
                item.setData_forType(data, kind);
            }
            ProtocolObject::from_retained(item)
        })
        .collect();
    board.clearContents();
    board.writeObjects(&NSArray::from_retained_slice(&items))
}

pub fn mouse_location() -> ScreenPoint {
    let event = CGEvent::new(None);
    let point = CGEvent::location(event.as_deref());
    ScreenPoint {
        x: point.x,
        y: point.y,
    }
}

pub fn frontmost_app() -> String {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|app| app.bundleIdentifier())
        .map(|id| id.to_string())
        .unwrap_or_default()
}
