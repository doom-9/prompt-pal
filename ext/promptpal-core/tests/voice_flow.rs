//! Voice input as a whole: what the Swift app's `VoiceInputController` did,
//! and what may come late or go wrong.

use std::time::Duration;

use promptpal_core::config::{Polish, VoiceConfig};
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

fn started(effects: &[Effect]) -> Ticket {
    let ticket = effects.iter().find_map(|effect| match effect {
        Effect::StartRecording(ticket) => Some(*ticket),
        _ => None,
    });
    ticket.unwrap_or_else(|| panic!("not recording: {effects:?}"))
}

/// Holds Option until recording starts.
fn record(voice: &mut Voice) -> (Ticket, Vec<Effect>) {
    let [Effect::StartHoldTimer(held, delay)] = voice.handle(PRESS)[..] else {
        panic!("no timer");
    };
    assert_eq!(delay, Duration::from_millis(250));
    let effects = voice.handle(Input::HoldElapsed(held));
    (started(&effects), effects)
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
    assert_eq!(
        effects,
        [Effect::StartRecording(ticket), Effect::PreparePolish]
    );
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
    assert_eq!(effects[0], Effect::CancelRequest);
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
    assert_eq!(transcribing.handle(off()), [Effect::CancelRequest]);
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

const SPOKEN: &str = "嗯，就是说我们明天下午三点开会吧";

/// Speaks `SPOKEN`: the model is asked to polish it.
fn polishing(voice: &mut Voice) -> Ticket {
    let ticket = transcribe(voice);
    let effects = voice.handle(Input::Transcribed(ticket, text(SPOKEN)));
    assert_eq!(effects, [Effect::Polish(ticket, SPOKEN.into())]);
    assert_eq!(voice.phase(), &Phase::Polishing);
    ticket
}

fn paste(ticket: Ticket, text: &str) -> Effect {
    Effect::Paste {
        ticket,
        text: text.into(),
        restore_clipboard: true,
    }
}

#[test]
fn a_longer_text_is_polished_first() {
    let mut voice = voice();
    let ticket = polishing(&mut voice);
    let effects = voice.handle(Input::Polished(ticket, text("我们明天下午三点开会吧。")));
    assert_eq!(effects, [paste(ticket, "我们明天下午三点开会吧。")]);
    assert_eq!(voice.phase(), &Phase::Idle);
    assert!(
        voice
            .handle(Input::Polished(ticket, text("晚到")))
            .is_empty()
    );
}

#[test]
fn nothing_is_polished_for_quick_ask_or_when_turned_off() {
    let mut asking = voice();
    asking.deliver_here = true;
    let ticket = transcribe(&mut asking);
    let effects = asking.handle(Input::Transcribed(ticket, text(SPOKEN)));
    assert_eq!(effects, [Effect::Deliver(SPOKEN.into())]);

    let mut off = voice();
    let config = VoiceConfig {
        polish: Polish::Off,
        ..VoiceConfig::default()
    };
    let _ = off.handle(Input::Configured(config));
    let ticket = transcribe(&mut off);
    let effects = off.handle(Input::Transcribed(ticket, text(SPOKEN)));
    assert_eq!(effects, [paste(ticket, SPOKEN)]);
}

#[test]
fn what_was_said_is_pasted_when_polishing_fails() {
    let mut voice = voice();
    let ticket = polishing(&mut voice);
    let effects = voice.handle(Input::Polished(ticket, Err("超时".into())));
    assert_eq!(effects[0], paste(ticket, SPOKEN));
    assert!(matches!(effects[1..], [Effect::StartMessageTimer(..)]));
    let message = Phase::Failed("未润色，已输入原文：超时".into());
    assert_eq!(voice.phase(), &message);
    // That it was only copied matters more.
    let _ = voice.handle(Input::Pasted(ticket, false));
    assert_eq!(voice.phase(), &Phase::Copied);
}

#[test]
fn speaking_on_while_polishing_adds_to_the_text() {
    let mut voice = voice();
    let first = polishing(&mut voice);
    let (second, effects) = record(&mut voice);
    assert_eq!(effects[0], Effect::CancelRequest);
    assert!(
        voice
            .handle(Input::Polished(first, text("晚到")))
            .is_empty()
    );
    let _ = voice.handle(RELEASE);
    let _ = voice.handle(Input::Recorded(second, Some(b"WAV".to_vec())));
    let effects = voice.handle(Input::Transcribed(second, text("地点再说。")));
    assert_eq!(
        effects,
        [Effect::Polish(second, format!("{SPOKEN}地点再说。"))]
    );
}

#[test]
fn a_recording_without_words_does_not_lose_those_before_it() {
    let ends: [fn(&mut Voice, Ticket) -> Vec<Effect>; 4] = [
        |voice, _| voice.handle(Input::OtherKey),
        |voice, ticket| voice.handle(Input::RecordingFailed(ticket, "拔掉了".into())),
        |voice, ticket| {
            let _ = voice.handle(RELEASE);
            voice.handle(Input::Recorded(ticket, None))
        },
        |voice, ticket| {
            let _ = voice.handle(RELEASE);
            let _ = voice.handle(Input::Recorded(ticket, Some(b"WAV".to_vec())));
            voice.handle(Input::Transcribed(ticket, Err("没有语音".into())))
        },
    ];
    for end in ends {
        let mut voice = voice();
        polishing(&mut voice);
        let (ticket, _) = record(&mut voice);
        let effects = end(&mut voice, ticket);
        assert_eq!(effects.last(), Some(&Effect::Polish(ticket, SPOKEN.into())));
        assert_eq!(voice.phase(), &Phase::Polishing);
        assert_eq!(voice.handle(Input::Stopped), [Effect::CancelRequest]);
    }
}

#[test]
fn the_screen_is_read_only_when_the_user_wants_so() {
    let config = VoiceConfig {
        read_screen: true,
        ..VoiceConfig::default()
    };
    let mut voice = Voice::new(config);
    voice.microphone = Microphone::Allowed;
    let [Effect::StartHoldTimer(held, _)] = voice.handle(PRESS)[..] else {
        panic!("no timer");
    };
    let effects = voice.handle(Input::HoldElapsed(held));
    assert!(effects.ends_with(&[Effect::ReadScreen, Effect::PreparePolish]));

    let (_, effects) = record(&mut self::voice());
    assert!(!effects.contains(&Effect::ReadScreen));
}

#[test]
fn the_model_gets_ready_only_when_it_will_polish() {
    let (_, effects) = record(&mut voice());
    assert_eq!(effects.last(), Some(&Effect::PreparePolish));

    let mut asking = voice();
    asking.deliver_here = true;
    let (_, effects) = record(&mut asking);
    assert!(!effects.contains(&Effect::PreparePolish));

    let mut off = voice();
    let _ = off.handle(Input::Configured(VoiceConfig {
        polish: Polish::Off,
        ..VoiceConfig::default()
    }));
    let (_, effects) = record(&mut off);
    assert!(!effects.contains(&Effect::PreparePolish));
}
