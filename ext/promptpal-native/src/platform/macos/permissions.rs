//! What the user allowed in System Settings. macOS answers a running process
//! as it did the first time, so a grant may need the app to start again.

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_app_kit::NSWorkspace;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_graphics::{
    CGPreflightListenEventAccess, CGPreflightPostEventAccess, CGPreflightScreenCaptureAccess,
    CGRequestListenEventAccess, CGRequestPostEventAccess, CGRequestScreenCaptureAccess,
};
use objc2_foundation::{NSString, NSURL};
use promptpal_core::voice::Microphone;

pub fn listening_allowed() -> bool {
    CGPreflightListenEventAccess()
}

/// The request only lists the app: macOS 27.3 shows no prompt, so the
/// settings page is opened as well.
pub fn request_listening() {
    if !CGRequestListenEventAccess() {
        open_privacy_page("Privacy_ListenEvent");
    }
}

pub fn pasting_allowed() -> bool {
    CGPreflightPostEventAccess()
}

/// On macOS 27.3 this page is "System & App Protection Override".
pub fn request_pasting() {
    if !CGRequestPostEventAccess() {
        open_privacy_page("Privacy_Accessibility");
    }
}

pub fn screen_allowed() -> bool {
    CGPreflightScreenCaptureAccess()
}

pub fn request_screen() {
    if !CGRequestScreenCaptureAccess() {
        open_privacy_page("Privacy_ScreenCapture");
    }
}

pub fn microphone() -> Microphone {
    // SAFETY: a constant of AVFoundation.
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else {
        return Microphone::Denied;
    };
    // SAFETY: audio is one of the two types this may be asked for.
    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) } {
        AVAuthorizationStatus::NotDetermined => Microphone::NotAsked,
        AVAuthorizationStatus::Authorized => Microphone::Allowed,
        _ => Microphone::Denied,
    }
}

pub fn request_microphone() {
    match microphone() {
        Microphone::NotAsked => ask_for_microphone(|_| ()),
        Microphone::Allowed => {}
        Microphone::Denied => open_privacy_page("Privacy_Microphone"),
    }
}

/// macOS asks the user; `answer` is called on any thread.
pub fn ask_for_microphone(answer: impl Fn(Microphone) + Send + 'static) {
    // SAFETY: a constant of AVFoundation.
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else {
        return answer(Microphone::Denied);
    };
    let handler = RcBlock::new(move |allowed: Bool| {
        answer(if allowed.as_bool() {
            Microphone::Allowed
        } else {
            Microphone::Denied
        });
    });
    // SAFETY: the block may be called on any thread: `answer` is `Send` and
    // called once. The app's Info.plist says what the microphone is for.
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &handler) };
}

fn open_privacy_page(anchor: &str) {
    let page = format!("x-apple.systempreferences:com.apple.preference.security?{anchor}");
    if let Some(url) = NSURL::URLWithString(&NSString::from_str(&page)) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}
