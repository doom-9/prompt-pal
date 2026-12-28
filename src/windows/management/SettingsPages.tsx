import { keymap, Scroll, signal, Text, View } from "nsh";
import { Input, ShortcutInput, Slider } from "nsh/base";
import { Application } from "nsh/desktop";
import { Prompts, type QuickAskSettings, Settings, type ShortcutAction, Voice, type VoiceSettings } from "promptpal-native";
import { changeShortcut } from "../../shortcuts";
import { accent } from "../../ui/accent";
import { GREEN, ORANGE, RED } from "../../ui/colors";
import { Icon } from "../../ui/Icon";
import { Group, PushButton, Row, SelectRow, TextRow, ToggleRow } from "./form";
import { page } from "./navigation";
import { PAGES } from "./Sidebar";

const settings = await Settings.state();
const permissions = await Voice.permissions();
const times = await Voice.times();

const LOCAL_KEY = "留空则读取本机 oMLX 的设置";
/** `Select` has no empty value: this one lets the model find out. */
const ANY_LANGUAGE = "auto";
const LANGUAGES = [
  { value: ANY_LANGUAGE, title: "自动检测" },
  { value: "zh", title: "中文" },
  { value: "en", title: "英文" },
  { value: "yue", title: "粤语" },
  { value: "ja", title: "日文" },
];
const POLISH: { value: VoiceSettings["polish"]; title: string }[] = [
  { value: "off", title: "关闭" },
  { value: "light", title: "去口语" },
  { value: "formal", title: "正式" },
];

const setQuickAsk = (change: Partial<QuickAskSettings>) => Settings.setQuickAsk({ ...settings().quickAsk, ...change });
const setVoice = (change: Partial<VoiceSettings>) => Settings.setVoice({ ...settings().voice, ...change });

function General() {
  const launches = signal(false);
  const problem = signal("");
  const refresh = async () => launches.set(await Application.launchAtLogin());
  const change = async (enabled: boolean) => {
    problem.set("");
    try {
      await Application.setLaunchAtLogin(enabled);
      await refresh();
      if (enabled && !launches()) problem.set("请在系统设置的“通用 → 登录项与扩展”中允许 PromptPal。");
    } catch (error) {
      problem.set(`设置开机启动失败：${error instanceof Error ? error.message : error}`);
    }
  };
  void refresh();
  return (
    <>
      <Group title="启动">
        <ToggleRow testID="launch-at-login" label="开机自动启动" checked={launches()} onChange={change} isFirst />
      </Group>
      {problem() !== "" && (
        <Text class="px-3 text-xs" style={{ color: RED }}>
          {problem()}
        </Text>
      )}
      <Group title="Prompt 存储位置">
        <View class="flex-row items-center gap-3 py-3">
          <Text class="flex-1 select-text font-mono text-xs text-muted-foreground">{Prompts.file()}</Text>
          <PushButton testID="reveal" label="打开目录" onPress={() => Prompts.revealFile()} />
        </View>
      </Group>
    </>
  );
}

function ShortcutRow(props: { action: ShortcutAction; label: string; value: string; isFirst?: boolean }) {
  const initial = Settings.defaultShortcut(props.action);
  return (
    <Row label={props.label} isFirst={props.isFirst}>
      <ShortcutInput
        testID={`shortcut-${props.action}`}
        accessibilityLabel={props.label}
        value={props.value}
        onChange={({ value }) => changeShortcut(props.action, value)}
        class="min-w-24 rounded-lg border border-border bg-foreground/5 px-3 py-1 text-center text-sm text-foreground focus:border-primary"
      />
      <PushButton
        testID={`reset-${props.action}`}
        label="恢复默认"
        disabled={props.value === initial}
        onPress={() => changeShortcut(props.action, initial)}
      />
    </Row>
  );
}

function Shortcuts() {
  return (
    <Group title="全局快捷键" note="点一下快捷键，再按下新的组合。Esc 取消。">
      <ShortcutRow action="picker" label="快速选择" value={settings().pickerShortcut} isFirst />
      <ShortcutRow action="quickAsk" label="速问" value={settings().quickAskShortcut} />
    </Group>
  );
}

