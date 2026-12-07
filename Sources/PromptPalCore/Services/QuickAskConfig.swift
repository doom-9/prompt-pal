import Foundation

public struct QuickAskConfig: Codable, Equatable, Sendable {
    public var hotKey: HotKeyConfig
    public var baseURL: String
    public var apiKey: String
    public var model: String
    public var systemPrompt: String

    private static let defaultsKey = "PromptPal.QuickAskConfig"

    public init(
        hotKey: HotKeyConfig = .defaultQuickAskHotKey,
        baseURL: String = "http://127.0.0.1:8000",
        apiKey: String = "",
        model: String = "Qwen4-35B-A3B-Uncensored-oQ4e-mtp",
        systemPrompt: String = "请用简洁、清晰、直接的方式回答用户的问题。"
    ) {
        self.hotKey = hotKey
        self.baseURL = baseURL
        self.apiKey = apiKey
        self.model = model
        self.systemPrompt = systemPrompt
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        hotKey = try container.decodeIfPresent(HotKeyConfig.self, forKey: .hotKey) ?? .defaultQuickAskHotKey
        baseURL = try container.decodeIfPresent(String.self, forKey: .baseURL) ?? "http://127.0.0.1:8000"
        apiKey = try container.decodeIfPresent(String.self, forKey: .apiKey) ?? ""
        model = try container.decodeIfPresent(String.self, forKey: .model) ?? "Qwen4-35B-A3B-Uncensored-oQ4e-mtp"
        systemPrompt = try container.decodeIfPresent(String.self, forKey: .systemPrompt)
            ?? "请用简洁、清晰、直接的方式回答用户的问题。"
    }

    public static let `default` = QuickAskConfig()

    public static func load(from defaults: UserDefaults = .standard) -> QuickAskConfig {
        guard let data = defaults.data(forKey: defaultsKey),
              let config = try? JSONDecoder().decode(QuickAskConfig.self, from: data) else {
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
