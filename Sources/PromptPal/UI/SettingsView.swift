import AVFoundation
import PromptPalCore
import ServiceManagement
import SwiftUI

struct SettingsView: View {
    let hotKeyManager: HotKeyManager
    let quickAskHotKeyManager: HotKeyManager
    @ObservedObject var voiceInputController: VoiceInputController
    let onQuickAskConfigChanged: (QuickAskConfig) -> Void

    @State private var currentHotKey: HotKeyConfig = HotKeyConfig.load()
    @State private var hotKeyError: String?
    @State private var quickAskHotKey: HotKeyConfig = QuickAskConfig.load().hotKey
    @State private var quickAskHotKeyError: String?
    @State private var quickAskBaseURL: String = QuickAskConfig.default.baseURL
    @State private var quickAskAPIKey: String = QuickAskConfig.default.apiKey
    @State private var quickAskModel: String = QuickAskConfig.default.model
    @State private var quickAskSystemPrompt: String = QuickAskConfig.default.systemPrompt

    @State private var launchAtLogin: Bool = SMAppService.mainApp.status == .enabled
    @State private var launchError: String?

    @State private var voiceEnabled: Bool = true
    @State private var omlxBaseURL: String = VoiceInputConfig.default.baseURL
    @State private var omlxAPIKey: String = VoiceInputConfig.default.apiKey
    @State private var omlxModel: String = VoiceInputConfig.default.model
    @State private var voiceLanguage: String = VoiceInputConfig.default.language
    @State private var holdDelayMs: Double = Double(VoiceInputConfig.default.holdDelayMs)
    @State private var restoreClipboard: Bool = VoiceInputConfig.default.restoreClipboard
    @State private var pauseMediaDuringRecording: Bool = VoiceInputConfig.default.pauseMediaDuringRecording