function QuickAsk() {
  const value = () => settings().quickAsk;
  return (
    <>
      <Group title="模型" note={`按 ${keymap.label(settings().quickAskShortcut)} 打开速问，按住 ⌥ 说话，松开自动发送。`}>
        <TextRow
          testID="chat-url"
          label="服务地址"
          value={value().baseUrl}
          onChange={(baseUrl) => setQuickAsk({ baseUrl })}
          isFirst
        />
        <TextRow
          testID="chat-key"
          label="API Key"
          value={value().apiKey}
          onChange={(apiKey) => setQuickAsk({ apiKey })}
          placeholder={LOCAL_KEY}
          masked
        />
        <TextRow testID="chat-model" label="对话模型" value={value().model} onChange={(model) => setQuickAsk({ model })} />
      </Group>
      <Group title="系统提示词">
        <Input
          testID="chat-system"
          accessibilityLabel="系统提示词"
          multiline
          value={value().systemPrompt}
          onChange={({ value: systemPrompt }) => setQuickAsk({ systemPrompt })}
          class="my-3 h-24 text-sm leading-6 text-foreground"
        />
      </Group>
    </>
  );
}

function Permission(props: {
  label: string;
  isAllowed: boolean;
  problem: string;
  action: string;
  onPress: () => void;
  isFirst?: boolean;
}) {
  return (
    <Row label={props.label} isFirst={props.isFirst}>
      <Icon name={props.isAllowed ? "check" : "warning"} size={14} color={props.isAllowed ? GREEN : ORANGE} />
      <Text class="text-xs text-muted-foreground">{props.isAllowed ? "已授权" : props.problem}</Text>
      {!props.isAllowed && <PushButton label={props.action} onPress={props.onPress} />}
    </Row>
  );
}

function lastTimes() {
  const { transcribing, polishing } = times();
  if (transcribing === 0) return "还没有记录";
  const heard = `识别 ${transcribing.toFixed(1)} 秒`;
  return polishing === 0 ? `${heard}，未润色` : `${heard}，润色 ${polishing.toFixed(1)} 秒`;
}

