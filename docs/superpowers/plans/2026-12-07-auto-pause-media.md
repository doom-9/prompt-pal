# Auto-Pause Media During Voice Recording Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Automatically pause any playing macOS media when Option-hold voice recording starts, and immediately resume playback when recording ends, cancels, or fails, controlled by a default-on toggle in Settings.

**Architecture:** Add a testable `MediaPlaybackController` in `PromptPalCore` backed by two small protocols: `AudioOutputDetecting` (CoreAudio process output detection excluding PromptPal's own PID) and `MediaCommandSending` (`MediaRemote` explicit pause/play with `NX_KEYTYPE_PLAY` media-key fallback). Wire `MediaPlaybackController` into `VoiceInputController`'s recording lifecycle and expose `pauseMediaDuringRecording` in `VoiceInputConfig` and `SettingsView`.

**Tech Stack:** Swift 6.0, SwiftPM, macOS 14+ (CoreAudio `AudioHardware` process list on macOS 14.2+, `AppKit`/`IOKit` media key fallback, dynamic `MediaRemote.framework`), SwiftUI, XCTest.

**Spec:** `docs/superpowers/specs/2026-12-07-auto-pause-media-design.md`

## Global Constraints

- Target platform: macOS 14.0+ (`Package.swift`), Swift 6 strict concurrency.
- Zero AppleScript / Automation permission prompts.
- Must never start media playback if nothing was playing before recording began.
- Must resume immediately when Option is released (do not wait for transcription), including on `recordingTooShort`, cancel, recorder start failure, and `VoiceInputController.stop()`.
- Existing saved `VoiceInputConfig` JSON without `pauseMediaDuringRecording` must decode with default `true`.

## Review Focus

- **Nothing playing before Option hold:** `pauseIfPlaying()` followed by `resumeIfPaused()` must send neither pause nor play.
- **Pause command fails:** If `sendPause()` returns `false`, `didPauseMedia` must remain `false` so `resumeIfPaused()` does not unexpectedly send play.
- **Duplicate `pauseIfPlaying()` calls:** Calling `pauseIfPlaying()` twice before resuming must only send one pause command.
- **Duplicate `resumeIfPaused()` calls (e.g., stop + cancel or stop + deinit):** Second call must be a no-op so play is never sent twice.
- **Back-to-back recording sessions:** After one pause/resume cycle completes, a subsequent recording session must pause and resume normally again.

---

### Task 1: Add `pauseMediaDuringRecording` to `VoiceInputConfig`

**Files:**
- Modify: `Sources/PromptPalCore/Services/VoiceInputConfig.swift:3-42`
- Test: `Tests/PromptPalTests/VoiceInputTests.swift:83-101`

**Interfaces:**
- Consumes: Existing `VoiceInputConfig` in `Sources/PromptPalCore/Services/VoiceInputConfig.swift`
- Produces: `VoiceInputConfig.pauseMediaDuringRecording: Bool` (default `true`) in `init(...)` and backward-compatible `init(from decoder:)`

- [ ] **Step 1: Write failing tests in `Tests/PromptPalTests/VoiceInputTests.swift`**

Update `testVoiceInputConfigRoundTrip()` to pass `pauseMediaDuringRecording: false` and add `testVoiceInputConfigLegacyDecodeDefaultsPauseMediaToTrue()`:

```swift
func testVoiceInputConfigLegacyDecodeDefaultsPauseMediaToTrue() throws {
    let legacyJSON = """
    {
        "enabled": true,
        "baseURL": "http://127.0.0.1:8000",
        "apiKey": "",
        "model": "Qwen3-ASR-1.7B-8bit",
        "language": "",
        "holdDelayMs": 250,
        "restoreClipboard": true
    }
    """
    let decoded = try JSONDecoder().decode(VoiceInputConfig.self, from: Data(legacyJSON.utf8))
    XCTAssertTrue(decoded.pauseMediaDuringRecording)
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `swift test --filter VoiceInputTests`
Expected: FAIL to compile because `VoiceInputConfig` has no `pauseMediaDuringRecording` member.

- [ ] **Step 3: Add `pauseMediaDuringRecording` to `Sources/PromptPalCore/Services/VoiceInputConfig.swift`**

Add `public var pauseMediaDuringRecording: Bool` with default `true` in `init(...)` and `try container.decodeIfPresent(Bool.self, forKey: .pauseMediaDuringRecording) ?? true` in `init(from decoder:)`.

- [ ] **Step 4: Run test to verify it passes**

Run: `swift test --filter VoiceInputTests`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add Sources/PromptPalCore/Services/VoiceInputConfig.swift Tests/PromptPalTests/VoiceInputTests.swift
git commit -m "feat(voice): add pauseMediaDuringRecording to VoiceInputConfig"
```

---

### Task 2: Implement `MediaPlaybackController` in `PromptPalCore`

**Files:**
- Create: `Sources/PromptPalCore/Services/MediaPlaybackController.swift`
- Test: `Tests/PromptPalTests/MediaPlaybackControllerTests.swift`

**Interfaces:**
- Consumes: macOS `CoreAudio`, `AppKit`, `Foundation`
- Produces:
  - `public protocol AudioOutputDetecting: Sendable { func isOtherProcessOutputtingAudio() -> Bool }`
  - `public protocol MediaCommandSending: Sendable { func sendPause() -> Bool; func sendPlay() -> Bool }`
  - `public struct CoreAudioOutputDetector: AudioOutputDetecting`
  - `public final class SystemMediaCommandSender: MediaCommandSending, @unchecked Sendable`
  - `public final class MediaPlaybackController` with:
    - `public private(set) var didPauseMedia: Bool`
    - `public init(detector: any AudioOutputDetecting = CoreAudioOutputDetector(), sender: any MediaCommandSending = SystemMediaCommandSender())`
    - `public func pauseIfPlaying()`
    - `public func resumeIfPaused()`

- [ ] **Step 1: Write failing unit tests in `Tests/PromptPalTests/MediaPlaybackControllerTests.swift`**

Cover all 5 Review Focus cases plus the happy path using mock `AudioOutputDetecting` and `MediaCommandSending`:
- `testPauseAndResumeWhenOtherProcessIsOutputtingAudio`
- `testDoesNothingWhenNoOtherProcessIsOutputtingAudio`
- `testDoesNotResumeWhenPauseCommandFails`
- `testDuplicatePauseIsIdempotent`
- `testDuplicateResumeIsIdempotent`
- `testSubsequentSessionPausesAndResumesAgain`

- [ ] **Step 2: Run test to verify it fails**

Run: `swift test --filter MediaPlaybackControllerTests`
Expected: FAIL to compile (`MediaPlaybackController` not found).

- [ ] **Step 3: Implement `Sources/PromptPalCore/Services/MediaPlaybackController.swift`**

- `CoreAudioOutputDetector.isOtherProcessOutputtingAudio()`:
  - Guard `#available(macOS 14.2, *)`, else return `false`.
  - Query `kAudioHardwarePropertyProcessObjectList` on `kAudioObjectSystemObject`.
  - For each `AudioObjectID`, check `kAudioProcessPropertyIsRunningOutput != 0` and `kAudioProcessPropertyPID != getpid()`. Return `true` on the first match, else `false`.
- `SystemMediaCommandSender`:
  - Dynamically load `/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote` via `dlopen` and resolve `MRMediaRemoteSendCommand` (`@convention(c) (UInt32, UnsafeRawPointer?) -> Bool`).
  - `sendPause()` calls `MRMediaRemoteSendCommand(1, nil)` (`kMRPause = 1`); `sendPlay()` calls `MRMediaRemoteSendCommand(0, nil)` (`kMRPlay = 0`).
  - If symbol is unavailable or returns `false`, fall back to posting `NX_KEYTYPE_PLAY` (key code `16`) key-down (`0x0a << 8`) and key-up (`0x0b << 8`) via `NSEvent.otherEvent(with: .systemDefined, ..., subtype: 8, data1: ...)` -> `.cgEvent?.post(tap: .cghidEventTap)`, returning `true` if events were posted.
- `MediaPlaybackController`:
  - `pauseIfPlaying()`: if `!didPauseMedia && detector.isOtherProcessOutputtingAudio() && sender.sendPause()`, set `didPauseMedia = true`.
  - `resumeIfPaused()`: guard `didPauseMedia` else return; set `didPauseMedia = false`; `_ = sender.sendPlay()`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `swift test --filter MediaPlaybackControllerTests`
Expected: PASS (all 6 tests)

- [ ] **Step 5: Commit**

```bash
git add Sources/PromptPalCore/Services/MediaPlaybackController.swift Tests/PromptPalTests/MediaPlaybackControllerTests.swift
git commit -m "feat(voice): add MediaPlaybackController with CoreAudio detection"
```

---

### Task 3: Integrate into `VoiceInputController` and `SettingsView`

**Files:**
- Modify: `Sources/PromptPal/VoiceInputController.swift:20-200`
- Modify: `Sources/PromptPal/UI/SettingsView.swift:24-31,130-140,244-267`

**Interfaces:**
- Consumes: `VoiceInputConfig.pauseMediaDuringRecording` (Task 1), `MediaPlaybackController` (Task 2)
- Produces: End-to-end auto-pause/resume during Option-hold voice recording and Settings UI toggle `"录音时自动暂停媒体播放"`

- [ ] **Step 1: Wire `MediaPlaybackController` into `Sources/PromptPal/VoiceInputController.swift`**

- Add `private let mediaController = MediaPlaybackController()`.
- In `handleStartRecording()`: right before `try recorder.startRecording()`, if `config.pauseMediaDuringRecording`, call `mediaController.pauseIfPlaying()`. In the `catch` block of `recorder.startRecording()`, call `mediaController.resumeIfPaused()`.
- In `handleStopRecording()`: right after `recorder.stopRecording()` (use `defer { mediaController.resumeIfPaused() }` before `do { audioURL = try recorder.stopRecording() }` so normal stop, `recordingTooShort`, and any error all resume immediately before transcription starts).
- In `handleCancelRecording()` and `stop()`: call `mediaController.resumeIfPaused()`.

- [ ] **Step 2: Add Settings toggle in `Sources/PromptPal/UI/SettingsView.swift`**

- Add `@State private var pauseMediaDuringRecording: Bool = VoiceInputConfig.default.pauseMediaDuringRecording`.
- Add `Toggle("录音时自动暂停媒体播放", isOn: $pauseMediaDuringRecording)` with `.onChange(of: pauseMediaDuringRecording) { _, _ in saveVoiceConfig() }` next to `restoreClipboard` in the voice input section.
- Wire `pauseMediaDuringRecording` in `loadVoiceConfig()` and `saveVoiceConfig()`.

- [ ] **Step 3: Build and run full test suite**

Run: `swift build && swift test`
Expected: Build succeeds with 0 errors and all tests in `PromptPalTests` pass.

- [ ] **Step 4: Commit**

```bash
git add Sources/PromptPal/VoiceInputController.swift Sources/PromptPal/UI/SettingsView.swift docs/superpowers/specs/2026-12-07-auto-pause-media-design.md docs/superpowers/plans/2026-12-07-auto-pause-media.md
git commit -m "feat(voice): auto-pause media during Option-hold recording"
```