    var body: some View {
        Form {
            Section("全局快捷键") {
                HStack {
                    Text("呼出快速选择面板")
                    Spacer()
                    HotKeyRecorderView(config: currentHotKey) { newConfig in
                        applyHotKey(newConfig)
                    }
                    Button("恢复默认") {
                        applyHotKey(.defaultHotKey)
                    }
                    .disabled(currentHotKey == .defaultHotKey)
                }

                if let hotKeyError {
                    Text(hotKeyError)
                        .font(.caption)
                        .foregroundStyle(.red)
                }

                HStack {
                    Text("呼出本地大模型速问浮窗")
                    Spacer()
                    HotKeyRecorderView(config: quickAskHotKey) { newConfig in
                        applyQuickAskHotKey(newConfig)
                    }
                    Button("恢复默认") {
                        applyQuickAskHotKey(.defaultQuickAskHotKey)
                    }
                    .disabled(quickAskHotKey == .defaultQuickAskHotKey)
                }

                if let quickAskHotKeyError {
                    Text(quickAskHotKeyError)
                        .font(.caption)
                        .foregroundStyle(.red)
                }
            }

            Section("本地大模型速问（唤出浮窗后按住 ⌥ 说话，松开自动发送）") {
                TextField("模型服务地址", text: $quickAskBaseURL)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit { saveQuickAskConfig() }
                    .onChange(of: quickAskBaseURL) { _, _ in saveQuickAskConfig() }

                SecureField("API Key（留空自动读取本机 ~/.omlx/settings.json）", text: $quickAskAPIKey)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit { saveQuickAskConfig() }
                    .onChange(of: quickAskAPIKey) { _, _ in saveQuickAskConfig() }

                TextField("对话模型", text: $quickAskModel)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit { saveQuickAskConfig() }
                    .onChange(of: quickAskModel) { _, _ in saveQuickAskConfig() }

                TextField("系统提示词", text: $quickAskSystemPrompt)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit { saveQuickAskConfig() }
                    .onChange(of: quickAskSystemPrompt) { _, _ in saveQuickAskConfig() }
            }

            Section("语音输入（按住 ⌥ 录音，松开自动上屏）") {
                Toggle("启用按住 Option 语音输入", isOn: $voiceEnabled)
                    .onChange(of: voiceEnabled) { _, _ in saveVoiceConfig() }

                TextField("oMLX 服务地址", text: $omlxBaseURL)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit { saveVoiceConfig() }
                    .onChange(of: omlxBaseURL) { _, _ in saveVoiceConfig() }

                SecureField("API Key（留空自动读取本机 ~/.omlx/settings.json）", text: $omlxAPIKey)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit { saveVoiceConfig() }
                    .onChange(of: omlxAPIKey) { _, _ in saveVoiceConfig() }

                TextField("识别模型", text: $omlxModel)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit { saveVoiceConfig() }
                    .onChange(of: omlxModel) { _, _ in saveVoiceConfig() }

                Picker("识别语言", selection: $voiceLanguage) {
                    Text("自动检测").tag("")
                    Text("中文 (zh)").tag("zh")
                    Text("英文 (en)").tag("en")
                    Text("粤语 (yue)").tag("yue")
                    Text("日文 (ja)").tag("ja")
                }
                .onChange(of: voiceLanguage) { _, _ in saveVoiceConfig() }

                HStack {
                    Text("长按触发延迟（防 ⌥+Space 误触）")
                    Spacer()
                    Slider(value: $holdDelayMs, in: 150...500, step: 25)
                        .frame(width: 150)
                        .onChange(of: holdDelayMs) { _, _ in saveVoiceConfig() }
                    Text("\(Int(holdDelayMs)) ms")
                        .monospacedDigit()
                        .frame(width: 54, alignment: .trailing)
                }

                Toggle("粘贴后恢复原剪贴板内容", isOn: $restoreClipboard)
                    .onChange(of: restoreClipboard) { _, _ in saveVoiceConfig() }

                Toggle("录音时自动暂停媒体播放", isOn: $pauseMediaDuringRecording)
                    .onChange(of: pauseMediaDuringRecording) { _, _ in saveVoiceConfig() }

                HStack {
                    Label(
                        voiceInputController.hasAccessibilityPermission
                            ? (voiceInputController.isMonitorActive ? "辅助功能与监听：运行中" : "辅助功能已授权，监听未启动（请尝试重启应用）")
                            : "辅助功能权限：未授权（监听 ⌥ 与自动粘贴需要）",
                        systemImage: (voiceInputController.hasAccessibilityPermission && voiceInputController.isMonitorActive)
                            ? "checkmark.circle.fill"
                            : "exclamationmark.triangle.fill"
                    )
                    .foregroundStyle((voiceInputController.hasAccessibilityPermission && voiceInputController.isMonitorActive) ? .green : .orange)
                    .font(.caption)
                    Spacer()
                    if !voiceInputController.hasAccessibilityPermission {
                        Button("请求权限") {
                            voiceInputController.requestAccessibilityPermission()
                        }
                        .font(.caption)
                    } else if !voiceInputController.isMonitorActive {
                        Button("重试启动") {
                            voiceInputController.start()
                        }
                        .font(.caption)
                    }
                }

                HStack {
                    Label(
                        voiceInputController.microphoneStatus == .authorized ? "麦克风权限：已授权" : "麦克风权限：未授权",
                        systemImage: voiceInputController.microphoneStatus == .authorized ? "checkmark.circle.fill" : "exclamationmark.triangle.fill"
                    )
                    .foregroundStyle(voiceInputController.microphoneStatus == .authorized ? .green : .orange)
                    .font(.caption)
                    Spacer()
                    if voiceInputController.microphoneStatus != .authorized {
                        Button("请求权限") {
                            voiceInputController.requestMicrophonePermission()
                        }
                        .font(.caption)
                    }
                }
            }

            Section("启动") {
                Toggle("开机自动启动", isOn: Binding(
                    get: { launchAtLogin },
                    set: { setLaunchAtLogin($0) }
                ))

                if let launchError {
                    Text(launchError)
                        .font(.caption)
                        .foregroundStyle(.red)
                }
            }

            Section("存储位置") {
                Text(PromptStore.defaultFileURL().path)
                    .font(.system(.caption, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .textSelection(.enabled)
            }
        }
        .formStyle(.grouped)
        .padding()
        .onAppear {
            loadVoiceConfig()
            loadQuickAskConfig()
            voiceInputController.refreshPermissions()
        }
    }

    private func loadQuickAskConfig() {
        let cfg = QuickAskConfig.load()
        quickAskHotKey = cfg.hotKey
        quickAskBaseURL = cfg.baseURL
        quickAskAPIKey = cfg.apiKey
        quickAskModel = cfg.model
        quickAskSystemPrompt = cfg.systemPrompt
    }

    private func saveQuickAskConfig() {
        let updated = QuickAskConfig(
            hotKey: quickAskHotKey,
            baseURL: quickAskBaseURL,
            apiKey: quickAskAPIKey,
            model: quickAskModel,
            systemPrompt: quickAskSystemPrompt
        )
        updated.save()
        onQuickAskConfigChanged(updated)
    }

    private func applyQuickAskHotKey(_ newConfig: HotKeyConfig) {
        if newConfig == currentHotKey {
            quickAskHotKeyError = "不能与快速选择面板快捷键相同"
            return
        }
        switch quickAskHotKeyManager.register(newConfig) {
        case .success:
            quickAskHotKey = newConfig
            quickAskHotKeyError = nil
            saveQuickAskConfig()
        case .failure(let error):
            quickAskHotKeyError = error.localizedDescription
            _ = quickAskHotKeyManager.register(quickAskHotKey)
        }
    }

    private func loadVoiceConfig() {
        let cfg = voiceInputController.config
        voiceEnabled = cfg.enabled
        omlxBaseURL = cfg.baseURL
        omlxAPIKey = cfg.apiKey
        omlxModel = cfg.model
        voiceLanguage = cfg.language
        holdDelayMs = Double(cfg.holdDelayMs)
        restoreClipboard = cfg.restoreClipboard
        pauseMediaDuringRecording = cfg.pauseMediaDuringRecording
    }

    private func saveVoiceConfig() {
        let updated = VoiceInputConfig(
            enabled: voiceEnabled,
            baseURL: omlxBaseURL,
            apiKey: omlxAPIKey,
            model: omlxModel,
            language: voiceLanguage,
            holdDelayMs: Int(holdDelayMs),
            restoreClipboard: restoreClipboard,
            pauseMediaDuringRecording: pauseMediaDuringRecording
        )
        voiceInputController.applyConfig(updated)
    }

    private func applyHotKey(_ newConfig: HotKeyConfig) {
        if newConfig == quickAskHotKey {
            hotKeyError = "不能与速问浮窗快捷键相同"
            return
        }
        switch hotKeyManager.register(newConfig) {
        case .success:
            newConfig.save()
            currentHotKey = newConfig
            hotKeyError = nil
        case .failure(let error):
            hotKeyError = error.localizedDescription
            _ = hotKeyManager.register(currentHotKey)
        }
    }

    private func setLaunchAtLogin(_ enabled: Bool) {
        do {
            if enabled {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
            launchAtLogin = SMAppService.mainApp.status == .enabled
            launchError = nil
        } catch {
            launchAtLogin = SMAppService.mainApp.status == .enabled
            launchError = "设置开机启动失败（打包为 .app 后生效）：\(error.localizedDescription)"
        }
    }
}
