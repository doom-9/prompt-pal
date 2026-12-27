//! Hears the modifier keys, and that other keys are pressed, in every app.

use std::cell::OnceCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType,
};
use promptpal_core::voice::Input;
use tokio::sync::mpsc::UnboundedSender;

struct Tap {
    inputs: UnboundedSender<Input>,
    port: OnceCell<CFRetained<CFMachPort>>,
}

static LISTENING: AtomicBool = AtomicBool::new(false);

/// Listen-only, so Input Monitoring is enough: a tap that could change
/// events needs "System & App Protection Override" since macOS 27.3.
/// Without the permission a tap can still be created but hears only this
/// app, hence the check first. Runs on the main thread.
pub fn listen_for_keys(inputs: UnboundedSender<Input>) -> bool {
    if !super::listening_allowed() || LISTENING.swap(true, Ordering::SeqCst) {
        return false;
    }
    let mask = (1u64 << CGEventType::FlagsChanged.0) | (1u64 << CGEventType::KeyDown.0);
    let tap = Box::into_raw(Box::new(Tap {
        inputs,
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
        LISTENING.store(false, Ordering::SeqCst);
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
    // SAFETY: `listen_for_keys` passes a `Tap` that is never freed once a tap
    // exists.
    let tap = unsafe { &*info.cast::<Tap>() };
    let input = match kind {
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            if let Some(port) = tap.port.get() {
                CGEvent::tap_enable(port, true);
            }
            // Option may have been let go unheard: recording would go on.
            modifiers(CGEventSource::flags_state(
                CGEventSourceStateID::CombinedSessionState,
            ))
        }
        // SAFETY: the system passes a live event.
        CGEventType::FlagsChanged => modifiers(CGEvent::flags(Some(unsafe { event.as_ref() }))),
        _ => Input::OtherKey,
    };
    let _ = tap.inputs.send(input);
    event.as_ptr()
}

fn modifiers(flags: CGEventFlags) -> Input {
    Input::Modifiers {
        option: flags.contains(CGEventFlags::MaskAlternate),
        others: flags.intersects(
            CGEventFlags::MaskCommand | CGEventFlags::MaskControl | CGEventFlags::MaskShift,
        ),
    }
}
