import Carbon.HIToolbox
import Foundation
import XCTest
@testable import PromptPalCore

final class QuickAskTests: XCTestCase {
    func testDefaultQuickAskHotKeyIsOptionA() {
        let config = HotKeyConfig.defaultQuickAskHotKey
        XCTAssertEqual(config.keyCode, UInt32(kVK_ANSI_A))
        XCTAssertEqual(config.carbonModifiers, UInt32(optionKey))
        XCTAssertEqual(config.displayString, "⌥ A")
    }

    func testQuickAskConfigRoundTrip() {
        let suiteName = "PromptPalTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suiteName)!
        defer { defaults.removePersistentDomain(forName: suiteName) }

        let custom = QuickAskConfig(
            hotKey: HotKeyConfig(keyCode: UInt32(kVK_ANSI_Q), carbonModifiers: UInt32(optionKey | shiftKey)),
            baseURL: "http://127.0.0.1:9000",
            apiKey: "secret-key",
            model: "Qwen4-Custom",
            systemPrompt: "Be brief."
        )
        custom.save(to: defaults)

        let loaded = QuickAskConfig.load(from: defaults)
        XCTAssertEqual(loaded, custom)
    }

    func testBuildRequestIncludesSystemPromptAndMessages() throws {
        let config = QuickAskConfig(
            baseURL: "http://127.0.0.1:8000/",
            apiKey: "test-token",
            model: "Qwen4-35B-A3B-Uncensored-oQ4e-mtp",
            systemPrompt: "回答要简洁"
        )
        let messages = [
            ChatMessage(role: .user, content: "你好"),
            ChatMessage(role: .assistant, content: "你好，有什么可以帮你的？"),
            ChatMessage(role: .user, content: "Swift 是什么？")
        ]

        let request = try OMLXChatService.buildRequest(messages: messages, config: config)
        XCTAssertEqual(request.url?.absoluteString, "http://127.0.0.1:8000/v1/chat/completions")
        XCTAssertEqual(request.httpMethod, "POST")
        XCTAssertEqual(request.value(forHTTPHeaderField: "Authorization"), "Bearer test-token")
        XCTAssertEqual(request.value(forHTTPHeaderField: "Content-Type"), "application/json")

        let bodyData = try XCTUnwrap(request.httpBody)
        let json = try XCTUnwrap(try JSONSerialization.jsonObject(with: bodyData) as? [String: Any])
        XCTAssertEqual(json["model"] as? String, "Qwen4-35B-A3B-Uncensored-oQ4e-mtp")
        XCTAssertEqual(json["stream"] as? Bool, true)

        let payloadMessages = try XCTUnwrap(json["messages"] as? [[String: String]])
        XCTAssertEqual(payloadMessages.count, 4)
        XCTAssertEqual(payloadMessages[0]["role"], "system")
        XCTAssertEqual(payloadMessages[0]["content"], "回答要简洁")
        XCTAssertEqual(payloadMessages[3]["role"], "user")
        XCTAssertEqual(payloadMessages[3]["content"], "Swift 是什么？")
    }

    func testBuildRequestRejectsEmptyURL() {
        let config = QuickAskConfig(baseURL: "   ")
        XCTAssertThrowsError(try OMLXChatService.buildRequest(messages: [], config: config))
    }

    func testParseSSELineHandlesContentReasoningAndDone() {
        XCTAssertEqual(OMLXChatService.parseSSELine(""), .ignore)
        XCTAssertEqual(OMLXChatService.parseSSELine(": keepalive"), .ignore)
        XCTAssertEqual(OMLXChatService.parseSSELine("data: [DONE]"), .done)

        let reasoningLine = #"data: {"choices":[{"index":0,"delta":{"reasoning_content":"Thinking..."}}]}"#
        XCTAssertEqual(
            OMLXChatService.parseSSELine(reasoningLine),
            .delta(ChatStreamDelta(content: nil, reasoning: "Thinking...", finishReason: nil))
        )

        let contentLine = #"data: {"choices":[{"index":0,"delta":{"content":"答案是 2"}}]}"#
        XCTAssertEqual(
            OMLXChatService.parseSSELine(contentLine),
            .delta(ChatStreamDelta(content: "答案是 2", reasoning: nil, finishReason: nil))
        )

        let roleOnlyLine = #"data: {"choices":[{"index":0,"delta":{"role":"assistant","content":""},"finish_reason":null}]}"#
        XCTAssertEqual(OMLXChatService.parseSSELine(roleOnlyLine), .ignore)

        let finishLine = #"data: {"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}"#
        XCTAssertEqual(
            OMLXChatService.parseSSELine(finishLine),
            .delta(ChatStreamDelta(content: nil, reasoning: nil, finishReason: "stop"))
        )
    }
}
