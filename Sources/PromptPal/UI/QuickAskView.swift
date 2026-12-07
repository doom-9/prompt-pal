import PromptPalCore
import SwiftUI

@MainActor
final class QuickAskViewModel: ObservableObject {
    @Published var messages: [ChatMessage] = []
    @Published var inputText: String = ""
    @Published private(set) var isGenerating: Bool = false
    @Published var errorMessage: String?
    @Published var config: QuickAskConfig
    @Published private(set) var focusToken: Int = 0

    private let chatService = OMLXChatService()
    private var activeTask: Task<Void, Never>?

    init(config: QuickAskConfig = .load()) {
        self.config = config
    }

    func reloadConfig(_ newConfig: QuickAskConfig) {
        self.config = newConfig
    }

    func sendCurrentInput() {
        let trimmed = inputText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        inputText = ""
        send(trimmed)
    }

    func send(_ text: String) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }

        stopGenerating()
        errorMessage = nil

        let userMessage = ChatMessage(role: .user, content: trimmed)
        let historyForRequest = messages + [userMessage]
        let assistantID = UUID()
        let assistantPlaceholder = ChatMessage(
            id: assistantID,
            role: .assistant,
            content: "",
            reasoning: "",
            isStreaming: true
        )

        messages.append(userMessage)
        messages.append(assistantPlaceholder)
        isGenerating = true

        let currentConfig = config
        activeTask = Task { [weak self] in
            guard let self else { return }
            do {
                let stream = self.chatService.streamChat(
                    messages: historyForRequest,
                    config: currentConfig
                )
                for try await delta in stream {
                    guard !Task.isCancelled else { break }
                    self.appendDelta(delta, to: assistantID)
                }
                self.finishAssistantMessage(id: assistantID)
            } catch is CancellationError {
                self.finishAssistantMessage(id: assistantID)
            } catch {
                self.finishAssistantMessage(id: assistantID)
                self.errorMessage = error.localizedDescription
                self.removeEmptyAssistantMessage(id: assistantID)
            }
            self.isGenerating = false
            self.activeTask = nil
        }
    }

    func stopGenerating() {
        activeTask?.cancel()
        activeTask = nil
        if isGenerating {
            isGenerating = false
            for idx in messages.indices where messages[idx].isStreaming {
                messages[idx].isStreaming = false
            }
        }
    }

    func resetSession() {
        stopGenerating()
        messages.removeAll()
        inputText = ""
        errorMessage = nil
        focusToken &+= 1
    }

    private func appendDelta(_ delta: ChatStreamDelta, to id: UUID) {
        guard let index = messages.firstIndex(where: { $0.id == id }) else { return }
        if let reasoning = delta.reasoning {
            messages[index].reasoning += reasoning
        }
        if let content = delta.content {
            messages[index].content += content
        }
    }

    private func finishAssistantMessage(id: UUID) {
        guard let index = messages.firstIndex(where: { $0.id == id }) else { return }
        messages[index].isStreaming = false
    }

    private func removeEmptyAssistantMessage(id: UUID) {
        guard let index = messages.firstIndex(where: { $0.id == id }) else { return }
        let msg = messages[index]
        if msg.content.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty &&
            msg.reasoning.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            messages.remove(at: index)
        }
    }
}

struct QuickAskView: View {
    @ObservedObject var viewModel: QuickAskViewModel
    @ObservedObject var voiceInputController: VoiceInputController
    let onClose: () -> Void
    let onOpenSettings: () -> Void

    @FocusState private var isInputFocused: Bool

    var body: some View {
        VStack(spacing: 0) {
            headerBar
            Divider().opacity(0.4)
            contentArea
            if let errorMessage = viewModel.errorMessage {
                errorBanner(errorMessage)
            }
            Divider().opacity(0.4)
            inputArea
        }
        .frame(width: 640, height: 480)
        .onAppear {
            DispatchQueue.main.async {
                isInputFocused = true
            }
        }
        .onChange(of: viewModel.focusToken) { _, _ in
            DispatchQueue.main.async {
                isInputFocused = true
            }
        }
    }

