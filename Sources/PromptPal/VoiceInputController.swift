import AppKit
import AVFoundation
import Foundation
import PromptPalCore

@MainActor
final class VoiceInputController: ObservableObject {
    @Published private(set) var config: VoiceInputConfig
    @Published private(set) var isMonitorActive: Bool = false
    @Published private(set) var hasAccessibilityPermission: Bool = false
    @Published private(set) var microphoneStatus: AVAuthorizationStatus = .notDetermined

    private let monitor: OptionHoldMonitor
    private let recorder = AudioRecorderService()
    private let transcriptionService = OMLXTranscriptionService()
    private let hud = VoiceHUDController()

    private var activeTranscriptionTask: Task<Void, Never>?
    private var permissionPollTimer: Timer?

    init(config: VoiceInputConfig = .load()) {
        self.config = config
        self.monitor = OptionHoldMonitor(holdDelayMs: config.holdDelayMs)
        setupCallbacks()
        refreshPermissions()
    }

    func start() {
        refreshPermissions()
        guard config.enabled else {
            stop()
            return
        }

        monitor.holdDelayMs = config.holdDelayMs
        let started = monitor.start()
        isMonitorActive = started

        if !started {
            startPermissionPolling()
        } else {
            stopPermissionPolling()
        }
    }

    func stop() {
        stopPermissionPolling()
        activeTranscriptionTask?.cancel()
        activeTranscriptionTask = nil
        monitor.stop()
        recorder.cancelRecording()
        hud.hide()
        isMonitorActive = false
    }

    func applyConfig(_ newConfig: VoiceInputConfig) {
        config = newConfig
        newConfig.save()
        monitor.holdDelayMs = newConfig.holdDelayMs
        if newConfig.enabled {
            start()
        } else {
            stop()
        }
    }

    func notifyHotKeyTriggered() {
        monitor.notifyHotKeyTriggered()
    }

    func refreshPermissions() {
        hasAccessibilityPermission = OptionHoldMonitor.isAccessibilityTrusted(prompt: false)
        microphoneStatus = AudioRecorderService.authorizationStatus()
        if config.enabled && hasAccessibilityPermission && !isMonitorActive {
            let started = monitor.start()
            isMonitorActive = started
            if started {
                stopPermissionPolling()
            }
        }
    }

    func requestAccessibilityPermission() {
        _ = OptionHoldMonitor.isAccessibilityTrusted(prompt: true)
        refreshPermissions()
        if !hasAccessibilityPermission {
            startPermissionPolling()
        }
    }

    func requestMicrophonePermission() {
        Task { [weak self] in
            _ = await AudioRecorderService.requestPermission()
            self?.refreshPermissions()
        }
    }

    private func setupCallbacks() {
        recorder.onAudioLevel = { [weak self] level in
            self?.hud.updateRecordingLevel(level)
        }

        monitor.onStartRecording = { [weak self] in
            self?.handleStartRecording()
        }

        monitor.onStopRecording = { [weak self] in
            self?.handleStopRecording()
        }

        monitor.onCancelRecording = { [weak self] in
            self?.handleCancelRecording()
        }
    }

    private func handleStartRecording() {
        guard config.enabled else { return }

        // Ensure microphone permission before starting engine.
        let status = AudioRecorderService.authorizationStatus()
        microphoneStatus = status
        if status == .notDetermined {
            Task { [weak self] in
                let granted = await AudioRecorderService.requestPermission()
                self?.refreshPermissions()
                if !granted {
                    self?.hud.showError(AudioRecorderError.permissionDenied.localizedDescription)
                }
            }
            return
        }
        guard status == .authorized else {
            hud.showError(AudioRecorderError.permissionDenied.localizedDescription)
            return
        }

        activeTranscriptionTask?.cancel()
        activeTranscriptionTask = nil

        do {
            try recorder.startRecording()
            hud.showRecording(level: 0)
        } catch {
            hud.showError(error.localizedDescription)
        }
    }

    private func handleCancelRecording() {
        recorder.cancelRecording()
        hud.hide()
    }

    private func handleStopRecording() {
        let audioURL: URL
        do {
            audioURL = try recorder.stopRecording()
        } catch AudioRecorderError.recordingTooShort {
            hud.hide()
            return
        } catch {
            hud.showError(error.localizedDescription)
            return
        }

        let currentConfig = config
        hud.showTranscribing()

        activeTranscriptionTask?.cancel()
        activeTranscriptionTask = Task { [weak self] in
            defer {
                try? FileManager.default.removeItem(at: audioURL)
            }
            guard let self else { return }
            do {
                let text = try await self.transcriptionService.transcribe(
                    audioFileURL: audioURL,
                    config: currentConfig
                )
                guard !Task.isCancelled else { return }
                self.hud.hide()
                ClipboardService.pasteText(text, restoreClipboard: currentConfig.restoreClipboard)
            } catch is CancellationError {
                self.hud.hide()
            } catch {
                self.hud.showError(error.localizedDescription)
            }
        }
    }

    private func startPermissionPolling() {
        guard permissionPollTimer == nil else { return }
        permissionPollTimer = Timer.scheduledTimer(withTimeInterval: 2.0, repeats: true) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.refreshPermissions()
            }
        }
    }

    private func stopPermissionPolling() {
        permissionPollTimer?.invalidate()
        permissionPollTimer = nil
    }
}
