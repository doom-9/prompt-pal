import Foundation

public enum TranscriptionError: Error, LocalizedError {
    case invalidURL(String)
    case serverUnreachable(String)
    case httpError(Int, String)
    case invalidResponse
    case emptyTranscription

    public var errorDescription: String? {
        switch self {
        case .invalidURL(let raw):
            return "oMLX 服务地址无效：\(raw)"
        case .serverUnreachable(let detail):
            return "无法连接 oMLX 服务，请确认 oMLX 已启动（\(detail)）"
        case .httpError(let code, let body):
            let trimmed = body.trimmingCharacters(in: .whitespacesAndNewlines)
            if trimmed.isEmpty {
                return "oMLX 识别失败（HTTP \(code)）"
            }
            return "oMLX 识别失败（HTTP \(code)）：\(trimmed.prefix(120))"
        case .invalidResponse:
            return "oMLX 返回了无法解析的响应"
        case .emptyTranscription:
            return "未识别到有效语音内容"
        }
    }
}

private struct TranscriptionJSONResponse: Decodable {
    let text: String
}

public final class OMLXTranscriptionService: Sendable {
    private let session: URLSession

    public init(timeoutInterval: TimeInterval = 60) {
        let config = URLSessionConfiguration.default
        config.timeoutIntervalForRequest = timeoutInterval
        config.timeoutIntervalForResource = timeoutInterval
        self.session = URLSession(configuration: config)
    }

    public func transcribe(audioFileURL: URL, config: VoiceInputConfig) async throws -> String {
        let trimmedBase = config.baseURL.trimmingCharacters(in: .whitespacesAndNewlines)
            .trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        guard let url = URL(string: "\(trimmedBase)/v1/audio/transcriptions") else {
            throw TranscriptionError.invalidURL(config.baseURL)
        }

        let audioData = try Data(contentsOf: audioFileURL)
        let boundary = "PromptPal-\(UUID().uuidString)"
        let body = Self.buildMultipartBody(
            boundary: boundary,
            audioData: audioData,
            filename: audioFileURL.lastPathComponent,
            model: config.model.trimmingCharacters(in: .whitespacesAndNewlines),
            language: config.language.trimmingCharacters(in: .whitespacesAndNewlines)
        )

        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("multipart/form-data; boundary=\(boundary)", forHTTPHeaderField: "Content-Type")
        if let resolvedKey = Self.resolveAPIKey(configuredKey: config.apiKey, targetURL: url) {
            request.setValue("Bearer \(resolvedKey)", forHTTPHeaderField: "Authorization")
        }
        request.httpBody = body

        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await session.data(for: request)
        } catch {
            throw TranscriptionError.serverUnreachable(error.localizedDescription)
        }

        guard let httpResponse = response as? HTTPURLResponse else {
            throw TranscriptionError.invalidResponse
        }

        guard (200..<300).contains(httpResponse.statusCode) else {
            let bodyText = String(data: data, encoding: .utf8) ?? ""
            throw TranscriptionError.httpError(httpResponse.statusCode, bodyText)
        }

        let decoded: TranscriptionJSONResponse
        do {
            decoded = try JSONDecoder().decode(TranscriptionJSONResponse.self, from: data)
        } catch {
            throw TranscriptionError.invalidResponse
        }

        let text = decoded.text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            throw TranscriptionError.emptyTranscription
        }
        return text
    }

    public static func buildMultipartBody(
        boundary: String,
        audioData: Data,
        filename: String,
        model: String,
        language: String
    ) -> Data {
        var body = Data()
        let lineBreak = "\r\n"

        func appendField(name: String, value: String) {
            body.append(contentsOf: "--\(boundary)\(lineBreak)".utf8)
            body.append(contentsOf: "Content-Disposition: form-data; name=\"\(name)\"\(lineBreak)\(lineBreak)".utf8)
            body.append(contentsOf: "\(value)\(lineBreak)".utf8)
        }

        appendField(name: "model", value: model)
        appendField(name: "response_format", value: "json")
        if !language.isEmpty {
            appendField(name: "language", value: language)
        }

        body.append(contentsOf: "--\(boundary)\(lineBreak)".utf8)
        body.append(contentsOf: "Content-Disposition: form-data; name=\"file\"; filename=\"\(filename)\"\(lineBreak)".utf8)
        body.append(contentsOf: "Content-Type: audio/wav\(lineBreak)\(lineBreak)".utf8)
        body.append(audioData)
        body.append(contentsOf: lineBreak.utf8)

        body.append(contentsOf: "--\(boundary)--\(lineBreak)".utf8)
        return body
    }

    public static func resolveAPIKey(configuredKey: String, targetURL: URL) -> String? {
        let trimmed = configuredKey.trimmingCharacters(in: .whitespacesAndNewlines)
        if !trimmed.isEmpty {
            return trimmed
        }
        guard let host = targetURL.host?.lowercased(),
              host == "127.0.0.1" || host == "localhost" || host == "::1" else {
            return nil
        }
        return readLocalOMLXAPIKey()
    }

    private static func readLocalOMLXAPIKey() -> String? {
        let settingsURL = FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent(".omlx/settings.json")
        guard let data = try? Data(contentsOf: settingsURL),
              let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let auth = json["auth"] as? [String: Any],
              let key = auth["api_key"] as? String else {
            return nil
        }
        let trimmed = key.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }
}
