//! Reads the window in front: a picture of it, and Vision to find the text.
//! The picture never leaves this function's callbacks.

use std::sync::Arc;

use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::NSWorkspace;
use objc2_core_foundation::{CFDictionary, CFNumber, CFString, CFType};
use objc2_core_graphics::{
    CGImage, CGWindowID, CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID,
    kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSString};
use objc2_screen_capture_kit::{
    SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration, SCWindow,
};
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};
use promptpal_core::screen::holds_secrets;

/// Smaller windows are panels and the like.
const MIN_SIZE: f64 = 150.0;
/// Vision gives guesses 0.3 and what it is sure of 1.
const MIN_CONFIDENCE: f32 = 0.5;

/// Calls `reply` on another thread with the lines of the window in front,
/// from top to bottom. Drops it when they can not be read or should not be.
/// Runs on the main thread, without holding it up.
pub fn read_screen(reply: impl Fn(Vec<String>) + Send + Sync + 'static) {
    if !super::screen_allowed() {
        return;
    }
    let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return;
    };
    if app
        .bundleIdentifier()
        .is_some_and(|id| holds_secrets(&id.to_string()))
    {
        return;
    }
    let candidates = windows_of(app.processIdentifier());
    let reply = Arc::new(reply);
    let found = RcBlock::new(
        move |content: *mut SCShareableContent, _error: *mut NSError| {
            // SAFETY: the system passes the content, or null, that lives during
            // the call.
            let Some(content) = (unsafe { content.as_ref() }) else {
                return;
            };
            if let Some(window) = first_of(&candidates, content) {
                let reply = reply.clone();
                capture(&window, move |image| reply(lines_in(image)));
            }
        },
    );
    // SAFETY: the block may be called on any thread: it holds only `Send` and
    // `Sync` values.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            true, true, &found,
        );
    }
}

/// The app's ordinary windows on the screen, the one in front first.
/// ScreenCaptureKit does not tell which that is.
fn windows_of(app: libc::pid_t) -> Vec<CGWindowID> {
    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(windows) = CGWindowListCopyWindowInfo(options, kCGNullWindowID) else {
        return vec![];
    };
    // SAFETY: the list holds dictionaries with these constants and other
    // strings for keys.
    let (windows, id, layer, owner) = unsafe {
        (
            windows.cast_unchecked::<CFDictionary<CFString, CFType>>(),
            kCGWindowNumber,
            kCGWindowLayer,
            kCGWindowOwnerPID,
        )
    };
    windows
        .iter()
        .filter_map(|window| {
            let number = |key| window.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
            (number(owner) == Some(app.into()) && number(layer) == Some(0))
                .then(|| number(id))
                .flatten()
        })
        .filter_map(|id| CGWindowID::try_from(id).ok())
        .collect()
}

fn first_of(ids: &[CGWindowID], content: &SCShareableContent) -> Option<Retained<SCWindow>> {
    // SAFETY: plain getters.
    let windows = unsafe { content.windows() }.to_vec();
    ids.iter().find_map(|&id| {
        let window = windows
            .iter()
            .find(|window| unsafe { window.windowID() } == id)?;
        let size = unsafe { window.frame() }.size;
        (size.width >= MIN_SIZE && size.height >= MIN_SIZE).then(|| window.clone())
    })
}

/// Takes a picture of `window` alone, whatever covers it, in full
/// resolution.
fn capture(window: &SCWindow, reply: impl Fn(&CGImage) + Send + 'static) {
    let taken = RcBlock::new(move |image: *mut CGImage, _error: *mut NSError| {
        // SAFETY: the system passes a picture, or null, that lives during the
        // call.
        if let Some(image) = unsafe { image.as_ref() } {
            reply(image);
        }
    });
    // SAFETY: initializers and setters with values in range; the block may be
    // called on any thread, as `reply` is `Send`, and once.
    unsafe {
        let filter =
            SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), window);
        let scale = f64::from(filter.pointPixelScale());
        let size = filter.contentRect().size;
        let config = SCStreamConfiguration::new();
        config.setWidth((size.width * scale) as usize);
        config.setHeight((size.height * scale) as usize);
        config.setShowsCursor(false);
        config.setIgnoreShadowsSingleWindow(true);
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            &filter,
            &config,
            Some(&taken),
        );
    }
}

/// Takes about half a second.
fn lines_in(image: &CGImage) -> Vec<String> {
    let request = VNRecognizeTextRequest::new();
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    request.setRecognitionLanguages(&NSArray::from_retained_slice(&[
        NSString::from_str("zh-Hans"),
        NSString::from_str("en-US"),
    ]));
    // It would turn names and code into dictionary words.
    request.setUsesLanguageCorrection(false);
    // SAFETY: there are no options to be of a wrong type.
    let handler = unsafe {
        VNImageRequestHandler::initWithCGImage_options(
            VNImageRequestHandler::alloc(),
            image,
            &NSDictionary::new(),
        )
    };
    let requests = NSArray::<VNRequest>::from_slice(&[&request]);
    if handler.performRequests_error(&requests).is_err() {
        return vec![];
    }
    let mut lines: Vec<(f64, String)> = request
        .results()
        .into_iter()
        .flat_map(|found| found.to_vec())
        .filter_map(|line| {
            let text = line.topCandidates(1).firstObject()?;
            // SAFETY: a plain getter. Its origin is the bottom left corner.
            let bottom = unsafe { line.boundingBox() }.origin.y;
            (text.confidence() >= MIN_CONFIDENCE).then(|| (bottom, text.string().to_string()))
        })
        .collect();
    lines.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    lines.into_iter().map(|(_, text)| text).collect()
}
