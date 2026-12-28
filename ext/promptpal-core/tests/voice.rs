//! Ports `VoiceInputTests.swift` (its settings tests are in `config.rs`)
//! and `MediaPlaybackControllerTests.swift`.

use promptpal_core::config::VoiceConfig;
use promptpal_core::hold::{Action, HoldDetector, State};
use promptpal_core::media::{
    AudioProcess, MediaSession, PauseId, other_playing_pids, pause_succeeded,
};
use promptpal_core::service::{Failure, Service};
use promptpal_core::{transcription, wav};

#[test]
fn holding_option_records_until_release() {
    let mut hold = HoldDetector::default();
    assert_eq!(
        hold.modifiers_changed(true, false),
        Action::ScheduleHoldTimer
    );
    assert_eq!(hold.state(), State::Pending);
    assert_eq!(hold.hold_timer_fired(), Action::StartRecording);
    assert_eq!(hold.state(), State::Recording);
    assert_eq!(
        hold.modifiers_changed(false, false),
        Action::StopRecordingAndTranscribe
    );
    assert_eq!(hold.state(), State::Idle);
}

#[test]
fn a_quick_tap_does_not_record() {
    let mut hold = HoldDetector::default();
    assert_eq!(
        hold.modifiers_changed(true, false),
        Action::ScheduleHoldTimer
    );
    assert_eq!(
        hold.modifiers_changed(false, false),
        Action::CancelHoldTimer
    );
    // The timer may fire late.
    assert_eq!(hold.hold_timer_fired(), Action::None);
    assert_eq!(hold.state(), State::Idle);
}

#[test]
fn option_space_before_the_delay_does_not_record() {
    let mut hold = HoldDetector::default();
    assert_eq!(
        hold.modifiers_changed(true, false),
        Action::ScheduleHoldTimer
    );
    assert_eq!(hold.other_key_down(), Action::CancelHoldTimer);
    assert_eq!(hold.hold_timer_fired(), Action::None);
    assert_eq!(hold.state(), State::Suppressed);
    assert_eq!(hold.modifiers_changed(false, false), Action::None);
    assert_eq!(hold.state(), State::Idle);
}

#[test]
fn a_global_shortcut_cancels_a_running_recording() {
    let mut hold = HoldDetector::default();
    assert_eq!(
        hold.modifiers_changed(true, false),
        Action::ScheduleHoldTimer
    );
    assert_eq!(hold.hold_timer_fired(), Action::StartRecording);
    assert_eq!(hold.other_key_down(), Action::CancelRecording);
    assert_eq!(hold.state(), State::Suppressed);
    assert_eq!(hold.modifiers_changed(false, false), Action::None);
    assert_eq!(hold.state(), State::Idle);
}

#[test]
fn another_modifier_suppresses_recording() {
    let mut hold = HoldDetector::default();
    assert_eq!(
        hold.modifiers_changed(true, false),
        Action::ScheduleHoldTimer
    );
    assert_eq!(hold.modifiers_changed(true, true), Action::CancelHoldTimer);
    assert_eq!(hold.state(), State::Suppressed);
    // Releasing the other modifier first must not start over.
    assert_eq!(hold.modifiers_changed(true, false), Action::None);
    assert_eq!(hold.modifiers_changed(false, false), Action::None);

    assert_eq!(hold.modifiers_changed(true, true), Action::None);
    assert_eq!(hold.state(), State::Suppressed);
    assert_eq!(hold.modifiers_changed(false, false), Action::None);
    assert_eq!(hold.state(), State::Idle);
}

#[test]
fn reset_cancels_what_runs() {
    let mut hold = HoldDetector::default();
    assert_eq!(hold.reset(), Action::None);
    let _ = hold.modifiers_changed(true, false);
    assert_eq!(hold.reset(), Action::CancelHoldTimer);
    let _ = hold.modifiers_changed(true, false);
    let _ = hold.hold_timer_fired();
    assert_eq!(hold.reset(), Action::CancelRecording);
    let _ = hold.modifiers_changed(true, true);
    assert_eq!(hold.reset(), Action::None);
    assert_eq!(hold.state(), State::Idle);
}

