//! Voice input as a whole: what the Swift app's `VoiceInputController` did,
//! and what may come late or go wrong.

use std::time::Duration;

use promptpal_core::config::VoiceConfig;
use promptpal_core::media::PauseId;
use promptpal_core::voice::{Effect, Input, Microphone, Phase, Ticket, Voice};

const PRESS: Input = Input::Modifiers {
    option: true,
    others: false,
};
const RELEASE: Input = Input::Modifiers {
    option: false,
    others: false,
};

fn voice() -> Voice {
    let mut voice = Voice::new(VoiceConfig::default());
    voice.microphone = Microphone::Allowed;
    voice
}

/// Holds Option until recording starts.
fn record(voice: &mut Voice) -> (Ticket, Vec<Effect>) {
    let [Effect::StartHoldTimer(held, delay)] = voice.handle(PRESS)[..] else {
        panic!("no timer");
    };
    assert_eq!(delay, Duration::from_millis(250));
    let effects = voice.handle(Input::HoldElapsed(held));
    let Some(Effect::StartRecording(ticket)) = effects.last() else {
        panic!("not recording: {effects:?}");
    };
    (*ticket, effects)
}

/// Records and lets go: the model is asked for the text.
fn transcribe(voice: &mut Voice) -> Ticket {
    let (ticket, _) = record(voice);
    assert_eq!(voice.handle(RELEASE)[0], Effect::StopRecording(ticket));
    assert_eq!(voice.phase(), &Phase::Transcribing);
    let effects = voice.handle(Input::Recorded(ticket, Some(b"WAV".to_vec())));
    assert_eq!(effects, [Effect::Transcribe(ticket, b"WAV".to_vec())]);
    ticket
}

fn pause_id(effects: &[Effect]) -> PauseId {
    let id = effects.iter().find_map(|effect| match effect {
        Effect::PauseMedia(id) => Some(*id),
        _ => None,
    });
    id.expect("media paused")
}

fn text(text: &str) -> Result<String, String> {
    Ok(text.to_owned())
}

#[test]
fn speaks_a_text_into_the_app_in_front() {
    let mut voice = voice();
    let ticket = transcribe(&mut voice);
    let effects = voice.handle(Input::Transcribed(ticket, text("你好")));
    assert_eq!(
        effects,
        [Effect::Paste {
            ticket,
            text: "你好".into(),
            restore_clipboard: true
        }]
    );
    assert!(voice.handle(Input::Pasted(ticket, true)).is_empty());
    assert_eq!(voice.phase(), &Phase::Idle);
}

#[test]
fn says_so_when_the_text_was_only_copied() {
    let mut voice = voice();
    let ticket = transcribe(&mut voice);
    let _ = voice.handle(Input::Transcribed(ticket, text("你好")));
    let effects = voice.handle(Input::Pasted(ticket, false));
    assert!(matches!(effects[..], [Effect::StartMessageTimer(expiring, _)] if expiring == ticket));
    assert_eq!(voice.phase(), &Phase::Copied);
    assert!(voice.handle(Input::MessageExpired(ticket)).is_empty());
    assert_eq!(voice.phase(), &Phase::Idle);
}

#[test]
fn quick_ask_gets_what_started_while_it_was_open() {
    let mut voice = voice();
    voice.deliver_here = true;
    let ticket = transcribe(&mut voice);
    // Closing it meanwhile must not paste the question elsewhere.
    voice.deliver_here = false;
    assert!(voice.delivers_here());
    let effects = voice.handle(Input::Transcribed(ticket, text("问题")));
    assert_eq!(effects, [Effect::Deliver("问题".into())]);
}

#[test]
fn media_pauses_only_while_recording() {
    let mut voice = voice();
    let (ticket, effects) = record(&mut voice);
    let _ = voice.handle(Input::PauseReplied(pause_id(&effects), true));
    assert_eq!(
        voice.handle(RELEASE),
        [Effect::StopRecording(ticket), Effect::ResumeMedia]
    );
}

#[test]
fn media_that_did_not_pause_is_not_resumed() {
    let mut voice = voice();
    let (ticket, effects) = record(&mut voice);
    let _ = voice.handle(Input::PauseReplied(pause_id(&effects), false));
    assert_eq!(voice.handle(RELEASE), [Effect::StopRecording(ticket)]);
}

#[test]
fn media_is_left_alone_when_the_user_wants_so() {
    let mut voice = voice();
    let config = VoiceConfig {
        pause_media_during_recording: false,
        ..VoiceConfig::default()
    };
    assert!(voice.handle(Input::Configured(config)).is_empty());
    let (ticket, effects) = record(&mut voice);
    assert_eq!(effects, [Effect::StartRecording(ticket)]);
}

#[test]
fn another_key_discards_the_recording_and_resumes_media() {
    let mut voice = voice();
    let (_, effects) = record(&mut voice);
    let _ = voice.handle(Input::PauseReplied(pause_id(&effects), true));
    assert_eq!(
        voice.handle(Input::OtherKey),
        [Effect::DiscardRecording, Effect::ResumeMedia]
    );
    assert_eq!(voice.phase(), &Phase::Idle);
    assert!(voice.handle(RELEASE).is_empty());
}

#[test]
fn a_short_recording_ends_without_a_word() {
    let mut voice = voice();
    let (ticket, _) = record(&mut voice);
    let _ = voice.handle(RELEASE);
    assert!(voice.handle(Input::Recorded(ticket, None)).is_empty());
    assert_eq!(voice.phase(), &Phase::Idle);
}

