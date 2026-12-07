import Foundation
import XCTest
@testable import PromptPalCore

final class VoiceInputTests: XCTestCase {
    func testBareOptionHoldStartsAndStopsRecording() {
        var sm = OptionHoldStateMachine()

        XCTAssertEqual(sm.handleFlagsChanged(optionDown: true, otherModifiersDown: false), .scheduleHoldTimer)
        XCTAssertEqual(sm.state, .pending)

        XCTAssertEqual(sm.handleHoldTimerFired(), .startRecording)
        XCTAssertEqual(sm.state, .recording)

        XCTAssertEqual(sm.handleFlagsChanged(optionDown: false, otherModifiersDown: false), .stopRecordingAndTranscribe)
        XCTAssertEqual(sm.state, .idle)
    }

    func testQuickOptionTapCancelsBeforeRecording() {
        var sm = OptionHoldStateMachine()

        XCTAssertEqual(sm.handleFlagsChanged(optionDown: true, otherModifiersDown: false), .scheduleHoldTimer)
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: false, otherModifiersDown: false), .cancelHoldTimer)
        XCTAssertEqual(sm.state, .idle)

        // Late timer fire must be ignored.
        XCTAssertEqual(sm.handleHoldTimerFired(), .none)
        XCTAssertEqual(sm.state, .idle)
    }

    func testOptionPlusSpaceBeforeHoldDelaySuppressesRecording() {
        var sm = OptionHoldStateMachine()

        XCTAssertEqual(sm.handleFlagsChanged(optionDown: true, otherModifiersDown: false), .scheduleHoldTimer)
        XCTAssertEqual(sm.handleOtherKeyDown(), .cancelHoldTimer)
        XCTAssertEqual(sm.state, .suppressed)

        // Timer firing while suppressed must not record.
        XCTAssertEqual(sm.handleHoldTimerFired(), .none)
        XCTAssertEqual(sm.state, .suppressed)

        // Releasing Option returns cleanly to idle without transcribing.
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: false, otherModifiersDown: false), .none)
        XCTAssertEqual(sm.state, .idle)
    }

    func testExternalHotKeySafeguardCancelsPendingOrActiveRecording() {
        var sm = OptionHoldStateMachine()

        // Case 1: Option+Space Carbon hotkey fires during pending window.
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: true, otherModifiersDown: false), .scheduleHoldTimer)
        XCTAssertEqual(sm.handleExternalHotKeyTriggered(), .cancelHoldTimer)
        XCTAssertEqual(sm.state, .suppressed)
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: false, otherModifiersDown: false), .none)
        XCTAssertEqual(sm.state, .idle)

        // Case 2: User held Option past delay, then hit Option+Space to open picker.
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: true, otherModifiersDown: false), .scheduleHoldTimer)
        XCTAssertEqual(sm.handleHoldTimerFired(), .startRecording)
        XCTAssertEqual(sm.handleExternalHotKeyTriggered(), .cancelRecording)
        XCTAssertEqual(sm.state, .suppressed)
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: false, otherModifiersDown: false), .none)
        XCTAssertEqual(sm.state, .idle)
    }

    func testOptionWithOtherModifierSuppressesRecording() {
        var sm = OptionHoldStateMachine()

        // Option then Cmd while pending
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: true, otherModifiersDown: false), .scheduleHoldTimer)
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: true, otherModifiersDown: true), .cancelHoldTimer)
        XCTAssertEqual(sm.state, .suppressed)
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: false, otherModifiersDown: false), .none)
        XCTAssertEqual(sm.state, .idle)

        // Cmd+Option pressed together from idle
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: true, otherModifiersDown: true), .none)
        XCTAssertEqual(sm.state, .suppressed)
        XCTAssertEqual(sm.handleFlagsChanged(optionDown: false, otherModifiersDown: false), .none)
        XCTAssertEqual(sm.state, .idle)
    }

    func testVoiceInputConfigRoundTrip() {
        let suiteName = "PromptPalVoiceTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suiteName)!
        defer { defaults.removePersistentDomain(forName: suiteName) }

        let custom = VoiceInputConfig(
            enabled: false,
            baseURL: "http://127.0.0.1:9000",
            model: "mlx-community/Qwen3-ASR-1.7B-bf16",
            language: "zh",
            holdDelayMs: 325,
            restoreClipboard: false,
            pauseMediaDuringRecording: false
        )
        custom.save(to: defaults)

        let loaded = VoiceInputConfig.load(from: defaults)
        XCTAssertEqual(loaded, custom)
    }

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

    func testWAVHeaderFormat() {
        let pcm = Data(repeating: 0x12, count: 3200)
        let wav = AudioRecorderService.makeWAVData(pcmData: pcm, sampleRate: 16_000, channels: 1, bitsPerSample: 16)

        XCTAssertEqual(wav.count, 44 + pcm.count)
        XCTAssertEqual(String(data: wav[0..<4], encoding: .ascii), "RIFF")
        XCTAssertEqual(String(data: wav[8..<12], encoding: .ascii), "WAVE")
        XCTAssertEqual(String(data: wav[12..<16], encoding: .ascii), "fmt ")
        XCTAssertEqual(String(data: wav[36..<40], encoding: .ascii), "data")
    }

    func testMultipartBodyContainsExpectedFields() {
        let body = OMLXTranscriptionService.buildMultipartBody(
            boundary: "TEST-BOUNDARY",
            audioData: Data("WAVBYTES".utf8),
            filename: "sample.wav",
            model: "Qwen3-ASR-1.7B-8bit",
            language: "zh"
        )
        let text = String(decoding: body, as: UTF8.self)
        XCTAssertTrue(text.contains("name=\"model\"\r\n\r\nQwen3-ASR-1.7B-8bit"))
        XCTAssertTrue(text.contains("name=\"response_format\"\r\n\r\njson"))
        XCTAssertTrue(text.contains("name=\"language\"\r\n\r\nzh"))
        XCTAssertTrue(text.contains("filename=\"sample.wav\""))
        XCTAssertTrue(text.contains("WAVBYTES"))
    }
}
