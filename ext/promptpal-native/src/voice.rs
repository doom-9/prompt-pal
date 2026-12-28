//! Runs `promptpal_core::voice`: feeds it what happens and does what it
//! says. All of it runs on the engine thread, but for what may block.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::{Duration, Instant};

use nsh_core::element::{Spawned, blocking};
use nsh_core::platform::HttpRequest;
use nsh_core::prelude::*;
use promptpal_core::config::{Config, VoiceConfig};
use promptpal_core::polish;
use promptpal_core::service::{Failure, Request, Service, is_local};
use promptpal_core::transcription;
use promptpal_core::voice::{Effect, Input, Microphone, Phase, Ticket, Voice};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::watch;

use crate::recorder::Recorder;
use crate::{data, platform};

const TRANSCRIPTION_TIMEOUT: Duration = Duration::from_secs(60);
/// How long the model that polishes waits for the lines on the screen, from
/// the start of the recording.
const SCREEN_TIME: Duration = Duration::from_secs(2);
/// How long speech recognition waits for them, once a short recording ended.
const SCREEN_EXTRA_TIME: Duration = Duration::from_millis(300);
const PERMISSION_POLL: Duration = Duration::from_secs(2);
const METER_PERIOD: Duration = Duration::from_millis(50);
/// The app in front reads the clipboard some time after ⌘V.
const PASTE_TIME: Duration = Duration::from_millis(180);

/// What voice input does now.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VoiceState {
    /// The step it is at.
    pub phase: VoicePhase,
    /// Why it failed; empty otherwise.
    pub message: String,
    /// The app's own window gets the text, and shows this state itself.
    pub delivers_here: bool,
}

/// The steps of voice input.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum VoicePhase {
    /// Nothing to show.
    #[default]
    Idle,
    /// The microphone is on.
    Recording,
    /// The model listens.
    Transcribing,
    /// Another model polishes the text.
    Polishing,
    /// The text is on the clipboard: pasting is not allowed.
    Copied,
    /// See the message.
    Failed,
}

/// How loud the user speaks.
#[derive(Debug, Clone, Copy, Default, PartialEq, JsObject)]
pub struct VoiceLevel {
    /// From 0 to 1.
    pub level: f64,
}

/// How long the models took for the last text, in seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, JsObject)]
pub struct VoiceTimes {
    /// Hearing the words; 0 before the first text.
    pub transcribing: f64,
    /// Polishing them; 0 when they were not.
    pub polishing: f64,
}

/// A text spoken for the app's own window.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Delivered {
    /// Goes up with every text, so that the same words twice are noticed.
    pub count: u32,
    /// What the user said.
    pub text: String,
}

/// What the system allows.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VoicePermissions {
    /// Input Monitoring is granted.
    pub listening: bool,
    /// Option is being listened for.
    pub active: bool,
    /// Pasting into other apps is granted.
    pub pasting: bool,
    /// Reading the screen is granted.
    pub screen: bool,
    /// The microphone: `notAsked`, `allowed` or `denied`.
    pub microphone: MicrophoneAccess,
}

/// What the user answered when asked for the microphone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum MicrophoneAccess {
    /// Not asked yet.
    #[default]
    NotAsked,
    /// Granted.
    Allowed,
    /// Refused.
    Denied,
}

/// What functions called from TSX share with the running controller.
#[derive(Clone, Default)]
struct Shared {
    inputs: Option<UnboundedSender<Input>>,
    deliver_here: bool,
}

pub fn start() {
    let shared = global::<Shared>();
    if shared.with_untracked(|shared| shared.inputs.is_some()) {
        return;
    }
    let (inputs, received) = unbounded_channel();
    shared.update(|shared| shared.inputs = Some(inputs.clone()));
    spawn(listen(inputs.clone()));
    spawn(run(inputs, received));
}

pub fn deliver_here(here: bool) {
    global::<Shared>().update(|shared| shared.deliver_here = here);
}

