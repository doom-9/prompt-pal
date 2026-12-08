import Foundation
import XCTest
@testable import PromptPalCore

private final class MockAudioOutputDetector: AudioOutputDetecting, @unchecked Sendable {
    var runningPIDs: Set<pid_t>
    init(runningPIDs: Set<pid_t>) {
        self.runningPIDs = runningPIDs
    }

    func runningOutputPIDs() -> Set<pid_t> {
        runningPIDs
    }
}

@MainActor
private final class MockMediaCommandSender: MediaCommandSending {
    var autoCompletePause: Bool = true
    var pauseResult: Bool = true
    private(set) var pauseCount: Int = 0
    private(set) var playCount: Int = 0
    private var pendingPauseCompletions: [@MainActor (Bool) -> Void] = []

    func sendPause(completion: @escaping @MainActor (Bool) -> Void) {
        pauseCount += 1
        if autoCompletePause {
            completion(pauseResult)
        } else {
            pendingPauseCompletions.append(completion)
        }
    }

    func completeNextPause(succeeded: Bool) {
        guard !pendingPauseCompletions.isEmpty else { return }
        let completion = pendingPauseCompletions.removeFirst()
        completion(succeeded)
    }

    func sendPlay() {
        playCount += 1
    }
}

@MainActor
final class MediaPlaybackControllerTests: XCTestCase {
    func testCoreAudioFilterIgnoresOwnPIDAndUnknownPID() {
        let currentPID: pid_t = 4242

        XCTAssertEqual(
            CoreAudioOutputDetector.otherRunningProcessPIDs(
                entries: [
                    (isRunningOutput: true, pid: currentPID),
                    (isRunningOutput: true, pid: nil),
                    (isRunningOutput: false, pid: 9999)
                ],
                currentPID: currentPID
            ),
            []
        )

        XCTAssertEqual(
            CoreAudioOutputDetector.otherRunningProcessPIDs(
                entries: [
                    (isRunningOutput: true, pid: currentPID),
                    (isRunningOutput: true, pid: nil),
                    (isRunningOutput: true, pid: 9999),
                    (isRunningOutput: true, pid: 24642)
                ],
                currentPID: currentPID
            ),
            [9999, 24642]
        )
    }

    func testPauseCommandReplyEvaluation() {
        XCTAssertTrue(SystemMediaCommandSender.isPauseCommandSucceeded(sendError: 0, statuses: [0]))
        XCTAssertTrue(SystemMediaCommandSender.isPauseCommandSucceeded(sendError: 0, statuses: []))
        XCTAssertFalse(SystemMediaCommandSender.isPauseCommandSucceeded(sendError: 18, statuses: []))
        XCTAssertFalse(SystemMediaCommandSender.isPauseCommandSucceeded(sendError: 35, statuses: [0]))
        XCTAssertFalse(SystemMediaCommandSender.isPauseCommandSucceeded(sendError: 0, statuses: [2]))
        XCTAssertFalse(SystemMediaCommandSender.isPauseCommandSucceeded(sendError: 0, statuses: [10]))
    }

    func testPauseAndResumeEvenWhenPlayerKeepsCoreAudioOutputRunning() {
        // QQ Music keeps kAudioProcessPropertyIsRunningOutput == 1 even while paused.
        let detector = MockAudioOutputDetector(runningPIDs: [58257])
        let sender = MockMediaCommandSender()
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        XCTAssertTrue(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 1)
        XCTAssertEqual(sender.playCount, 0)

        // PID 58257 is still in runningPIDs when Option is released.
        controller.resumeIfPaused()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 1)
        XCTAssertEqual(sender.playCount, 1)
    }

    func testDoesNotResumeWhenPauseCommandFails() {
        let detector = MockAudioOutputDetector(runningPIDs: [24642])
        let sender = MockMediaCommandSender()
        sender.pauseResult = false
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 1)

        controller.resumeIfPaused()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.playCount, 0)
    }

    func testResumeBeforeAsyncPauseReplyResumesOncePauseSucceeds() {
        let detector = MockAudioOutputDetector(runningPIDs: [58257])
        let sender = MockMediaCommandSender()
        sender.autoCompletePause = false
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 1)

        // User releases Option before async pause callback returns.
        controller.resumeIfPaused()
        XCTAssertEqual(sender.playCount, 0)

        // Pause reply arrives with success -> immediately resume.
        sender.completeNextPause(succeeded: true)
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.playCount, 1)
    }

    func testResumeBeforeAsyncPauseReplyDoesNotPlayWhenPauseFails() {
        let detector = MockAudioOutputDetector(runningPIDs: [24642])
        let sender = MockMediaCommandSender()
        sender.autoCompletePause = false
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        controller.resumeIfPaused()
        sender.completeNextPause(succeeded: false)

        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.playCount, 0)
    }

    func testRePausingBeforeInFlightPauseReplyCancelsPendingResume() {
        let detector = MockAudioOutputDetector(runningPIDs: [58257])
        let sender = MockMediaCommandSender()
        sender.autoCompletePause = false
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        controller.resumeIfPaused()
        // User starts another recording before the first pause reply arrives.
        controller.pauseIfPlaying()

        sender.completeNextPause(succeeded: true)
        XCTAssertTrue(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 1)
        XCTAssertEqual(sender.playCount, 0)

        controller.resumeIfPaused()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.playCount, 1)
    }

    func testDoesNothingWhenNoOtherProcessIsOutputtingAudio() {
        let detector = MockAudioOutputDetector(runningPIDs: [])
        let sender = MockMediaCommandSender()
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 0)

        controller.resumeIfPaused()
        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.playCount, 0)
    }

    func testDuplicatePauseIsIdempotent() {
        let detector = MockAudioOutputDetector(runningPIDs: [58257])
        let sender = MockMediaCommandSender()
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        controller.pauseIfPlaying()

        XCTAssertTrue(controller.didPauseMedia)
        XCTAssertEqual(sender.pauseCount, 1)
    }

    func testDuplicateResumeIsIdempotent() {
        let detector = MockAudioOutputDetector(runningPIDs: [58257])
        let sender = MockMediaCommandSender()
        let controller = MediaPlaybackController(detector: detector, sender: sender)

        controller.pauseIfPlaying()
        controller.resumeIfPaused()
        controller.resumeIfPaused()

        XCTAssertFalse(controller.didPauseMedia)
        XCTAssertEqual(sender.playCount, 1)
    }

    func testSubsequentSessionPausesAndResumesAgain() {
        let detector = MockAudioOutputDetector(runningPIDs: [58257])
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
