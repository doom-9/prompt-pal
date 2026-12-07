import Foundation
import XCTest
@testable import PromptPalCore

private final class MockAudioOutputDetector: AudioOutputDetecting, @unchecked Sendable {
    var outputting: Bool
    init(outputting: Bool) {
        self.outputting = outputting
    }

    func isOtherProcessOutputtingAudio() -> Bool {
        outputting
    }
}

@MainActor
private final class MockMediaCommandSender: MediaCommandSending {
    var pauseResult: Bool = true
    var playResult: Bool = true
    private(set) var pauseCount: Int = 0
    private(set) var playCount: Int = 0

    func sendPause() -> Bool {
        pauseCount += 1
        return pauseResult
    }

    func sendPlay() -> Bool {
        playCount += 1
        return playResult
    }
}

@MainActor
final class MediaPlaybackControllerTests: XCTestCase {
    func testCoreAudioFilterIgnoresOwnPIDAndUnknownPID() {
        let currentPID: pid_t = 4242

        XCTAssertFalse(
            CoreAudioOutputDetector.hasOtherRunningProcess(
                entries: [
                    (isRunningOutput: true, pid: currentPID),
                    (isRunningOutput: true, pid: nil),
                    (isRunningOutput: false, pid: 9999)
                ],
                currentPID: currentPID
            )
        )

        XCTAssertTrue(
            CoreAudioOutputDetector.hasOtherRunningProcess(
                entries: [
                    (isRunningOutput: true, pid: currentPID),
                    (isRunningOutput: true, pid: nil),
                    (isRunningOutput: true, pid: 9999)
                ],
                currentPID: currentPID
            )
        )
    }

    func testPauseAndResumeWhenOtherProcessIsOutputtingAudio() {
        let detector = MockAudioOutputDetector(outputting: true)
        let sender = MockMediaCommandSender()
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        XCTAssertTrue(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 1)
        XCTAssertEqual(sender.playCount, 0)

        controller.resumeIfPaused()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 1)
        XCTAssertEqual(sender.playCount, 1)
    }

    func testDoesNothingWhenNoOtherProcessIsOutputtingAudio() {
        let detector = MockAudioOutputDetector(outputting: false)
        let sender = MockMediaCommandSender()
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 0)

        controller.resumeIfPaused()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.playCount, 0)
    }

    func testDoesNotResumeWhenPauseCommandFails() {
        let detector = MockAudioOutputDetector(outputting: true)
        let sender = MockMediaCommandSender()
        sender.pauseResult = false
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 1)

        controller.resumeIfPaused()
        XCTAssertEqual(sender.playCount, 0)
    }

    func testDuplicatePauseIsIdempotent() {
        let detector = MockAudioOutputDetector(outputting: true)
        let sender = MockMediaCommandSender()
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        controller.pauseIfPlaying()

        XCTAssertTrue(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 1)
    }

    func testDuplicateResumeIsIdempotent() {
        let detector = MockAudioOutputDetector(outputting: true)
        let sender = MockMediaCommandSender()
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        controller.resumeIfPaused()
        controller.resumeIfPaused()

        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.playCount, 1)
    }

    func testSubsequentSessionPausesAndResumesAgain() {
        let detector = MockAudioOutputDetector(outputting: true)
        let sender = MockMediaCommandSender()
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        controller.resumeIfPaused()

        controller.pauseIfPlaying()
        XCTAssertTrue(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 2)

        controller.resumeIfPaused()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.playCount, 2)
    }
}