/// The user changed the settings.
pub fn configure() {
    report(Input::Configured(data::config().voice));
}

pub fn shortcut_pressed() {
    report(Input::OtherKey);
}

pub fn stop() {
    report(Input::Stopped);
}

fn report(input: Input) {
    global::<Shared>().with_untracked(|shared| {
        if let Some(inputs) = &shared.inputs {
            let _ = inputs.send(input);
        }
    });
}

pub fn refresh_permissions() {
    let permissions = global::<VoicePermissions>();
    let current = permissions.get_untracked();
    let now = VoicePermissions {
        listening: platform::listening_allowed(),
        active: current.active,
        pasting: platform::pasting_allowed(),
        screen: platform::screen_allowed(),
        microphone: match platform::microphone() {
            Microphone::NotAsked => MicrophoneAccess::NotAsked,
            Microphone::Allowed => MicrophoneAccess::Allowed,
            Microphone::Denied => MicrophoneAccess::Denied,
        },
    };
    if now != current {
        permissions.set(now);
    }
}

/// Starts listening for keys once voice input is on, trying again until the
/// user allows it.
async fn listen(inputs: UnboundedSender<Input>) {
    loop {
        if data::config().voice.enabled {
            let keys = inputs.clone();
            let started = run_on_main_thread(move || platform::listen_for_keys(keys)).await;
            refresh_permissions();
            if started.unwrap_or(false) {
                global::<VoicePermissions>().update(|permissions| permissions.active = true);
                return;
            }
        }
        timer(PERMISSION_POLL).await;
    }
}

async fn run(inputs: UnboundedSender<Input>, mut received: UnboundedReceiver<Input>) {
    let mut controller = Controller {
        voice: Voice::new(data::config().voice),
        recorder: Recorder::new(inputs.clone()),
        inputs,
        request: None,
        screen: None,
        prepared: None,
        meter: None,
    };
    while let Some(input) = received.recv().await {
        controller.handle(input);
    }
}

struct Controller {
    voice: Voice,
    recorder: Recorder,
    inputs: UnboundedSender<Input>,
    /// What is asked of a model.
    request: Option<Spawned<()>>,
    /// The lines on the screen when recording started, once they are read.
    screen: Option<watch::Receiver<Vec<String>>>,
    /// The lines the model that polishes has read, once it is ready.
    prepared: Option<watch::Receiver<Vec<String>>>,
    meter: Option<Spawned<()>>,
}

impl Controller {
    fn handle(&mut self, input: Input) {
        match input {
            // Recording may start: see what holds now.
            Input::HoldElapsed(_) => {
                self.voice.microphone = platform::microphone();
                self.voice.deliver_here =
                    global::<Shared>().with_untracked(|shared| shared.deliver_here);
            }
            Input::MicrophoneAnswered(_) => refresh_permissions(),
            _ => {}
        }
        for effect in self.voice.handle(input) {
            self.perform(effect);
        }
        self.show();
    }

