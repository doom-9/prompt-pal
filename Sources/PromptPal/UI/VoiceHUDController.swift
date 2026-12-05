import AppKit
import SwiftUI

enum VoiceHUDState: Equatable {
    case hidden
    case recording(level: Float)
    case transcribing
    case error(String)
}

@MainActor
final class VoiceHUDViewModel: ObservableObject {
    @Published var state: VoiceHUDState = .hidden
}

private final class NonActivatingHUDPanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

private struct VoiceHUDView: View {
    @ObservedObject var viewModel: VoiceHUDViewModel

    var body: some View {
        Group {
            switch viewModel.state {
            case .hidden:
                EmptyView()

            case .recording(let level):
                HStack(spacing: 10) {
                    Circle()
                        .fill(Color.red)
                        .frame(width: 9, height: 9)
                        .shadow(color: .red.opacity(0.6), radius: 4)

                    Text("正在录音…")
                        .font(.system(size: 13, weight: .medium))

                    VoiceLevelBars(level: level)
                        .frame(width: 28, height: 14)

                    Text("松开 ⌥ 识别")
                        .font(.system(size: 11))
                        .foregroundStyle(.secondary)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 9)

            case .transcribing:
                HStack(spacing: 8) {
                    ProgressView()
                        .controlSize(.small)
                    Text("正在识别语音…")
                        .font(.system(size: 13, weight: .medium))
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 9)

            case .error(let message):
                HStack(spacing: 8) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(.orange)
                    Text(message)
                        .font(.system(size: 12, weight: .medium))
                        .lineLimit(2)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
            }
        }
        .background(.ultraThinMaterial, in: Capsule())
        .overlay(
            Capsule()
                .strokeBorder(Color.primary.opacity(0.12), lineWidth: 0.75)
        )
        .shadow(color: .black.opacity(0.18), radius: 10, y: 4)
        .fixedSize()
        .padding(8)
    }
}

private struct VoiceLevelBars: View {
    let level: Float

    var body: some View {
        HStack(spacing: 3) {
            ForEach(0..<4, id: \.self) { index in
                let scale = barScale(for: index)
                Capsule()
                    .fill(Color.red.opacity(0.85))
                    .frame(width: 3, height: max(4, 14 * scale))
            }
        }
        .animation(.easeOut(duration: 0.08), value: level)
    }

    private func barScale(for index: Int) -> CGFloat {
        let weights: [Float] = [0.55, 1.0, 0.85, 0.65]
        let clamped = min(1.0, max(0.15, level * weights[index]))
        return CGFloat(clamped)
    }
}

@MainActor
final class VoiceHUDController {
    private let viewModel = VoiceHUDViewModel()
    private var panel: NonActivatingHUDPanel?
    private var autoHideTask: Task<Void, Never>?

    func showRecording(level: Float = 0) {
        autoHideTask?.cancel()
        viewModel.state = .recording(level: level)
        presentPanel()
    }

    func updateRecordingLevel(_ level: Float) {
        guard case .recording = viewModel.state else { return }
        viewModel.state = .recording(level: level)
    }

    func showTranscribing() {
        autoHideTask?.cancel()
        viewModel.state = .transcribing
        presentPanel()
    }

    func showError(_ message: String, duration: TimeInterval = 2.6) {
        autoHideTask?.cancel()
        viewModel.state = .error(message)
        presentPanel()
        autoHideTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(duration))
            guard !Task.isCancelled else { return }
            self?.hide()
        }
    }

    func hide() {
        autoHideTask?.cancel()
        autoHideTask = nil
        viewModel.state = .hidden
        panel?.orderOut(nil)
    }

    private func presentPanel() {
        let panel = ensurePanel()
        if let hosting = panel.contentView as? NSHostingView<VoiceHUDView> {
            hosting.layoutSubtreeIfNeeded()
            let size = hosting.fittingSize
            if size.width > 0 && size.height > 0 {
                panel.setContentSize(size)
            }
        }
        positionOnActiveScreen(panel)
        panel.orderFrontRegardless()
    }

    private func ensurePanel() -> NonActivatingHUDPanel {
        if let panel { return panel }

        let hostingView = NSHostingView(rootView: VoiceHUDView(viewModel: viewModel))
        let panel = NonActivatingHUDPanel(
            contentRect: NSRect(x: 0, y: 0, width: 240, height: 48),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        panel.level = .floating
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.ignoresMouseEvents = true
        panel.contentView = hostingView
        self.panel = panel
        return panel
    }

    private func positionOnActiveScreen(_ panel: NSPanel) {
        let mouseLocation = NSEvent.mouseLocation
        let screen = NSScreen.screens.first(where: { $0.frame.contains(mouseLocation) }) ?? NSScreen.main
        guard let visibleFrame = screen?.visibleFrame else {
            panel.center()
            return
        }
        let x = visibleFrame.midX - panel.frame.width / 2
        let y = visibleFrame.minY + 64
        panel.setFrameOrigin(NSPoint(x: x, y: y))
    }
}