    private var headerBar: some View {
        HStack(spacing: 8) {
            Image(systemName: "sparkles")
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(Color.accentColor)

            Text("速问")
                .font(.system(size: 14, weight: .semibold))

            Text(shortModelName(viewModel.config.model))
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(.secondary)
                .padding(.horizontal, 7)
                .padding(.vertical, 2)
                .background(Color.primary.opacity(0.07))
                .clipShape(Capsule())
                .lineLimit(1)

            Spacer()

            if !viewModel.messages.isEmpty {
                Button {
                    viewModel.resetSession()
                } label: {
                    Label("新对话", systemImage: "arrow.counterclockwise")
                        .font(.system(size: 11, weight: .medium))
                }
                .buttonStyle(.plain)
                .foregroundStyle(.secondary)
                .help("清空当前对话 (⌘K)")
            }

            Button {
                onOpenSettings()
            } label: {
                Image(systemName: "gearshape")
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
            }
            .buttonStyle(.plain)
            .help("偏好设置 (⌘,)")

            Button {
                onClose()
            } label: {
                Image(systemName: "xmark.circle.fill")
                    .font(.system(size: 14))
                    .foregroundStyle(.secondary)
            }
            .buttonStyle(.plain)
            .help("关闭并清空 (Esc)")
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 11)
    }