#[test]
fn a_microphone_that_fails_is_reported_and_media_resumes() {
    let mut voice = voice();
    let (ticket, effects) = record(&mut voice);
    let _ = voice.handle(Input::PauseReplied(pause_id(&effects), true));
    let effects = voice.handle(Input::RecordingFailed(ticket, "坏了".into()));
    assert!(matches!(
        effects[..],
        [Effect::ResumeMedia, Effect::StartMessageTimer(..)]
    ));
    assert_eq!(voice.phase(), &Phase::Failed("坏了".into()));
    // Letting go of Option afterwards asks for nothing.
    assert!(voice.handle(RELEASE).is_empty());
}

/// The recorder may answer only after the user let go.
#[test]
fn a_failure_after_the_release_is_still_reported() {
    let mut voice = voice();
    let (ticket, _) = record(&mut voice);
    let _ = voice.handle(RELEASE);
    let _ = voice.handle(Input::RecordingFailed(ticket, "坏了".into()));
    assert_eq!(voice.phase(), &Phase::Failed("坏了".into()));
    assert!(voice.handle(Input::Recorded(ticket, None)).is_empty());
    assert_eq!(voice.phase(), &Phase::Failed("坏了".into()));
}

#[test]
fn a_failed_transcription_is_reported() {
    let mut voice = voice();
    let ticket = transcribe(&mut voice);
    let _ = voice.handle(Input::Transcribed(
        ticket,
        Err("未识别到有效语音内容".into()),
    ));
    assert_eq!(voice.phase(), &Phase::Failed("未识别到有效语音内容".into()));
}

#[test]
fn recording_again_drops_the_last_transcription() {
    let mut voice = voice();
    let first = transcribe(&mut voice);
    let (second, effects) = record(&mut voice);
    assert_eq!(effects[0], Effect::CancelTranscription);
    assert!(
        voice
            .handle(Input::Transcribed(first, text("旧")))
            .is_empty()
    );
    assert_eq!(voice.phase(), &Phase::Recording);
    assert_eq!(voice.handle(RELEASE)[0], Effect::StopRecording(second));
}

/// Typing `⌥E` while the model works must not lose the text.
#[test]
fn tapping_option_keeps_the_transcription() {
    let mut voice = voice();
    let ticket = transcribe(&mut voice);
    let _ = voice.handle(PRESS);
    assert!(voice.handle(Input::OtherKey).is_empty());
    assert!(voice.handle(RELEASE).is_empty());
    assert!(
        !voice
            .handle(Input::Transcribed(ticket, text("你好")))
            .is_empty()
    );
}

#[test]
fn an_old_hold_timer_does_not_start_a_new_hold() {
    let mut voice = voice();
    let [Effect::StartHoldTimer(first, _)] = voice.handle(PRESS)[..] else {
        panic!()
    };
    let _ = voice.handle(RELEASE);
    let _ = voice.handle(PRESS);
    assert!(voice.handle(Input::HoldElapsed(first)).is_empty());
    assert_eq!(voice.phase(), &Phase::Idle);
}

#[test]
fn an_old_message_timer_does_not_hide_a_new_recording() {
    let mut voice = voice();
    let ticket = transcribe(&mut voice);
    let _ = voice.handle(Input::Transcribed(ticket, Err("坏了".into())));
    let _ = record(&mut voice);
    let _ = voice.handle(Input::MessageExpired(ticket));
    assert_eq!(voice.phase(), &Phase::Recording);
}

#[test]
fn asks_for_the_microphone_once_then_explains() {
    let mut voice = Voice::new(VoiceConfig::default());
    let hold = |voice: &mut Voice| {
        let [Effect::StartHoldTimer(held, _)] = voice.handle(PRESS)[..] else {
            panic!()
        };
        let effects = voice.handle(Input::HoldElapsed(held));
        assert!(voice.handle(RELEASE).is_empty());
        effects
    };
    assert_eq!(hold(&mut voice), [Effect::AskForMicrophone]);
    assert_eq!(voice.phase(), &Phase::Idle);
    let _ = voice.handle(Input::MicrophoneAnswered(Microphone::Denied));
    assert!(matches!(voice.phase(), Phase::Failed(message) if message.contains("麦克风")));
    assert!(matches!(
        hold(&mut voice)[..],
        [Effect::StartMessageTimer(..)]
    ));

    assert!(
        voice
            .handle(Input::MicrophoneAnswered(Microphone::Allowed))
            .is_empty()
    );
    let _ = record(&mut voice);
}

#[test]
fn turning_voice_input_off_stops_everything() {
    let off = || {
        Input::Configured(VoiceConfig {
            enabled: false,
            ..VoiceConfig::default()
        })
    };
    let mut recording = voice();
    let (_, effects) = record(&mut recording);
    let _ = recording.handle(Input::PauseReplied(pause_id(&effects), true));
    assert_eq!(
        recording.handle(off()),
        [Effect::DiscardRecording, Effect::ResumeMedia]
    );
    assert_eq!(recording.phase(), &Phase::Idle);

    let mut transcribing = voice();
    let ticket = transcribe(&mut transcribing);
    assert_eq!(transcribing.handle(off()), [Effect::CancelTranscription]);
    assert!(
        transcribing
            .handle(Input::Transcribed(ticket, text("旧")))
            .is_empty()
    );

    let [Effect::StartHoldTimer(held, _)] = transcribing.handle(PRESS)[..] else {
        panic!()
    };
    assert!(transcribing.handle(Input::HoldElapsed(held)).is_empty());
}
