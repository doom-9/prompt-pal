//! Pauses and resumes the player in use, through the private MediaRemote
//! framework: there is no public way. Without it nothing is paused.

use std::ffi::c_void;
use std::mem;
use std::ptr::{self, NonNull};
use std::sync::OnceLock;

use block2::{Block, RcBlock};
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, kAudioHardwarePropertyProcessObjectList,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
    kAudioProcessPropertyIsRunningOutput, kAudioProcessPropertyPID,
};
use objc2_core_foundation::{CFArray, CFNumber, CFType};
use promptpal_core::media::{AudioProcess, other_playing_pids, pause_succeeded};

/// `MRMediaRemoteSendCommandToApp(command, options, origin, app, flags,
/// queue, completion)`: with no app named, the one that plays.
type SendCommand = unsafe extern "C-unwind" fn(
    u32,
    *const c_void,
    *const c_void,
    *const c_void,
    u32,
    *const DispatchQueue,
    *const Block<dyn Fn(u32, *const CFArray)>,
) -> u8;

const PLAY: u32 = 0;
const PAUSE: u32 = 1;

/// Pauses what plays. `reply` tells whether something was paused, on any
/// thread. CoreAudio may block.
pub fn pause_media(reply: impl Fn(bool) + Send + Clone + 'static) {
    if other_playing_pids(&audio_processes(), own_pid()).is_empty() {
        return reply(false);
    }
    let answer = reply.clone();
    let sent = send(PAUSE, move |error, statuses| {
        answer(pause_succeeded(error, &statuses));
    });
    if !sent {
        reply(false);
    }
}

pub fn resume_media() {
    send(PLAY, |_, _| ());
}

fn send(command: u32, reply: impl Fn(u32, Vec<u32>) + Send + 'static) -> bool {
    let Some(send_command) = send_command() else {
        return false;
    };
    let queue = DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
        DispatchQoS::UserInitiated,
    ));
    let completion = RcBlock::new(move |error: u32, statuses: *const CFArray| {
        // SAFETY: the system passes an array, or null, that lives during the
        // call.
        reply(
            error,
            unsafe { statuses.as_ref() }.map_or_else(Vec::new, numbers),
        );
    });
    // SAFETY: the signature is the one the Swift app has used; MediaRemote
    // copies the block, which may be called on any thread as `reply` is
    // `Send`, and once.
    let sent = unsafe {
        send_command(
            command,
            ptr::null(),
            ptr::null(),
            ptr::null(),
            0,
            &raw const *queue,
            &raw const *completion,
        )
    };
    sent != 0
}

fn numbers(array: &CFArray) -> Vec<u32> {
    // SAFETY: the array holds CoreFoundation objects, of whatever type.
    let array = unsafe { array.cast_unchecked::<CFType>() };
    array
        .iter()
        .filter_map(|value| value.downcast_ref::<CFNumber>()?.as_i64())
        .filter_map(|value| u32::try_from(value).ok())
        .collect()
}

fn send_command() -> Option<SendCommand> {
    static SEND: OnceLock<Option<SendCommand>> = OnceLock::new();
    *SEND.get_or_init(|| {
        const PATH: &std::ffi::CStr =
            c"/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote";
        // SAFETY: a system framework, which stays loaded.
        let framework = unsafe { libc::dlopen(PATH.as_ptr(), libc::RTLD_LAZY) };
        if framework.is_null() {
            return None;
        }
        // SAFETY: `framework` was just opened.
        let symbol = unsafe { libc::dlsym(framework, c"MRMediaRemoteSendCommandToApp".as_ptr()) };
        // SAFETY: the symbol is a function of this signature.
        (!symbol.is_null()).then(|| unsafe { mem::transmute::<*mut c_void, SendCommand>(symbol) })
    })
}

/// The processes that use audio; none before macOS 14.2, which cannot tell.
fn audio_processes() -> Vec<AudioProcess> {
    objects(
        kAudioObjectSystemObject as AudioObjectID,
        kAudioHardwarePropertyProcessObjectList,
    )
    .into_iter()
    .map(|process| AudioProcess {
        is_running_output: number(process, kAudioProcessPropertyIsRunningOutput)
            .is_some_and(|running| running != 0),
        pid: number(process, kAudioProcessPropertyPID).map(u32::cast_signed),
    })
    .collect()
}

fn own_pid() -> i32 {
    std::process::id().cast_signed()
}

fn address(selector: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    }
}

/// A property that is a list of objects.
fn objects(object: AudioObjectID, selector: u32) -> Vec<AudioObjectID> {
    const ITEM: usize = size_of::<AudioObjectID>();
    let mut address = address(selector);
    let mut size = 0u32;
    // SAFETY: the pointers are to live values of the types asked for.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            object,
            NonNull::from(&mut address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
        )
    };
    if status != 0 || size == 0 {
        return vec![];
    }
    let mut list: Vec<AudioObjectID> = vec![0; size as usize / ITEM];
    // SAFETY: `list` has room for `size` bytes, and `size` becomes what was
    // written.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(list.as_mut_slice()).cast(),
        )
    };
    if status != 0 {
        return vec![];
    }
    list.truncate(size as usize / ITEM);
    list
}

/// A property of 32 bits.
fn number(object: AudioObjectID, selector: u32) -> Option<u32> {
    let mut address = address(selector);
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the pointers are to live values, `value` of `size` bytes.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    (status == 0).then_some(value)
}
