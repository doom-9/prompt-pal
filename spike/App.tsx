// Phase 0 of the NSH migration: each risky assumption, on screen.
import { Clipboard, computed, keymap, mount, platform, signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import { Application, displays, GlobalShortcut, Tray, Window } from "nsh/desktop";
import { Probe } from "promptpalspike-native";
import icon from "./tray.svg";

const PICKER = { width: 640, height: 420 };
const HUD = { width: 320, height: 72 };
const HOTKEY = "alt+shift+space";
const PASTE_HOTKEY = "alt+shift+v";
const PASTE_TEXT = "PromptPal 粘贴测试";
const ITEMS = ["Plan Mode - 先出方案再写代码", "Code Review - 检查边界条件与并发", "Debug Root Cause - 定位根因"];

const hold = await Probe.hold();
Probe.startTap();

// An explicit backdrop wins over glassEffect, so it is only set where there
// is no Liquid Glass (before macOS 26).
const hasGlass = platform.os === "macos" && Number.parseInt(platform.version, 10) >= 26;
const surface = {
  macos: hasGlass ? {} : { backdrop: { material: "hudWindow", blending: "behindWindow" } as const },
};

const hotkeyTaken = signal<boolean | null>(null);
const canPost = signal(Probe.postAllowed());
const pasteResult = signal<{ text: string; ok: boolean | null }>({ text: "未测", ok: null });
const picker = signal(false);
const diagnostics = signal(true);
const allowed = signal(Probe.listenAllowed());
const query = signal("");
const selected = signal(0);
const composing = signal(false);
const keysWhileComposing = signal(0);
const frontBefore = signal("");
const frontDuring = signal("");
const lastAction = signal("无");
const latencies = signal<number[]>([]);
let pressedAt = 0;

const matches = computed(() => ITEMS.filter((t) => t.toLowerCase().includes(query().trim().toLowerCase())));

/** Picks up a permission granted in System Settings meanwhile. */
function checkPermission() {
  allowed.set(Probe.listenAllowed());
  canPost.set(Probe.postAllowed());
  if (allowed() && !hold().tapActive) Probe.startTap();
}

/** The display the pointer is on. */
function activeArea() {
  const p = Probe.mouseLocation();
  const on = displays().find(
    ({ bounds: b }) =>
      p.x >= b.origin.x && p.x < b.origin.x + b.size.width && p.y >= b.origin.y && p.y < b.origin.y + b.size.height,
  );
  return (on ?? displays()[0])?.visibleBounds;
}

function pickerPosition() {
  const area = activeArea();
  if (!area) return "center" as const;
  return {
    x: area.origin.x + (area.size.width - PICKER.width) / 2,
    y: area.origin.y + (area.size.height - PICKER.height) / 2 - area.size.height * 0.1,
  };
}

function hudPosition() {
  const area = activeArea();
  if (!area) return "center" as const;
  return {
    x: area.origin.x + (area.size.width - HUD.width) / 2,
    y: area.origin.y + area.size.height - HUD.height - 64,
  };
}

async function togglePicker() {
  if (picker()) return picker.set(false);
  pressedAt = performance.now();
  query.set("");
  selected.set(0);
  Probe.frontmostApp().then(frontBefore.set);
  picker.set(true);
}

function onPickerFocus(focused: boolean) {
  if (!focused || pressedAt === 0) return;
  const took = performance.now() - pressedAt;
  pressedAt = 0;
  latencies.update((all) => [...all, took]);
  Probe.frontmostApp().then(frontDuring.set);
}

const median = computed(() => {
  const all = [...latencies()].sort((a, b) => a - b);
  return all.length ? all[Math.floor(all.length / 2)] : 0;
});

const sleep = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

/** Pastes into the app in front, once the hotkey's own keys are up. */
async function testPaste() {
  await sleep(800);
  const target = await Probe.frontmostApp();
  if (!(await Probe.paste(PASTE_TEXT))) {
    pasteResult.set({ text: "未授权，没有发送 ⌘V", ok: false });
    return;
  }
  await sleep(180);
  const restored = await Probe.restoreClipboard();
  pasteResult.set({ text: `已向 ${target} 发送 ⌘V，剪贴板${restored ? "已恢复" : "未恢复"}`, ok: restored });
}

GlobalShortcut.register(HOTKEY, togglePicker).then(hotkeyTaken.set);
GlobalShortcut.register(PASTE_HOTKEY, testPaste);

Tray.set({
  icon,
  tooltip: "PromptPal Spike",
  menu: [
    { label: "打开浮窗", onSelect: togglePicker },
    { label: "显示诊断窗口", onSelect: () => diagnostics.set(true) },
    { type: "separator" },
    { label: "退出", onSelect: () => Application.quit() },
  ],
});

function Picker() {
  const guard = (run: () => void) => () => {
    if (composing()) keysWhileComposing.update((n) => n + 1);
    else run();
  };
  const move = (by: number) => selected.set(Math.max(0, Math.min(matches().length - 1, selected() + by)));
  const choose = (index: number) => {
    const item = matches()[index];
    if (!item) return;
    Clipboard.writeText(item);
    lastAction.set(`复制：${item}`);
    picker.set(false);
  };
  keymap.bind("down", guard(() => move(1)), { when: "always", repeat: true });
  keymap.bind("up", guard(() => move(-1)), { when: "always", repeat: true });
  keymap.bind("enter", guard(() => choose(selected())), { when: "always" });
  for (let i = 0; i < 5; i++) keymap.bind(`mod+${i + 1}`, guard(() => choose(i)), { when: "always" });

  return (
    <View
      testID="picker"
      {...surface}
      style={{ flex: 1, borderRadius: 26, borderCurve: "continuous", glassEffect: "regular", overflow: "hidden" }}
    >
      <Input
        testID="search"
        autoFocus
        value={query()}
        onChange={({ value }) => {
          query.set(value);
          selected.set(0);
        }}
        onCompositionChange={(e) => composing.set(e.composing)}
        placeholder="搜索 Prompt…（试试中文输入法）"
        class="px-6 py-5 text-xl text-foreground"
      />
      <View class="flex-1 gap-1 px-3 pb-3">
        <Each of={matches()}>
          {(item, index) => (
            <Button
              onPress={() => choose(index())}
              class="rounded-2xl px-4 py-3"
              style={{ backgroundColor: index() === selected() ? "#0a84ff" : "transparent" }}
            >
              <Text class="text-sm" style={{ color: index() === selected() ? "#ffffff" : undefined }}>
                {item()}
              </Text>
            </Button>
          )}
        </Each>
      </View>
    </View>
  );
}

function Hud() {
  return (
    <View style={{ flex: 1, alignItems: "center", justifyContent: "center" }}>
      <View {...surface} style={{ borderRadius: 22, height: 44, paddingHorizontal: 20, justifyContent: "center", glassEffect: "regular", overflow: "hidden" }}>
        <Text class="text-sm font-medium text-foreground">● 检测到 Option 按住</Text>
      </View>
    </View>
  );
}

function Row(props: { label: string; value: string; ok?: boolean | null }) {
  return (
    <View class="flex-row items-start gap-3 border-b border-border py-2">
      <Text class="w-6 text-sm">{props.ok == null ? "·" : props.ok ? "✅" : "❌"}</Text>
      <Text class="w-56 text-sm text-muted-foreground">{props.label}</Text>
      <Text class="flex-1 select-text text-sm text-foreground">
        {props.value}
      </Text>
    </View>
  );
}

function Diagnostics() {
  return (
    <View class="flex-1 bg-background px-5 py-4">
      <Row label="系统" value={`${platform.os} ${platform.version}，Liquid Glass ${hasGlass ? "可用" : "不可用（用降级材质）"}`} />
      <Row label="全局热键 ⌥⇧Space" value={hotkeyTaken() == null ? "注册中" : hotkeyTaken() ? "已注册" : "注册失败"} ok={hotkeyTaken()} />
      <Row
        label="1. 浮窗不抢前台"
        value={frontDuring() ? `呼出前 ${frontBefore()}，呼出后 ${frontDuring()}` : "在终端里按热键呼出一次"}
        ok={frontDuring() ? frontBefore() === frontDuring() : null}
      />
      <Row label="3. 输入监控权限" value={allowed() ? "已授权" : "未授权：点下面的按钮打开设置页"} ok={allowed()} />
      <Row
        label="3. Option 监听"
        value={hold().tapActive ? `按下 ${hold().presses} 次，其他按键 ${hold().otherKeys} 次，自动重启 ${hold().reenabled} 次` : "未启动"}
        ok={hold().tapActive ? hold().presses > 0 || null : false}
      />
      <Row label="4. 组词时漏出的按键" value={`${keysWhileComposing()} 次（应为 0）`} ok={keysWhileComposing() === 0} />
      <Row label="7. 控制其他 App 的权限" value={canPost() ? "已授权" : "未授权"} ok={canPost()} />
      <Row label="7. 自动粘贴 ⌥⇧V" value={pasteResult().text} ok={pasteResult().ok} />
      <Row label="最近操作" value={lastAction()} />
      <Row label="6. 热键回调到取得焦点" value={latencies().length ? `中位数 ${median().toFixed(0)} ms，共 ${latencies().length} 次` : "未测"} />
      <View class="flex-row gap-3 pt-4">
        <Button
          class="rounded-full bg-primary px-4 py-2"
          onPress={() => {
            checkPermission();
            if (!allowed()) Probe.requestListen();
          }}
        >
          <Text class="text-sm text-primary-foreground">打开输入监控设置</Text>
        </Button>
        <Button class="rounded-full border border-border px-4 py-2" onPress={() => Probe.requestPost()}>
          <Text class="text-sm text-foreground">打开粘贴权限设置</Text>
        </Button>
        <Button class="rounded-full border border-border px-4 py-2" onPress={togglePicker}>
          <Text class="text-sm text-foreground">打开浮窗</Text>
        </Button>
      </View>
    </View>
  );
}

mount(() => (
  <>
    <Window
      id="diagnostics"
      title="PromptPal 技术验证"
      defaultSize={{ width: 680, height: 540 }}
      open={diagnostics()}
      onOpenChange={({ open }) => diagnostics.set(open)}
      onFocusChange={({ focused }) => focused && checkPermission()}
    >
      <Diagnostics />
    </Window>
    <Window
      id="picker"
      kind="popup"
      transparent
      defaultSize={PICKER}
      defaultPosition={pickerPosition()}
      open={picker()}
      onOpenChange={({ open }) => picker.set(open)}
      onFocusChange={({ focused }) => onPickerFocus(focused)}
    >
      <Picker />
    </Window>
    <Window id="hud" kind="overlay" defaultSize={HUD} defaultPosition={hudPosition()} open={hold().optionDown}>
      <Hud />
    </Window>
  </>
));
Application.setQuitMode("explicit");
