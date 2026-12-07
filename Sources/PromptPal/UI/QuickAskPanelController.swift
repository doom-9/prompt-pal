import AppKit
import Carbon.HIToolbox
import PromptPalCore
import SwiftUI

private final class QuickAskPanel: NSPanel {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { false }
}

@MainActor
final class QuickAskPanelController: NSObject, NSWindowDelegate {
    private let viewModel: QuickAskViewModel
    private let voiceInputController: VoiceInputController
    private let onOpenSettings: () -> Void

    private var panel: QuickAskPanel?
    private var keyMonitor: Any?

    var isVisible: Bool {
        panel?.isVisible == true
    }

    var isKeyPanel: Bool {
        panel?.isVisible == true && panel?.isKeyWindow == true
    }

    init(
        config: QuickAskConfig = .load(),
        voiceInputController: VoiceInputController,
        onOpenSettings: @escaping () -> Void
    ) {
        self.viewModel = QuickAskViewModel(config: config)
        self.voiceInputController = voiceInputController
        self.onOpenSettings = onOpenSettings
        super.init()
    }

    func updateConfig(_ config: QuickAskConfig) {
        viewModel.reloadConfig(config)
    }

    func toggle() {
        if isVisible {
            hide()
        } else {
            show()
        }
    }

    func show() {
        let panel = ensurePanel()
        viewModel.resetSession()
        positionOnActiveScreen(panel)

        panel.makeKeyAndOrderFront(nil)
        installKeyMonitor()
    }

    func hide() {
        removeKeyMonitor()
        viewModel.resetSession()
        panel?.orderOut(nil)
    }

    func receiveVoicePrompt(_ text: String) {
        guard isVisible else { return }
        viewModel.send(text)
    }

    private func ensurePanel() -> QuickAskPanel {
        if let panel { return panel }

        let width: CGFloat = 640
        let height: CGFloat = 480
        let panel = QuickAskPanel(
            contentRect: NSRect(x: 0, y: 0, width: width, height: height),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        panel.level = .floating
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.isMovableByWindowBackground = true
        panel.delegate = self

        let visualEffect = NSVisualEffectView(frame: NSRect(x: 0, y: 0, width: width, height: height))
        visualEffect.material = .hudWindow
        visualEffect.blendingMode = .behindWindow
        visualEffect.state = .active
        visualEffect.wantsLayer = true
        visualEffect.layer?.cornerRadius = 14
        visualEffect.layer?.masksToBounds = true
        visualEffect.autoresizingMask = [.width, .height]

        let rootView = QuickAskView(
            viewModel: viewModel,
            voiceInputController: voiceInputController,
            onClose: { [weak self] in
                self?.hide()
            },
            onOpenSettings: { [weak self] in
                self?.hide()
                self?.onOpenSettings()
            }
        )
        let hostingView = NSHostingView(rootView: rootView)
        hostingView.frame = visualEffect.bounds
        hostingView.autoresizingMask = [.width, .height]
        visualEffect.addSubview(hostingView)

        panel.contentView = visualEffect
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
        let y = visibleFrame.midY - panel.frame.height / 2 + visibleFrame.height * 0.08
        panel.setFrameOrigin(NSPoint(x: x, y: y))
    }

    private func installKeyMonitor() {
        removeKeyMonitor()
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self, self.isVisible else { return event }
            return self.handleKeyDown(event) ? nil : event
        }
    }

    private func removeKeyMonitor() {
        if let keyMonitor {
            NSEvent.removeMonitor(keyMonitor)
            self.keyMonitor = nil
        }
    }

    private func handleKeyDown(_ event: NSEvent) -> Bool {
        if let inputClient = panel?.firstResponder as? NSTextInputClient, inputClient.hasMarkedText() {
            return false
        }

        let modifiers = event.modifierFlags.intersection(.deviceIndependentFlagsMask)

        if modifiers == .command {
            if event.keyCode == UInt16(kVK_ANSI_K) {
                viewModel.resetSession()
                return true
            }
            if event.keyCode == UInt16(kVK_ANSI_Comma) {
                hide()
                onOpenSettings()
                return true
            }
            if event.keyCode == UInt16(kVK_ANSI_W) {
                hide()
                return true
            }
        }

        if Int(event.keyCode) == kVK_Escape {
            hide()
            return true
        }

        return false
    }
}
