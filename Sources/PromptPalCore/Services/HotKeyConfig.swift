import AppKit
import Carbon.HIToolbox
import Foundation

public struct HotKeyConfig: Codable, Equatable, Sendable {
    public var keyCode: UInt32
    public var carbonModifiers: UInt32

    private static let defaultsKey = "PromptPal.GlobalHotKey"

    public init(keyCode: UInt32, carbonModifiers: UInt32) {
        self.keyCode = keyCode
        self.carbonModifiers = carbonModifiers
    }

    public static let defaultHotKey = HotKeyConfig(
        keyCode: UInt32(kVK_Space),
        carbonModifiers: UInt32(optionKey)
    )

    public static let defaultQuickAskHotKey = HotKeyConfig(
        keyCode: UInt32(kVK_ANSI_A),
        carbonModifiers: UInt32(optionKey)
    )

    public var displayString: String {
        var mods = ""
        if carbonModifiers & UInt32(controlKey) != 0 { mods += "⌃" }
        if carbonModifiers & UInt32(optionKey) != 0 { mods += "⌥" }
        if carbonModifiers & UInt32(shiftKey) != 0 { mods += "⇧" }
        if carbonModifiers & UInt32(cmdKey) != 0 { mods += "⌘" }
        let key = Self.keyName(for: keyCode)
        return mods.isEmpty ? key : "\(mods) \(key)"
    }

    public static func load(from defaults: UserDefaults = .standard) -> HotKeyConfig {
        load(forKey: defaultsKey, default: defaultHotKey, from: defaults)
    }

    public static func load(
        forKey key: String,
        default fallback: HotKeyConfig,
        from defaults: UserDefaults = .standard
    ) -> HotKeyConfig {
        guard let data = defaults.data(forKey: key),
              let config = try? JSONDecoder().decode(HotKeyConfig.self, from: data) else {
            return fallback
        }
        return config
    }

    public func save(to defaults: UserDefaults = .standard) {
        save(forKey: Self.defaultsKey, to: defaults)
    }

    public func save(forKey key: String, to defaults: UserDefaults = .standard) {
        if let data = try? JSONEncoder().encode(self) {
            defaults.set(data, forKey: key)
        }
    }

    public static func carbonModifiers(from flags: NSEvent.ModifierFlags) -> UInt32 {
        var result: UInt32 = 0
        if flags.contains(.command) { result |= UInt32(cmdKey) }
        if flags.contains(.option) { result |= UInt32(optionKey) }
        if flags.contains(.control) { result |= UInt32(controlKey) }
        if flags.contains(.shift) { result |= UInt32(shiftKey) }
        return result
    }

    private static func keyName(for keyCode: UInt32) -> String {
        keyNames[Int(keyCode)] ?? "Key(\(keyCode))"
    }

    private static let keyNames: [Int: String] = [
        kVK_Space: "Space",
        kVK_Return: "Return",
        kVK_Tab: "Tab",
        kVK_Delete: "Delete",
        kVK_Escape: "Esc",
        kVK_ANSI_A: "A", kVK_ANSI_B: "B", kVK_ANSI_C: "C", kVK_ANSI_D: "D",
        kVK_ANSI_E: "E", kVK_ANSI_F: "F", kVK_ANSI_G: "G", kVK_ANSI_H: "H",
        kVK_ANSI_I: "I", kVK_ANSI_J: "J", kVK_ANSI_K: "K", kVK_ANSI_L: "L",
        kVK_ANSI_M: "M", kVK_ANSI_N: "N", kVK_ANSI_O: "O", kVK_ANSI_P: "P",
        kVK_ANSI_Q: "Q", kVK_ANSI_R: "R", kVK_ANSI_S: "S", kVK_ANSI_T: "T",
        kVK_ANSI_U: "U", kVK_ANSI_V: "V", kVK_ANSI_W: "W", kVK_ANSI_X: "X",
        kVK_ANSI_Y: "Y", kVK_ANSI_Z: "Z",
        kVK_ANSI_0: "0", kVK_ANSI_1: "1", kVK_ANSI_2: "2", kVK_ANSI_3: "3",
        kVK_ANSI_4: "4", kVK_ANSI_5: "5", kVK_ANSI_6: "6", kVK_ANSI_7: "7",
        kVK_ANSI_8: "8", kVK_ANSI_9: "9",
        kVK_ANSI_Minus: "-", kVK_ANSI_Equal: "=",
        kVK_ANSI_LeftBracket: "[", kVK_ANSI_RightBracket: "]",
        kVK_ANSI_Semicolon: ";", kVK_ANSI_Quote: "'",
        kVK_ANSI_Comma: ",", kVK_ANSI_Period: ".", kVK_ANSI_Slash: "/",
        kVK_ANSI_Backslash: "\\", kVK_ANSI_Grave: "`",
        kVK_F1: "F1", kVK_F2: "F2", kVK_F3: "F3", kVK_F4: "F4",
        kVK_F5: "F5", kVK_F6: "F6", kVK_F7: "F7", kVK_F8: "F8",
        kVK_F9: "F9", kVK_F10: "F10", kVK_F11: "F11", kVK_F12: "F12"
    ]
}