#[test]
fn wav_has_a_correct_header() {
    let wav = wav::encode(&[0x1234; 1600], 16_000, 1);
    let number = |at: usize| u32::from_le_bytes(wav[at..at + 4].try_into().unwrap());
    assert_eq!(wav.len(), 44 + 3200);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(number(4), 36 + 3200);
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    assert_eq!(number(24), 16_000);
    assert_eq!(number(28), 32_000, "bytes a second");
    assert_eq!(&wav[32..36], [2, 0, 16, 0], "bytes a frame, bits a sample");
    assert_eq!(&wav[36..40], b"data");
    assert_eq!(number(40), 3200);
    assert_eq!(&wav[44..46], [0x34, 0x12]);
}

#[test]
fn multipart_holds_every_field() {
    let body = |language, prompt| {
        let body = transcription::multipart(
            "TEST",
            b"WAVBYTES",
            "sample.wav",
            "Qwen3-ASR",
            language,
            prompt,
        );
        String::from_utf8(body).unwrap()
    };
    let text = body("zh", "PromptPal, oMLX");
    assert!(text.contains("name=\"model\"\r\n\r\nQwen3-ASR\r\n"));
    assert!(text.contains("name=\"response_format\"\r\n\r\njson\r\n"));
    assert!(text.contains("name=\"language\"\r\n\r\nzh\r\n"));
    assert!(
        text.contains("filename=\"sample.wav\"\r\nContent-Type: audio/wav\r\n\r\nWAVBYTES\r\n")
    );
    assert!(text.ends_with("--TEST--\r\n"));
    assert!(text.contains("name=\"prompt\"\r\n\r\nPromptPal, oMLX\r\n"));
    let text = body("", "");
    assert!(!text.contains("language") && !text.contains("prompt"));
}

