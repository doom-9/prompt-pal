//! Records the default microphone, on a thread of its own: starting one, a
//! Bluetooth headset's above all, may take a while.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Error, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream};
use promptpal_core::audio::{Recording, level, speech_wav};
use promptpal_core::voice::{Input, Ticket};
use tokio::sync::mpsc::UnboundedSender;

/// How often one recording may start over because the microphone changed.
const MAX_RESTARTS: usize = 3;

enum Command {
    Start(Ticket),
    Stop(Ticket),
    Discard,
    /// The stream with this number broke.
    Broken(u64, Error),
}

pub struct Recorder {
    commands: Sender<Command>,
    level: Level,
}

impl Recorder {
    /// `reports` gets `Recorded` or `RecordingFailed` for every recording
    /// that is not discarded.
    pub fn new(reports: UnboundedSender<Input>) -> Self {
        let (commands, received) = channel();
        let level = Level::default();
        let worker = Worker {
            commands: commands.clone(),
            reports,
            level: level.clone(),
            active: None,
            streams: 0,
        };
        thread::spawn(move || worker.run(&received));
        Self { commands, level }
    }

    pub fn start(&self, ticket: Ticket) {
        let _ = self.commands.send(Command::Start(ticket));
    }

    pub fn stop(&self, ticket: Ticket) {
        let _ = self.commands.send(Command::Stop(ticket));
    }

    pub fn discard(&self) {
        let _ = self.commands.send(Command::Discard);
    }

    pub fn level(&self) -> Level {
        self.level.clone()
    }
}

/// How loud the last sound was, from 0 to 1.
#[derive(Clone, Default)]
pub struct Level(Arc<AtomicU32>);

impl Level {
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    fn set(&self, level: f32) {
        self.0.store(level.to_bits(), Ordering::Relaxed);
    }
}

struct Worker {
    /// For the streams, to report that they broke.
    commands: Sender<Command>,
    reports: UnboundedSender<Input>,
    level: Level,
    active: Option<Active>,
    streams: u64,
}

struct Active {
    ticket: Ticket,
    /// What was recorded before the microphone changed.
    parts: Vec<Recording>,
    microphone: Microphone,
}

/// A running stream; it stops when dropped.
struct Microphone {
    number: u64,
    stream: Stream,
    sample_rate: u32,
    samples: Arc<Mutex<Vec<f32>>>,
}

impl Microphone {
    fn finish(self) -> Recording {
        drop(self.stream);
        let mut samples = self.samples.lock().unwrap_or_else(PoisonError::into_inner);
        Recording {
            samples: std::mem::take(&mut samples),
            sample_rate: self.sample_rate,
        }
    }
}

impl Worker {
    fn run(mut self, received: &Receiver<Command>) {
        while let Ok(command) = received.recv() {
            match command {
                Command::Start(ticket) => {
                    self.active = None;
                    self.record(ticket, vec![]);
                }
                Command::Stop(ticket) => {
                    // Without one, its failure was reported.
                    if let Some(mut active) = self.active.take() {
                        active.parts.push(active.microphone.finish());
                        self.report(Input::Recorded(ticket, speech_wav(&active.parts)));
                    }
                }
                Command::Discard => self.active = None,
                Command::Broken(number, error) => self.recover(number, &error),
            }
        }
    }

    fn record(&mut self, ticket: Ticket, parts: Vec<Recording>) {
        self.level.set(0.0);
        match self.open_microphone() {
            Ok(microphone) => {
                self.active = Some(Active {
                    ticket,
                    parts,
                    microphone,
                });
            }
            Err(message) => self.report(Input::RecordingFailed(ticket, message)),
        }
    }

    /// Goes on with the microphone as it is now, keeping what was said.
    fn recover(&mut self, number: u64, error: &Error) {
        let Some(mut active) = self
            .active
            .take_if(|active| active.microphone.number == number)
        else {
            return;
        };
        if active.parts.len() >= MAX_RESTARTS {
            let message = format!("录音中断：{error}");
            self.report(Input::RecordingFailed(active.ticket, message));
            return;
        }
        active.parts.push(active.microphone.finish());
        self.record(active.ticket, active.parts);
    }

    fn open_microphone(&mut self) -> Result<Microphone, String> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or("没有找到麦克风")?;
        let config = device
            .default_input_config()
            .map_err(|_| "无法读取默认麦克风输入格式")?;
        let open = match config.sample_format() {
            SampleFormat::F32 => Self::open_stream::<f32>,
            SampleFormat::I16 => Self::open_stream::<i16>,
            SampleFormat::I32 => Self::open_stream::<i32>,
            _ => return Err("无法读取默认麦克风输入格式".to_owned()),
        };
        open(self, &device, config.config()).map_err(|error| format!("启动录音失败：{error}"))
    }

    fn open_stream<T>(
        &mut self,
        device: &cpal::Device,
        config: cpal::StreamConfig,
    ) -> Result<Microphone, Error>
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        self.streams += 1;
        let number = self.streams;
        let sample_rate = config.sample_rate;
        let channels = usize::from(config.channels).max(1);
        let samples = Arc::new(Mutex::new(Vec::with_capacity(sample_rate as usize * 30)));

        let heard = samples.clone();
        let loudness = self.level.clone();
        let commands = self.commands.clone();
        let stream = device.build_input_stream(
            config,
            move |frames: &[T], _: &cpal::InputCallbackInfo| {
                let mut heard = heard.lock().unwrap_or_else(PoisonError::into_inner);
                let start = heard.len();
                // The first channel is the microphone; others repeat it.
                heard.extend(
                    frames
                        .iter()
                        .step_by(channels)
                        .map(|&sample| f32::from_sample(sample)),
                );
                loudness.set(level(&heard[start..]));
            },
            move |error: Error| {
                if breaks_the_stream(error.kind()) {
                    let _ = commands.send(Command::Broken(number, error));
                }
            },
            None,
        )?;
        stream.play()?;
        Ok(Microphone {
            number,
            stream,
            sample_rate,
            samples,
        })
    }

    fn report(&self, input: Input) {
        let _ = self.reports.send(input);
    }
}

/// The others are hiccups that the stream survives.
fn breaks_the_stream(kind: ErrorKind) -> bool {
    !matches!(
        kind,
        ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied
    )
}
