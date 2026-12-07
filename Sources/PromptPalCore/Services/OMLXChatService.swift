import Foundation

public enum ChatRole: String, Codable, Equatable, Sendable {
    case system
    case user
    case assistant
}

public struct ChatMessage: Identifiable, Codable, Equatable, Sendable {
    public let id: UUID
    public let role: ChatRole
    public var content: String
    public var reasoning: String
    public var isStreaming: Bool

    public init(
        id: UUID = UUID(),
        role: ChatRole,
        content: String,
        reasoning: String = "",
        isStreaming: Bool = false
    ) {
        self.id = id
        self.role = role
        self.content = content
        self.reasoning = reasoning
        self.isStreaming = isStreaming
    }
}

public struct ChatStreamDelta: Equatable, Sendable {
    public let content: String?
    public let reasoning: String?
    public let finishReason: String?

    public init(content: String? = nil, reasoning: String? = nil, finishReason: String? = nil) {
        self.content = content
        self.reasoning = reasoning
        self.finishReason = finishReason
    }
}

public enum SSEParseResult: Equatable, Sendable {
    case ignore
    case done
    case delta(ChatStreamDelta)
}

public enum OMLXChatError: Error, LocalizedError, Equatable {
    case invalidURL(String)
    case serverUnreachable(String)
    case httpError(Int, String)
    case invalidResponse

    public var errorDescription: String? {
        switch self {
        case .invalidURL(let raw):
            return "模型服务地址无效：\(raw)"
        case .serverUnreachable(let detail):
            return "无法连接本地模型服务，请确认 oMLX 已启动（\(detail)）"
        case .httpError(let code, let body):
            let trimmed = body.trimmingCharacters(in: .whitespacesAndNewlines)
            if trimmed.isEmpty {
                return "模型请求失败（HTTP \(code)）"
            }
            return "模型请求失败（HTTP \(code)）：\(trimmed.prefix(160))"
        case .invalidResponse:
            return "模型服务返回了无法解析的响应"
        }
    }
}

private struct ChatCompletionRequest: Encodable {
    struct PayloadMessage: Encodable {
        let role: String
        let content: String
    }

    let model: String
    let messages: [PayloadMessage]
    let stream: Bool
}

private struct ChatCompletionChunk: Decodable {
    struct Choice: Decodable {
        struct Delta: Decodable {
            let content: String?
            let reasoning_content: String?
        }

        let delta: Delta?
        let finish_reason: String?
    }

    let choices: [Choice]?
}

public final class OMLXChatService: Sendable {
    private let session: URLSession

    public init(timeoutInterval: TimeInterval = 120) {
        let config = URLSessionConfiguration.default
        config.timeoutIntervalForRequest = timeoutInterval
        config.timeoutIntervalForResource = timeoutInterval
        self.session = URLSession(configuration: config)
    }

    public func streamChat(
        messages: [ChatMessage],
        config: QuickAskConfig
    ) -> AsyncThrowingStream<ChatStreamDelta, Error> {
        AsyncThrowingStream { continuation in
            let task = Task {
                do {
                    let request = try Self.buildRequest(messages: messages, config: config)
                    let bytes: URLSession.AsyncBytes
                    let response: URLResponse
                    do {
                        (bytes, response) = try await session.bytes(for: request)
                    } catch is CancellationError {
                        continuation.finish()
                        return
                    } catch {
                        throw OMLXChatError.serverUnreachable(error.localizedDescription)
                    }

                    guard let httpResponse = response as? HTTPURLResponse else {
                        throw OMLXChatError.invalidResponse
                    }

                    guard (200..<300).contains(httpResponse.statusCode) else {
                        var errorBody = ""
                        for try await line in bytes.lines {
                            errorBody += line
                            if errorBody.count >= 300 { break }
                        }
                        throw OMLXChatError.httpError(httpResponse.statusCode, errorBody)
                    }

                    for try await line in bytes.lines {
                        if Task.isCancelled { break }
                        switch Self.parseSSELine(line) {
                        case .ignore:
                            continue
                        case .done:
                            continuation.finish()
                            return
                        case .delta(let delta):
                            continuation.yield(delta)
                        }
                    }

                    continuation.finish()
                } catch is CancellationError {
                    continuation.finish()
                } catch {
                    continuation.finish(throwing: error)
                }
            }

            continuation.onTermination = { _ in
                task.cancel()
            }
        }
    }

    public static func buildRequest(
        messages: [ChatMessage],
        config: QuickAskConfig
    ) throws -> URLRequest {
        let trimmedBase = config.baseURL
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        guard !trimmedBase.isEmpty,
              let url = URL(string: "\(trimmedBase)/v1/chat/completions") else {
            throw OMLXChatError.invalidURL(config.baseURL)
        }

        var payloadMessages: [ChatCompletionRequest.PayloadMessage] = []
        let trimmedSystem = config.systemPrompt.trimmingCharacters(in: .whitespacesAndNewlines)
        if !trimmedSystem.isEmpty {
            payloadMessages.append(.init(role: ChatRole.system.rawValue, content: trimmedSystem))
        }
        for message in messages {
            let text = message.content.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { continue }
            payloadMessages.append(.init(role: message.role.rawValue, content: message.content))
        }

        let payload = ChatCompletionRequest(
            model: config.model.trimmingCharacters(in: .whitespacesAndNewlines),
            messages: payloadMessages,
            stream: true
        )

        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.setValue("text/event-stream", forHTTPHeaderField: "Accept")
        if let resolvedKey = OMLXTranscriptionService.resolveAPIKey(
            configuredKey: config.apiKey,
            targetURL: url
        ) {
            request.setValue("Bearer \(resolvedKey)", forHTTPHeaderField: "Authorization")
        }
        request.httpBody = try JSONEncoder().encode(payload)
        return request
    }

    public static func parseSSELine(_ rawLine: String) -> SSEParseResult {
        let line = rawLine.trimmingCharacters(in: .whitespacesAndNewlines)
        guard line.hasPrefix("data:") else {
            return .ignore
        }
        let payload = String(line.dropFirst(5)).trimmingCharacters(in: .whitespaces)
        if payload.isEmpty {
            return .ignore
        }
        if payload == "[DONE]" {
            return .done
        }

        guard let data = payload.data(using: .utf8),
              let chunk = try? JSONDecoder().decode(ChatCompletionChunk.self, from: data),
              let choice = chunk.choices?.first else {
            return .ignore
        }

        let content = choice.delta?.content
        let reasoning = choice.delta?.reasoning_content
        let finishReason = choice.finish_reason

        let hasContent = content.map { !$0.isEmpty } ?? false
        let hasReasoning = reasoning.map { !$0.isEmpty } ?? false
        if !hasContent && !hasReasoning && finishReason == nil {
            return .ignore
        }

        return .delta(ChatStreamDelta(
            content: hasContent ? content : nil,
            reasoning: hasReasoning ? reasoning : nil,
            finishReason: finishReason
        ))
    }
}
