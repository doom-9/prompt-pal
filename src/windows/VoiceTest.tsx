// Checks of voice input on a real Mac; the settings window replaces it.
import { effect, signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import { Window } from "nsh/desktop";
import { Voice } from "promptpal-native";

const state = await Voice.state();
const permissions = await Voice.permissions();
const delivered = await Voice.delivered();

export const open = signal(true);
const here = signal(false);
const text = signal("");

effect(() => {
  Voice.deliverHere(here());
});

const PHASES = { idle: "空闲", recording: "录音中", transcribing: "识别中", copied: "已复制，未粘贴", failed: "出错" };
const MICROPHONE = { notAsked: "还没问过", allowed: "已授权", denied: "已拒绝" };

function Row(props: { label: string; value: string; ok?: boolean }) {
  return (
    <View class="flex-row items-start gap-3 border-b border-border py-2">
      <Text class="w-6 text-sm">{props.ok == null ? "·" : props.ok ? "✅" : "❌"}</Text>
      <Text class="w-40 text-sm text-muted-foreground">{props.label}</Text>
      <Text class="flex-1 select-text text-sm text-foreground">{props.value}</Text>
    </View>
  );
}

function Action(props: { label: string; onPress: () => void }) {
  return (
    <Button class="rounded-full border border-border px-4 py-2" onPress={props.onPress}>
      <Text class="text-sm text-foreground">{props.label}</Text>
    </Button>
  );
}

export function VoiceTest() {
  return (
    <Window
      id="voice-test"
      title="PromptPal 语音测试"
      defaultSize={{ width: 680, height: 480 }}
      open={open()}
      onOpenChange={(event) => open.set(event.open)}
      onFocusChange={({ focused }) => focused && Voice.refreshPermissions()}
    >
      <View class="flex-1 bg-background px-5 py-4">
        <Row label="输入监控" value={permissions().listening ? "已授权" : "未授权"} ok={permissions().listening} />
        <Row label="监听 Option" value={permissions().active ? "正在监听" : "未启动"} ok={permissions().active} />
        <Row
          label="麦克风"
          value={MICROPHONE[permissions().microphone]}
          ok={permissions().microphone === "notAsked" ? undefined : permissions().microphone === "allowed"}
        />
        <Row
          label="自动粘贴"
          value={permissions().pasting ? "已授权" : "未授权：文字会留在剪贴板"}
          ok={permissions().pasting}
        />
        <Row label="状态" value={PHASES[state().phase]} />
        <Row label="最近的错误" value={state().message || "无"} />
        <Row label="交给本窗口的文字" value={delivered().count ? `第 ${delivered().count} 条：${delivered().text}` : "无"} />
        <Input
          value={text()}
          onChange={({ value }) => text.set(value)}
          placeholder="光标放在这里，按住 Option 说话"
          class="mt-4 rounded-xl border border-border px-4 py-3 text-sm text-foreground"
        />
        <View class="flex-row flex-wrap gap-3 pt-4">
          <Action label="输入监控设置" onPress={() => Voice.requestListening()} />
          <Action label="麦克风权限" onPress={() => Voice.requestMicrophone()} />
          <Action label="粘贴权限设置" onPress={() => Voice.requestPasting()} />
          <Action label={here() ? "文字交给：本窗口" : "文字交给：前台应用"} onPress={() => here.set(!here())} />
        </View>
      </View>
    </Window>
  );
}