    fn perform(&mut self, effect: Effect) {
        match effect {
            Effect::StartHoldTimer(ticket, delay) => {
                self.report_after(delay, Input::HoldElapsed(ticket));
            }
            Effect::StartMessageTimer(ticket, delay) => {
                self.report_after(delay, Input::MessageExpired(ticket));
            }
            Effect::AskForMicrophone => {
                let inputs = self.inputs.clone();
                platform::ask_for_microphone(move |answer| {
                    let _ = inputs.send(Input::MicrophoneAnswered(answer));
                });
            }
            Effect::StartRecording(ticket) => {
                self.screen = None;
                self.prepared = None;
                self.recorder.start(ticket);
            }
            Effect::ReadScreen => self.read_screen(),
            Effect::PreparePolish => self.prepare_polish(),
            Effect::StopRecording(ticket) => self.recorder.stop(ticket),
            Effect::DiscardRecording => self.recorder.discard(),
            Effect::PauseMedia(id) => {
                let inputs = self.inputs.clone();
                drop(blocking(move || {
                    platform::pause_media(move |paused| {
                        let _ = inputs.send(Input::PauseReplied(id, paused));
                    });
                }));
            }
            Effect::ResumeMedia => drop(blocking(platform::resume_media)),
            Effect::Transcribe(ticket, wav) => self.transcribe(ticket, wav),
            Effect::Polish(ticket, text) => self.polish(ticket, text),
            Effect::CancelRequest => {
                if let Some(request) = self.request.take() {
                    request.cancel();
                }
            }
            Effect::Paste {
                ticket,
                text,
                restore_clipboard,
            } => {
                let inputs = self.inputs.clone();
                spawn(async move {
                    let pasted =
                        run_on_main_thread(move || platform::paste(&text, restore_clipboard));
                    let pasted = pasted.await.unwrap_or(false);
                    let _ = inputs.send(Input::Pasted(ticket, pasted));
                    if pasted && restore_clipboard {
                        timer(PASTE_TIME).await;
                        let _ = run_on_main_thread(platform::restore_clipboard).await;
                    }
                });
            }
            Effect::Deliver(text) => global::<Delivered>().update(|delivered| {
                delivered.count += 1;
                delivered.text = text;
            }),
        }
    }

    fn report_after(&self, delay: Duration, input: Input) {
        let inputs = self.inputs.clone();
        set_timeout(delay, move || {
            let _ = inputs.send(input);
        });
    }

    fn read_screen(&mut self) {
        let config = data::config();
        if !is_local(&config.voice.base_url) && !is_local(&config.quick_ask.base_url) {
            return;
        }
        let (lines, screen) = watch::channel(Vec::new());
        self.screen = Some(screen);
        // `lines` is dropped when there is nothing to read.
        drop(run_on_main_thread(move || {
            platform::read_screen(move |read| {
                let _ = lines.send(read);
            });
        }));
    }

    /// The model reads the rules and the screen while the user speaks, or
    /// loads: later it has only the words left to read.
    fn prepare_polish(&mut self) {
        let config = data::config();
        let screen = self.screen.clone();
        let (ready, prepared) = watch::channel(Vec::new());
        self.prepared = Some(prepared);
        spawn(async move {
            let screen = lines_on(screen, SCREEN_TIME).await;
            // `Polish` reports what goes wrong.
            let _ = ask_editor(None, &screen, &config).await;
            let _ = ready.send(screen);
        });
    }

    fn transcribe(&mut self, ticket: Ticket, wav: Vec<u8>) {
        // Whichever comes first counts; `Voice` ignores the other.
        let timed_out = Failure::Unreachable("等待超时".to_owned());
        let timed_out = Service::Transcription.error(timed_out).to_string();
        self.report_after(
            TRANSCRIPTION_TIMEOUT,
            Input::Transcribed(ticket, Err(timed_out)),
        );
        let config = self.voice.config().clone();
        let inputs = self.inputs.clone();
        let screen = self.screen.clone();
        self.request = Some(spawn(async move {
            let start = Instant::now();
            let screen = lines_on(screen, SCREEN_EXTRA_TIME).await;
            let result = ask_model(&wav, &screen, &config).await;
            global::<VoiceTimes>().set(VoiceTimes {
                transcribing: start.elapsed().as_secs_f64(),
                polishing: 0.0,
            });
            let _ = inputs.send(Input::Transcribed(ticket, result));
        }));
    }

    fn polish(&mut self, ticket: Ticket, text: String) {
        let config = data::config();
        let inputs = self.inputs.clone();
        let prepared = self.prepared.clone();
        self.request = Some(spawn(async move {
            let start = Instant::now();
            let limit = polish::time_limit(&text);
            // Asking before the model is ready would have it read all twice.
            let result = within(limit, async {
                let screen = lines_on(prepared, limit).await;
                ask_editor(Some(&text), &screen, &config).await
            });
            let result = result.await;
            global::<VoiceTimes>().update(|times| {
                times.polishing = start.elapsed().as_secs_f64();
            });
            let result = result.unwrap_or_else(|| Err("等待模型超时".to_owned()));
            let _ = inputs.send(Input::Polished(ticket, result));
        }));
    }