function VoiceInput() {
  const value = () => settings().voice;
  Voice.refreshPermissions();
  return (
    <>
      <Group note="按住 ⌥ 录音，松开后文字自动输入到光标处。">
        <ToggleRow
          testID="voice-enabled"
          label="按住 Option 语音输入"
          checked={value().enabled}
          onChange={(enabled) => setVoice({ enabled })}
          isFirst
        />
      </Group>
      <Group title="权限" note="在系统设置里授权后，需要重新启动 PromptPal 才会生效。">
        <Permission
          label="输入监控"
          isAllowed={permissions().listening}
          problem="未授权，听不到 ⌥"
          action="去授权"
          onPress={() => Voice.requestListening()}
          isFirst
        />
        <Permission
          label="自动粘贴"
          isAllowed={permissions().pasting}
          problem="未授权，文字会留在剪贴板"
          action="去授权"
          onPress={() => Voice.requestPasting()}
        />
        <Permission
          label="麦克风"
          isAllowed={permissions().microphone === "allowed"}
          problem={permissions().microphone === "denied" ? "已拒绝" : "首次录音时询问"}
          action={permissions().microphone === "denied" ? "去授权" : "现在授权"}
          onPress={() => Voice.requestMicrophone()}
        />
        <Row label="监听 ⌥">
          <Text class="text-xs text-muted-foreground">{permissions().active ? "运行中" : "未启动"}</Text>
          <PushButton testID="relaunch" label="重新启动 PromptPal" onPress={() => Application.restart()} />
        </Row>
      </Group>
      <Group title="识别">
        <TextRow
          testID="voice-url"
          label="oMLX 服务地址"
          value={value().baseUrl}
          onChange={(baseUrl) => setVoice({ baseUrl })}
          isFirst
        />
        <TextRow
          testID="voice-key"
          label="API Key"
          value={value().apiKey}
          onChange={(apiKey) => setVoice({ apiKey })}
          placeholder={LOCAL_KEY}
          masked
        />
        <TextRow testID="voice-model" label="识别模型" value={value().model} onChange={(model) => setVoice({ model })} />
        <SelectRow
          testID="voice-language"
          label="识别语言"
          items={LANGUAGES}
          value={value().language || ANY_LANGUAGE}
          onChange={(language) => setVoice({ language: language === ANY_LANGUAGE ? "" : language })}
        />
      </Group>
      <Group
        title="润色"
        note="识别后用“速问”的服务整理文字，会多等一会儿。没有语气词的短句直接输入，失败时输入原文。对速问说的话不润色。"
      >
        <SelectRow
          testID="voice-polish"
          label="润色方式"
          items={POLISH}
          value={value().polish}
          onChange={(polish) => setVoice({ polish: polish as VoiceSettings["polish"] })}
          isFirst
        />
        <TextRow
          testID="voice-polish-model"
          label="润色模型"
          value={value().polishModel}
          onChange={(polishModel) => setVoice({ polishModel })}
          placeholder="留空则用速问的模型"
        />
        <Row label="上次用时">
          <Text class="text-xs text-muted-foreground">{lastTimes()}</Text>
        </Row>
      </Group>
      <Group title="常用词" note="每行一个，比如人名、产品名和术语。识别和润色时都会参考。">
        <Input
          testID="voice-vocabulary"
          accessibilityLabel="常用词"
          multiline
          value={value().vocabulary}
          onChange={({ value: vocabulary }) => setVoice({ vocabulary })}
          autoCapitalize="none"
          autoCorrect={false}
          class="my-3 h-24 text-sm leading-6 text-foreground"
        />
      </Group>
      <Group
        title="当前窗口"
        note="开始录音时，识别一次眼前窗口里的文字，帮助听对其中的词。截图不保存，文字只交给这台电脑上的模型。密码管理器的窗口不会读取。"
      >
        <ToggleRow
          testID="voice-screen"
          label="参考当前窗口的文字"
          checked={value().readScreen}
          onChange={(readScreen) => {
            setVoice({ readScreen });
            if (readScreen && !permissions().screen) Voice.requestScreen();
          }}
          isFirst
        />
        {value().readScreen && (
          <Permission
            label="屏幕录制"
            isAllowed={permissions().screen}
            problem="未授权，读不到窗口"
            action="去授权"
            onPress={() => Voice.requestScreen()}
          />
        )}
      </Group>
      <Group title="录音" note="延迟太短时，按 ⌥ 组合键容易误触发录音。">
        <Row label="长按触发延迟" isFirst>
          <Slider
            testID="voice-delay"
            accessibilityLabel="长按触发延迟"
            min={150}
            max={500}
            step={25}
            value={value().holdDelayMs}
            onChange={(event) => setVoice({ holdDelayMs: Number(event.value) })}
            class="w-40"
            trackClass="h-6 justify-center"
            indicatorClass="h-1 rounded-full bg-foreground/15"
            rangeClass="rounded-full"
            rangeStyle={{ backgroundColor: accent() }}
            thumbClass="size-5 rounded-full border border-border bg-white shadow-sm"
          />
          <Text class="w-16 text-right text-sm text-muted-foreground">{`${value().holdDelayMs} ms`}</Text>
        </Row>
        <ToggleRow
          testID="voice-restore"
          label="粘贴后恢复原剪贴板内容"
          checked={value().restoreClipboard}
          onChange={(restoreClipboard) => setVoice({ restoreClipboard })}
        />
        <ToggleRow
          testID="voice-pause"
          label="录音时自动暂停媒体播放"
          checked={value().pauseMedia}
          onChange={(pauseMedia) => setVoice({ pauseMedia })}
        />
      </Group>
    </>
  );
}

const CONTENT = { general: General, shortcuts: Shortcuts, quickAsk: QuickAsk, voice: VoiceInput };

/** Not a component: those run once, and this follows `page`. */
function content() {
  const shown = page();
  if (shown === "prompts") return null;
  const Page = CONTENT[shown];
  return <Page />;
}

/** The page of the settings chosen in the sidebar. */
export function SettingsPages() {
  return (
    <View class="flex-1">
      <View class="h-14 flex-row items-center px-6" desktop={{ windowDrag: true }}>
        <Text class="text-lg font-semibold text-foreground">{PAGES.find(({ id }) => id === page())?.label}</Text>
      </View>
      <Scroll style={{ flex: 1 }}>
        <View class="gap-6 px-6 pb-8">{content()}</View>
      </Scroll>
    </View>
  );
}