#[test]
fn transcription_request_and_reply() {
    let missing = std::path::Path::new("/nonexistent");
    let config = VoiceConfig {
        api_key: " key ".into(),
        vocabulary: "PromptPal\n千问".into(),
        ..VoiceConfig::default()
    };
    let request = transcription::build_request(b"WAV", &config, &[], missing).unwrap();
    assert!(String::from_utf8_lossy(&request.body).contains("PromptPal, 千问"));
    assert_eq!(
        request.url.as_str(),
        "http://127.0.0.1:8000/v1/audio/transcriptions"
    );
    assert_eq!(
        request.headers[1],
        ("Authorization", "Bearer key".to_owned())
    );
    let (_, boundary) = request.headers[0].1.split_once("boundary=").unwrap();
    assert!(
        request
            .body
            .starts_with(format!("--{boundary}\r\n").as_bytes())
    );

    let failure = |status, body: &str| {
        transcription::parse_response(status, body.as_bytes())
            .unwrap_err()
            .failure
    };
    assert_eq!(
        transcription::parse_response(200, br#"{"text":" hi "}"#).unwrap(),
        "hi"
    );
    assert_eq!(failure(200, r#"{"text":"  "}"#), Failure::NoSpeech);
    assert_eq!(failure(200, "oops"), Failure::InvalidResponse);
    assert_eq!(
        failure(500, "down"),
        Failure::Http {
            status: 500,
            body: "down".into()
        }
    );
}

#[test]
fn errors_read_as_the_swift_apps() {
    let text = |service: Service, failure| service.error(failure).to_string();
    let http = |body: &str| Failure::Http {
        status: 500,
        body: body.into(),
    };
    assert_eq!(
        text(Service::Transcription, http(" ")),
        "oMLX 识别失败（HTTP 500）"
    );
    assert_eq!(
        text(Service::Chat, http(" busy\n")),
        "模型请求失败（HTTP 500）：busy"
    );
    assert_eq!(
        text(Service::Chat, http(&"忙".repeat(500)))
            .chars()
            .filter(|c| *c == '忙')
            .count(),
        160
    );
    assert_eq!(
        text(
            Service::Transcription,
            Failure::Unreachable("refused".into())
        ),
        "无法连接 oMLX 服务，请确认 oMLX 已启动（refused）"
    );
    assert_eq!(
        text(Service::Chat, Failure::InvalidUrl("x".into())),
        "模型服务地址无效：x"
    );
    assert_eq!(
        text(Service::Transcription, Failure::InvalidResponse),
        "oMLX 返回了无法解析的响应"
    );
}

#[test]
fn ignores_own_and_unknown_audio_processes() {
    let process = |is_running_output, pid| AudioProcess {
        is_running_output,
        pid,
    };
    let own = [
        process(true, Some(4242)),
        process(true, None),
        process(false, Some(9999)),
    ];
    assert!(other_playing_pids(&own, 4242).is_empty());
    let others = [
        process(true, Some(4242)),
        process(true, Some(9999)),
        process(true, Some(24642)),
    ];
    assert_eq!(other_playing_pids(&others, 4242), [9999, 24642].into());
}

#[test]
fn reads_the_pause_commands_reply() {
    assert!(pause_succeeded(0, &[0]));
    assert!(pause_succeeded(0, &[]));
    assert!(!pause_succeeded(18, &[]));
    assert!(!pause_succeeded(35, &[0]));
    assert!(!pause_succeeded(0, &[2]));
    assert!(!pause_succeeded(0, &[10]));
}

fn pause(media: &mut MediaSession) -> Option<PauseId> {
    media.pause(|| true)
}

/// Some players, QQ Music among them, count as playing even while paused.
#[test]
fn pauses_then_resumes_though_the_player_still_counts_as_playing() {
    let mut media = MediaSession::default();
    let id = pause(&mut media).unwrap();
    assert!(!media.pause_replied(id, true));
    assert!(media.did_pause());
    assert!(media.resume());
    assert!(!media.did_pause());
}

#[test]
fn does_not_resume_when_pausing_failed() {
    let mut media = MediaSession::default();
    let id = pause(&mut media).unwrap();
    assert!(!media.pause_replied(id, false));
    assert!(!media.did_pause());
    assert!(!media.resume());
}

#[test]
fn resuming_before_the_reply_plays_once_it_comes() {
    let mut media = MediaSession::default();
    let id = pause(&mut media).unwrap();
    assert!(!media.resume());
    assert!(media.pause_replied(id, true));
    assert!(!media.did_pause());
}

#[test]
fn resuming_before_a_failed_reply_does_not_play() {
    let mut media = MediaSession::default();
    let id = pause(&mut media).unwrap();
    assert!(!media.resume());
    assert!(!media.pause_replied(id, false));
    assert!(!media.did_pause());
}

#[test]
fn recording_again_before_the_reply_keeps_the_pause() {
    let mut media = MediaSession::default();
    let id = pause(&mut media).unwrap();
    assert!(!media.resume());
    assert_eq!(pause(&mut media), None);
    assert!(!media.pause_replied(id, true));
    assert!(media.did_pause());
    assert!(media.resume());
}

#[test]
fn does_nothing_when_nothing_plays() {
    let mut media = MediaSession::default();
    assert_eq!(media.pause(|| false), None);
    assert!(!media.did_pause());
    assert!(!media.resume());
}

#[test]
fn pausing_twice_sends_one_command() {
    let mut media = MediaSession::default();
    let id = pause(&mut media).unwrap();
    assert!(!media.pause_replied(id, true));
    assert_eq!(pause(&mut media), None);
    assert!(media.did_pause());
}

#[test]
fn resuming_twice_plays_once() {
    let mut media = MediaSession::default();
    let id = pause(&mut media).unwrap();
    assert!(!media.pause_replied(id, true));
    assert!(media.resume());
    assert!(!media.resume());
}

#[test]
fn a_later_recording_pauses_again_and_ignores_old_replies() {
    let mut media = MediaSession::default();
    let first = pause(&mut media).unwrap();
    assert!(!media.pause_replied(first, true));
    assert!(media.resume());
    let second = pause(&mut media).unwrap();
    assert!(!media.pause_replied(first, true));
    assert!(!media.did_pause());
    assert!(!media.pause_replied(second, true));
    assert!(media.did_pause());
    assert!(media.resume());
}