    private var contentArea: some View {
        Group {
            if viewModel.messages.isEmpty {
                emptyStateView
            } else {
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 12) {
                            ForEach(viewModel.messages) { message in
                                MessageRow(message: message)
                                    .id(message.id)
                            }
                            Color.clear
                                .frame(height: 1)
                                .id("bottom-anchor")
                        }
                        .padding(16)
                    }
                    .onChange(of: viewModel.messages.count) { _, _ in
                        scrollToBottom(proxy)
                    }
                    .onChange(of: viewModel.messages.last?.content) { _, _ in
                        scrollToBottom(proxy)
                    }
                    .onChange(of: viewModel.messages.last?.reasoning) { _, _ in
                        scrollToBottom(proxy)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var emptyStateView: some View {
        VStack(spacing: 12) {
            ZStack {
                Circle()
                    .fill(Color.accentColor.opacity(0.14))
                    .frame(width: 52, height: 52)
                Image(systemName: "waveform")
                    .font(.system(size: 22, weight: .medium))
                    .foregroundStyle(Color.accentColor)
            }

            Text("按住 ⌥ 说话，松开自动发送")
                .font(.system(size: 15, weight: .semibold))

            Text("也可以直接在下方输入文字 · 窗口开着时支持连续追问 · Esc 关闭即清空")
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 36)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func errorBanner(_ message: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(.orange)
            Text(message)
                .font(.system(size: 12))
                .lineLimit(2)
            Spacer()
            Button {
                viewModel.errorMessage = nil
            } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(.secondary)
            }
            .buttonStyle(.plain)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(Color.orange.opacity(0.14))
    }

    private var inputArea: some View {
        VStack(spacing: 6) {
            inlineVoiceStatus

            HStack(spacing: 10) {
                TextField("按住 ⌥ 说话，或直接输入问题…", text: $viewModel.inputText)
                    .textFieldStyle(.plain)
                    .font(.system(size: 14))
                    .focused($isInputFocused)
                    .onSubmit {
                        viewModel.sendCurrentInput()
                    }

                if viewModel.isGenerating {
                    Button {
                        viewModel.stopGenerating()
                    } label: {
                        Image(systemName: "stop.circle.fill")
                            .font(.system(size: 20))
                            .foregroundStyle(.red.opacity(0.85))
                    }
                    .buttonStyle(.plain)
                    .help("停止生成")
                } else {
                    Button {
                        viewModel.sendCurrentInput()
                    } label: {
                        Image(systemName: "arrow.up.circle.fill")
                            .font(.system(size: 20))
                            .foregroundStyle(
                                viewModel.inputText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                    ? Color.secondary.opacity(0.4)
                                    : Color.accentColor
                            )
                    }
                    .buttonStyle(.plain)
                    .disabled(viewModel.inputText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    .help("发送 (Enter)")
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .background(Color.primary.opacity(0.06))
            .clipShape(RoundedRectangle(cornerRadius: 10))
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
    }

    @ViewBuilder
    private var inlineVoiceStatus: some View {
        switch voiceInputController.voiceState {
        case .hidden:
            EmptyView()
        case .recording(let level):
            HStack(spacing: 8) {
                Circle()
                    .fill(Color.red)
                    .frame(width: 8, height: 8)
                Text("正在录音… 松开 ⌥ 发送给模型")
                    .font(.system(size: 12, weight: .medium))
                Spacer()
                QuickAskLevelBars(level: level)
                    .frame(width: 28, height: 12)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(Color.red.opacity(0.12))
            .clipShape(RoundedRectangle(cornerRadius: 8))
        case .transcribing:
            HStack(spacing: 8) {
                ProgressView()
                    .controlSize(.small)
                Text("正在识别语音…")
                    .font(.system(size: 12, weight: .medium))
                Spacer()
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(Color.accentColor.opacity(0.12))
            .clipShape(RoundedRectangle(cornerRadius: 8))
        case .error(let message):
            HStack(spacing: 8) {
                Image(systemName: "exclamationmark.triangle.fill")
                    .foregroundStyle(.orange)
                    .font(.system(size: 11))
                Text(message)
                    .font(.system(size: 11, weight: .medium))
                    .lineLimit(1)
                Spacer()
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(Color.orange.opacity(0.14))
            .clipShape(RoundedRectangle(cornerRadius: 8))
        }
    }

    private func scrollToBottom(_ proxy: ScrollViewProxy) {
        withAnimation(.easeOut(duration: 0.12)) {
            proxy.scrollTo("bottom-anchor", anchor: .bottom)
        }
    }

    private func shortModelName(_ name: String) -> String {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? "未配置模型" : trimmed
    }
}

private struct MessageRow: View {
    let message: ChatMessage
    @State private var showReasoning: Bool = false
    @State private var copied: Bool = false

    var body: some View {
        switch message.role {
        case .user:
            HStack {
                Spacer(minLength: 80)
                Text(message.content)
                    .font(.system(size: 13.5))
                    .textSelection(.enabled)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 8)
                    .background(Color.accentColor.opacity(0.18))
                    .clipShape(RoundedRectangle(cornerRadius: 10))
            }

        case .assistant:
            VStack(alignment: .leading, spacing: 6) {
                if !message.reasoning.isEmpty {
                    DisclosureGroup(isExpanded: $showReasoning) {
                        Text(message.reasoning.trimmingCharacters(in: .whitespacesAndNewlines))
                            .font(.system(size: 12))
                            .foregroundStyle(.secondary)
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.top, 4)
                    } label: {
                        HStack(spacing: 6) {
                            if message.isStreaming && message.content.isEmpty {
                                ProgressView()
                                    .controlSize(.mini)
                                Text("正在思考…")
                                    .font(.system(size: 11.5, weight: .medium))
                                    .foregroundStyle(.secondary)
                            } else {
                                Image(systemName: "brain")
                                    .font(.system(size: 11))
                                    .foregroundStyle(.secondary)
                                Text("思考过程")
                                    .font(.system(size: 11.5, weight: .medium))
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(Color.primary.opacity(0.04))
                    .clipShape(RoundedRectangle(cornerRadius: 8))
                }

                if message.content.isEmpty && message.isStreaming && message.reasoning.isEmpty {
                    HStack(spacing: 6) {
                        ProgressView()
                            .controlSize(.small)
                        Text("正在等待模型回复…")
                            .font(.system(size: 12.5))
                            .foregroundStyle(.secondary)
                    }
                } else if !message.content.isEmpty {
                    markdownText(message.content)
                        .font(.system(size: 13.5))
                        .lineSpacing(3)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }

                if !message.isStreaming && !message.content.isEmpty {
                    HStack {
                        Spacer()
                        Button {
                            ClipboardService.copy(message.content)
                            copied = true
                            Task {
                                try? await Task.sleep(for: .seconds(1.5))
                                copied = false
                            }
                        } label: {
                            Label(copied ? "已复制" : "复制", systemImage: copied ? "checkmark" : "doc.on.doc")
                                .font(.system(size: 11))
                                .foregroundStyle(.secondary)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            .padding(12)
            .background(Color.primary.opacity(0.06))
            .clipShape(RoundedRectangle(cornerRadius: 10))

        case .system:
            EmptyView()
        }
    }

    private func markdownText(_ text: String) -> Text {
        if let attributed = try? AttributedString(
            markdown: text,
            options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        ) {
            return Text(attributed)
        }
        return Text(text)
    }
}

private struct QuickAskLevelBars: View {
    let level: Float

    var body: some View {
        HStack(spacing: 3) {
            ForEach(0..<4, id: \.self) { index in
                let weights: [Float] = [0.55, 1.0, 0.85, 0.65]
                let clamped = CGFloat(min(1.0, max(0.18, level * weights[index])))
                Capsule()
                    .fill(Color.red.opacity(0.85))
                    .frame(width: 3, height: max(3, 12 * clamped))
            }
        }
        .animation(.easeOut(duration: 0.08), value: level)
    }
}