    fn show(&mut self) {
        let (phase, message) = match self.voice.phase() {
            Phase::Idle => (VoicePhase::Idle, ""),
            Phase::Recording => (VoicePhase::Recording, ""),
            Phase::Transcribing => (VoicePhase::Transcribing, ""),
            Phase::Polishing => (VoicePhase::Polishing, ""),
            Phase::Copied => (VoicePhase::Copied, ""),
            Phase::Failed(message) => (VoicePhase::Failed, message.as_str()),
        };
        let now = VoiceState {
            phase,
            message: message.to_owned(),
            delivers_here: self.voice.delivers_here(),
        };
        let state = global::<VoiceState>();
        if state.with_untracked(|state| *state != now) {
            state.set(now);
        }
        self.show_level(phase == VoicePhase::Recording);
    }

    fn show_level(&mut self, recording: bool) {
        if recording == self.meter.is_some() {
            return;
        }
        let shown = global::<VoiceLevel>();
        shown.set(VoiceLevel::default());
        if let Some(meter) = self.meter.take() {
            meter.cancel();
        } else {
            let level = self.recorder.level();
            self.meter = Some(set_interval(METER_PERIOD, move || {
                let level = f64::from(level.get());
                shown.set(VoiceLevel { level });
            }));
        }
    }
}

/// What `work` gives, unless it takes longer than `limit`.
async fn within<T>(limit: Duration, work: impl Future<Output = T>) -> Option<T> {
    let mut work = pin!(work);
    let mut limit = pin!(timer(limit));
    poll_fn(|cx| match work.as_mut().poll(cx) {
        Poll::Ready(result) => Poll::Ready(Some(result)),
        Poll::Pending => limit.as_mut().poll(cx).map(|_| None),
    })
    .await
}

/// What was read, or nothing when that takes longer than `limit`.
async fn lines_on(screen: Option<watch::Receiver<Vec<String>>>, limit: Duration) -> Vec<String> {
    let Some(mut screen) = screen else {
        return vec![];
    };
    // An error means that nothing comes any more; it may have come before.
    let _ = within(limit, screen.changed()).await;
    screen.borrow().clone()
}

async fn ask_model(wav: &[u8], screen: &[String], config: &VoiceConfig) -> Result<String, String> {
    let request = transcription::build_request(wav, config, screen, &data::omlx_settings())
        .map_err(|error| error.to_string())?;
    let (status, body) = send(Service::Transcription, request).await?;
    transcription::parse_response(status, &body).map_err(|error| error.to_string())
}

/// Without a text the model only gets ready for one.
async fn ask_editor(
    text: Option<&str>,
    screen: &[String],
    config: &Config,
) -> Result<String, String> {
    let settings = data::omlx_settings();
    let request = polish::build_request(text, screen, &config.voice, &config.quick_ask, &settings)
        .map_err(|error| error.to_string())?;
    let (status, body) = send(Service::Chat, request).await?;
    polish::parse_response(status, &body, text.unwrap_or_default())
        .map_err(|error| error.to_string())
}

/// The reply's status and body, or a message for the user.
async fn send(service: Service, request: Request) -> Result<(u16, Vec<u8>), String> {
    let mut http = HttpRequest::post(request.url, request.body);
    for (name, value) in request.headers {
        http = http.header(name, value);
    }
    let response = fetch(http).await.map_err(|error| {
        let unreachable = Failure::Unreachable(error.to_string());
        service.error(unreachable).to_string()
    })?;
    Ok((response.status(), response.body.to_vec()))
}
