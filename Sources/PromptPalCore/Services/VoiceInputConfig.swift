import Foundation

public struct VoiceInputConfig: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var baseURL: String
    public var apiKey: String
    public var model: String
    public var language: String
    public var holdDelayMs: Int
    public var restoreClipboard: Bool
    public var pauseMediaDuringRecording: Bool

    private static let defaultsKey = "PromptPal.VoiceInputConfig"

    public init(
        enabled: Bool = true,
        baseURL: String = "http://127.0.0.1:8000",
        apiKey: String = "",
        model: String = "Qwen3-ASR-1.7B-8bit",
        language: String = "",
        holdDelayMs: Int = 250,
        restoreClipboard: Bool = true,
        pauseMediaDuringRecording: Bool = true
    ) {
        self.enabled = enabled
        self.baseURL = baseURL
        self.apiKey = apiKey
        self.model = model
        self.language = language
        self.holdDelayMs = holdDelayMs
        self.restoreClipboard = restoreClipboard
        self.pauseMediaDuringRecording = pauseMediaDuringRecording
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        enabled = try container.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        baseURL = try container.decodeIfPresent(String.self, forKey: .baseURL) ?? "http://127.0.0.1:8000"
        apiKey = try container.decodeIfPresent(String.self, forKey: .apiKey) ?? ""
        model = try container.decodeIfPresent(String.self, forKey: .model) ?? "Qwen3-ASR-1.7B-8bit"
        language = try container.decodeIfPresent(String.self, forKey: .language) ?? ""
        holdDelayMs = try container.decodeIfPresent(Int.self, forKey: .holdDelayMs) ?? 250
        restoreClipboard = try container.decodeIfPresent(Bool.self, forKey: .restoreClipboard) ?? true
        pauseMediaDuringRecording = try container.decodeIfPresent(Bool.self, forKey: .pauseMediaDuringRecording) ?? true
    }

    public static let `default` = VoiceInputConfig()

    public static func load(from defaults: UserDefaults = .standard) -> VoiceInputConfig {
        guard let data = defaults.data(forKey: defaultsKey),
              let config = try? JSONDecoder().decode(VoiceInputConfig.self, from: data) else {
            return .default
        }
        return config
    }

    public func save(to defaults: UserDefaults = .standard) {
        if let data = try? JSONEncoder().encode(self) {
            defaults.set(data, forKey: Self.defaultsKey)
        }
    }
}
