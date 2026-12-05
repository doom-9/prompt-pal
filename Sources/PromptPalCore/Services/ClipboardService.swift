import AppKit
import Carbon.HIToolbox

public enum ClipboardService {
    public static func copy(_ text: String) {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }

    /// Inserts `text` into the currently focused input box by placing it on the
    /// clipboard, synthesizing `⌘V`, and optionally restoring the prior clipboard.
    @MainActor
    public static func pasteText(_ text: String, restoreClipboard: Bool = true) {
        let pasteboard = NSPasteboard.general
        let savedItems: [[(NSPasteboard.PasteboardType, Data)]] = restoreClipboard
            ? snapshot(pasteboard: pasteboard)
            : []

        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
        let injectedChangeCount = pasteboard.changeCount

        sendCommandV()

        if restoreClipboard && !savedItems.isEmpty {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) {
                guard pasteboard.changeCount == injectedChangeCount else { return }
                restore(items: savedItems, to: pasteboard)
            }
        }
    }

    private static func snapshot(pasteboard: NSPasteboard) -> [[(NSPasteboard.PasteboardType, Data)]] {
        guard let items = pasteboard.pasteboardItems else { return [] }
        return items.compactMap { item in
            let pairs: [(NSPasteboard.PasteboardType, Data)] = item.types.compactMap { type in
                guard let data = item.data(forType: type) else { return nil }
                return (type, data)
            }
            return pairs.isEmpty ? nil : pairs
        }
    }

    private static func restore(
        items: [[(NSPasteboard.PasteboardType, Data)]],
        to pasteboard: NSPasteboard
    ) {
        pasteboard.clearContents()
        let restored = items.map { pairs -> NSPasteboardItem in
            let item = NSPasteboardItem()
            for (type, data) in pairs {
                item.setData(data, forType: type)
            }
            return item
        }
        pasteboard.writeObjects(restored)
    }

    private static func sendCommandV() {
        guard let source = CGEventSource(stateID: .combinedSessionState) else { return }
        let vKeyCode = CGKeyCode(kVK_ANSI_V)

        guard let keyDown = CGEvent(keyboardEventSource: source, virtualKey: vKeyCode, keyDown: true),
              let keyUp = CGEvent(keyboardEventSource: source, virtualKey: vKeyCode, keyDown: false) else {
            return
        }

        keyDown.flags = .maskCommand
        keyUp.flags = .maskCommand

        keyDown.post(tap: .cghidEventTap)
        keyUp.post(tap: .cghidEventTap)
    }
}
