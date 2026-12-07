# 录音时自动暂停并恢复媒体播放 — 设计说明

## 意图与原因

按住 Option 进行语音输入时，后台正在播放的音乐或视频（如 QQ 音乐、Apple Music、浏览器音视频等）会被麦克风录入并一并转写成文字。希望在开始录音时自动暂停正在播放的媒体，松开 Option 结束录音（或取消/出错）后自动恢复播放。

## 目标、非目标与反目标

- **目标**
  - 录音开始时自动暂停本机所有正在播放的媒体（不限于 QQ 音乐）。
  - 松开 Option 结束录音（包括录音过短、取消、录音启动失败、关闭语音输入）时立即恢复播放，不等待转写完成。
  - 在设置页提供开关（默认开启），并持久化到 `VoiceInputConfig`。
- **非目标**
  - 按应用白名单/黑名单单独控制（如仅限 QQ 音乐）。
  - 对不响应系统媒体键的软件做系统输出静音兜底。
  - 使用 AppleScript 控制特定播放器。
- **反目标**
  - 本来没有播放媒体时，在松开 Option 后误触发开始播放。
  - 录音取消、过短或出错后忘记恢复播放。
  - 触发额外的 macOS“自动化 / AppleScript”权限弹窗。

## 约束条件

- 目标平台为 macOS 14+（`Package.swift`），当前本机运行 macOS 27.2.1。
- QQ 音乐（`com.tencent.QQMusicMac`）无 AppleScript 字典（`sdef` 不可用）。
- 新版 macOS（15.4+）限制第三方进程读取 `MediaRemote` 的 Now Playing 播放状态，不能依赖私有接口判断“当前是否在播”。

## 方案对比与选型

1. **方案 A：CoreAudio 检测出声 + 系统媒体暂停/恢复（已选）**
   - 用 macOS 14.2+ 公开的 CoreAudio 进程音频 API 检测是否有其他进程正在输出声音；有则发送系统媒体暂停命令，松开后仅对“本次确实暂停过”的情况发送恢复命令。
   - **优点**：真正暂停并从原位置续播；覆盖所有接入系统媒体控制的播放器与浏览器；无额外权限弹窗；不会误触发播放。
   - **取舍**：极少数不响应系统媒体控制的冷门应用无法暂停。
2. **方案 B：CoreAudio 静音系统默认输出设备**
   - 对所有发声软件有效，但只是静音而非暂停，歌曲/视频进度会继续流失，不符合“暂停并续播”预期。
3. **方案 C：混合方案（媒体暂停 + 超时兜底静音）**
   - 兼顾非标准音源，但状态机更复杂且引入探测延迟，当前阶段无需过度设计。

## 设计细节

### 1. 配置项（`VoiceInputConfig`）
- 新增 `public var pauseMediaDuringRecording: Bool = true`。
- `init(from decoder:)` 使用 `decodeIfPresent(..., forKey: .pauseMediaDuringRecording) ?? true`，兼容已有本地配置。

### 2. 媒体播放控制服务（`Sources/PromptPalCore/Services/MediaPlaybackController.swift`）
- 拆分为可注入依赖，便于单元测试：
  - `AudioOutputDetecting`：默认实现通过 CoreAudio `kAudioHardwarePropertyProcessObjectList` 遍历音频进程，检查 `kAudioProcessPropertyIsRunningOutput != 0` 且 `kAudioProcessPropertyPID != getpid()`（排除 PromptPal 自身）。在 macOS 14.2 以下优雅降级返回 `false`。
  - `MediaCommandSending`：默认实现优先通过 `dlopen` 加载 `MediaRemote.framework` 调用 `MRMediaRemoteSendCommand`（`kMRPause = 1`、`kMRPlay = 0`）；若符号不可用或返回失败，则回退到发送系统媒体键 `NX_KEYTYPE_PLAY`（keyDown + keyUp）。
- `MediaPlaybackController` 维护 `didPauseMedia: Bool`：
  - `pauseIfPlaying()`：若 `!didPauseMedia` 且 `detector.isOtherProcessOutputtingAudio()` 为真，发送暂停命令；成功则置 `didPauseMedia = true`。
  - `resumeIfPaused()`：仅当 `didPauseMedia == true` 时重置为 `false` 并发送播放命令。

### 3. 录音生命周期集成（`VoiceInputController`）
- `handleStartRecording()`：在权限校验通过后、启动 `recorder.startRecording()` 之前，若 `config.pauseMediaDuringRecording` 为真，调用 `mediaController.pauseIfPlaying()`。若 `recorder.startRecording()` 抛错，立即调用 `mediaController.resumeIfPaused()`。
- `handleStopRecording()`：在调用 `recorder.stopRecording()` 后立即调用 `mediaController.resumeIfPaused()`（包括 `recordingTooShort` 和其他错误分支），松开 Option 即刻续播，无需等待转写请求完成。
- `handleCancelRecording()` 和 `stop()`：调用 `mediaController.resumeIfPaused()`，确保任何退出路径都不遗漏恢复。

### 4. 设置界面（`SettingsView`）
- 在“语音输入”分组新增开关：`Toggle("录音时自动暂停媒体播放", isOn: $pauseMediaDuringRecording)`，联动 `VoiceInputConfig` 读写。

## 留给实现阶段决定的细节

- Swift 6 并发标注（`@MainActor` / `Sendable`）的具体写法。
- `MediaPlaybackController` 与 `VoiceInputConfig` 的单元测试用例组织方式。
