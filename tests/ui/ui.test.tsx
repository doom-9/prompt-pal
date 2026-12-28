import { type App, describe, expect, open, type OpenOptions, test } from "nsh/test";
import { clip, countLines, island, MAX_LINES } from "./src/ui/island";
import { topCenter } from "./src/ui/screen";

type Network = Exclude<OpenOptions["network"], "live" | undefined>;

async function start(network?: Network) {
  const app = await open("./Harness.tsx", { platform: "macos", network });
  app.onDialog(() => "好");
  return app;
}
const screen = (app: App) => app.texts().join("\n");

/** The server answers at once: longer than this is a failure. */
const appears = (app: App, selector: string) => app.waitFor(selector, { timeout: 1000 });

async function report(app: App) {
  await app.press("id:report");
  return screen(app);
}

async function openPicker() {
  const app = await start();
  await app.press("id:picker");
  expect(app.windowIds()).toContain("picker");
  return app;
}

describe("voice", () => {
  test("the HUD follows voice input", async () => {
    const app = await start();
    const closes = () => app.waitUntil(() => !app.windowIds().includes("voice-hud"), { timeout: 1000 });
    expect(app.windowIds()).not.toContain("voice-hud");
    await app.press("id:recording");
    await appears(app, "text:正在录音");
    for (const [step, words] of [
      ["transcribing", "正在识别…"],
      ["polishing", "正在润色…"],
      ["copied", "已复制，按 ⌘V 粘贴"],
      ["failed", "连接失败"],
    ]) {
      await app.press(`id:${step}`);
      expect(app.windowIds()).toContain("voice-hud");
      expect(screen(app)).toContain(words);
    }
    // It stays until it has shrunk back, unless the user speaks again.
    await app.press("id:idle");
    expect(app.windowIds()).toContain("voice-hud");
    await app.press("id:recording");
    await app.wait(600);
    expect(app.windowIds()).toContain("voice-hud");
    await app.press("id:idle");
    await closes();
    await app.press("id:recording here");
    expect(app.windowIds()).not.toContain("voice-hud");
  });

  test("the island hangs from the notch of the screen", () => {
    const rect = (x: number, y: number, width: number, height: number) => ({ origin: { x, y }, size: { width, height } });
    const bounds = rect(1000, 0, 1512, 982);
    const visibleBounds = rect(1000, 38, 1512, 900);
    const notched = topCenter({ bounds, visibleBounds, cutouts: [rect(1656, 0, 200, 38)] });
    expect(notched).toEqual({ x: 1756, y: 0, notch: { width: 200, height: 38 } });
    expect(topCenter({ bounds, visibleBounds, cutouts: [] })).toEqual({ x: 1756, y: 38, notch: null });

    // As wide as the notch, whatever it says.
    expect(clip(island(notched, 0))).toBe("inset(0px 52px 114px 52px round 0px 0px 10px 10px)");
    expect(clip(island(notched, 1))).toBe("inset(0px 50px 78px 50px round 0px 0px 17px 17px)");
    expect(clip(island(notched, MAX_LINES))).toBe("inset(0px 50px 27px 50px round 0px 0px 17px 17px)");
    expect(clip(island({ notch: null }, 1))).toBe("inset(8px 50px 108px 50px round 17px 17px 17px 17px)");

    expect(countLines("连接失败", 12, 146)).toBe(1);
    expect(countLines("未润色，已输入原文：等待模型超时", 12, 146)).toBe(2);
    expect(countLines("无".repeat(200), 12, 146)).toBe(MAX_LINES);
  });
});

describe("picker", () => {
  test("arrow and enter copy the selected prompt and close", async () => {
    const app = await openPicker();
    await app.keyboard.press("down");
    await app.keyboard.press("enter");
    expect(app.clipboard()).toBe("检查边界条件");
    expect(app.windowIds()).not.toContain("picker");
    expect(await report(app)).toContain("uses b");
  });

  test("the selection stops at both ends", async () => {
    const app = await openPicker();
    await app.keyboard.press("up");
    for (let i = 0; i < 9; i++) await app.keyboard.press("down");
    await app.keyboard.press("enter");
    expect(app.clipboard()).toBe("内容六");
  });

  test("typing filters and selects the first match", async () => {
    const app = await openPicker();
    await app.keyboard.press("down");
    await app.type("id:search", "debug");
    expect(screen(app)).not.toContain("Code Review");
    await app.keyboard.press("enter");
    expect(app.clipboard()).toBe("定位根因");
  });

  test("a click copies, and keeps line breaks", async () => {
    const app = await openPicker();
    await app.press("text:Plan Mode");
    expect(app.clipboard()).toBe("先出方案\n再写代码");
  });

  test("⌘1 to ⌘5 copy, ⌘6 does not", async () => {
    const app = await openPicker();
    await app.keyboard.press("mod+6");
    expect(app.windowIds()).toContain("picker");
    await app.keyboard.press("mod+5");
    expect(app.clipboard()).toBe("内容五");
  });

  test("keys belong to the input method while it composes", async () => {
    const app = await openPicker();
    await app.compose("id:search", "ce shi");
    await app.keyboard.press("enter");
    expect(app.windowIds()).toContain("picker");
    expect(app.clipboard()).toBe(null);
  });

  test("nothing matches, then the search is cleared", async () => {
    const app = await openPicker();
    await app.type("id:search", "zzz");
    expect(screen(app)).toContain("没有匹配的 Prompt");
    await app.keyboard.press("enter");
    expect(app.windowIds()).toContain("picker");
    await app.press("id:clear");
    expect(screen(app)).toContain("Plan Mode");
  });

  test("an empty list tells how to start", async () => {
    const app = await start();
    await app.press("id:no prompts");
    await app.press("id:picker");
    expect(screen(app)).toContain("还没有 Prompt，按 ⌘N 新建一条");
  });

  test("escape closes, and it opens again with an empty search", async () => {
    const app = await openPicker();
    await app.type("id:search", "debug");
    await app.keyboard.press("escape");
    expect(app.windowIds()).not.toContain("picker");
    await app.press("id:picker");
    expect(app.value("id:search")).toBe("");
    expect(screen(app)).toContain("Plan Mode");
  });

  test("⌘N and ⌘, close it and open the management window", async () => {
    const app = await openPicker();
    await app.keyboard.press("mod+,");
    expect(app.windowIds()).not.toContain("picker");
    expect(app.windowIds()).toContain("management");
    expect(app.value("id:title")).toBe("Plan Mode");
    await app.press("id:picker");
    await app.keyboard.press("mod+n");
    expect(app.windowIds()).not.toContain("picker");
    expect(app.value("id:title")).toBe("");
  });
});

describe("shortcuts", () => {
  test("a shortcut opens and closes the picker", async () => {
    const app = await start();
    await app.press("id:listen");
    await app.press("id:press alt+space");
    expect(app.windowIds()).toContain("picker");
    await app.keyboard.press("escape");
    await app.press("id:press alt+space twice");
    await app.wait(100);
    expect(app.windowIds()).not.toContain("picker");
  });

  test("a new shortcut takes the place of the old one", async () => {
    const app = await start();
    await app.press("id:listen");
    await app.press("id:change to alt+p");
    const now = await report(app);
    expect(now).toContain("shortcuts alt+p");
    expect(now).toContain("label ⌥P");
    await app.press("id:press alt+p");
    expect(app.windowIds()).toContain("picker");
  });

  test("the old shortcut stays when the new one is taken", async () => {
    const app = await start();
    await app.press("id:listen");
    await app.press("id:change to alt+t");
    await app.press("id:change to alt+a");
    expect(app.dialogs().map(({ title }) => title)).toEqual(["快捷键注册失败", "不能使用这个快捷键"]);
    expect(await report(app)).toContain("shortcuts alt+space");
  });

  test("tells at the start when the shortcut is taken", async () => {
    const app = await start();
    await app.press("id:listen taken");
    expect(app.dialogs().map(({ title }) => title)).toEqual(["快速选择快捷键注册失败"]);
  });
});

describe("quick ask", () => {
  const reply = { "POST http://model/chat": { body: "你", parts: [{ body: "好", delay: 20 }] } };

  async function openQuickAsk(network?: Network) {
    const app = await start(network);
    await app.press("id:quick ask");
    expect(app.windowIds()).toContain("quick-ask");
    return app;
  }

  async function askInput(app: App, question: string) {
    await app.type("id:question", question);
    await app.keyboard.press("enter");
  }

  test("a question is sent and its reply shown and copied", async () => {
    const app = await openQuickAsk(reply);
    expect(screen(app)).toContain("按住 ⌥ 说话，松开自动发送");
    await askInput(app, "在吗");
    await appears(app, "id:copy-reply");
    expect(app.value("id:question")).toBe("");
    expect(screen(app)).toContain("在吗");
    const [request] = app.requests();
    expect(request?.body).toBe("在吗");
    expect(JSON.stringify(request?.headers).toLowerCase()).toContain("bearer key");
    await app.press("id:copy-reply");
    expect(app.clipboard()).toBe("你好");
  });

  test("what is spoken while it is open is a question", async () => {
    const app = await openQuickAsk(reply);
    expect(await report(app)).toContain("delivers here true");
    await app.press("id:say 你好");
    await appears(app, "id:copy-reply");
    expect(app.requests().map(({ body }) => body)).toEqual(["你好"]);
    await app.press("id:quick ask");
    expect(await report(app)).toContain("delivers here false");
    await app.press("id:say 你好");
    expect(app.requests().length).toBe(1);
  });

  test("shows voice input in place of the HUD", async () => {
    const app = await openQuickAsk();
    await app.press("id:recording here");
    expect(screen(app)).toContain("正在录音… 松开 ⌥ 发送给模型");
    expect(app.windowIds()).not.toContain("voice-hud");
  });

  test("a reply is stopped", async () => {
    const app = await openQuickAsk({ "POST http://model/chat": { body: "半句", open: true } });
    await askInput(app, "在吗");
    await appears(app, "text:半句");
    await app.press("id:stop");
    expect(screen(app)).toContain("半句");
    expect(screen(app)).not.toContain("无法连接");
    await appears(app, "id:send");
  });

  test("errors show and go", async () => {
    const app = await openQuickAsk({ "POST http://model/chat": { status: 404, body: "no model" } });
    await askInput(app, "在吗");
    await appears(app, "id:dismiss");
    expect(screen(app)).toContain("HTTP 404：no model");
    await app.press("id:dismiss");
    expect(screen(app)).not.toContain("HTTP 404");
  });

  test("no connection is an error", async () => {
    const app = await openQuickAsk({ "POST http://model/chat": { error: "refused" } });
    await askInput(app, "在吗");
    await appears(app, "id:dismiss");
    expect(screen(app)).toContain("无法连接");
  });

  test("⌘K starts again, and closing forgets", async () => {
    const app = await openQuickAsk(reply);
    await askInput(app, "在吗");
    await appears(app, "id:copy-reply");
    await app.keyboard.press("mod+k");
    expect(screen(app)).not.toContain("在吗");
    await askInput(app, "还在吗");
    await appears(app, "id:copy-reply");
    await app.keyboard.press("escape");
    expect(app.windowIds()).not.toContain("quick-ask");
    await app.press("id:quick ask");
    expect(screen(app)).not.toContain("还在吗");
  });

  test("it stays when another window takes the focus", async () => {
    const app = await openQuickAsk();
    await app.press("id:manage");
    expect(app.windowIds()).toContain("quick-ask");
  });

  test("⌘, closes it and opens the settings", async () => {
    const app = await openQuickAsk();
    await app.keyboard.press("mod+,");
    expect(app.windowIds()).not.toContain("quick-ask");
    expect(screen(app)).toContain("开机自动启动");
  });
});

describe("management", () => {
  async function openManagement() {
    const app = await start();
    await app.press("id:manage");
    expect(app.windowIds()).toContain("management");
    return app;
  }

  test("edits are saved for the prompt they belong to", async () => {
    const app = await openManagement();
    expect(app.value("id:title")).toBe("Plan Mode");
    await app.press("text:Code Review");
    expect(app.value("id:content")).toBe("检查边界条件");
    await app.type("id:content", "改过了");
    await app.press("text:Plan Mode");
    expect(app.value("id:content")).toBe("先出方案\n再写代码");
    await app.press("text:Code Review");
    expect(app.value("id:content")).toBe("检查边界条件改过了");
  });

  test("creates, pins, copies and deletes", async () => {
    const app = await openManagement();
    await app.type("id:filter", "debug");
    await app.press("id:create");
    expect(app.value("id:filter")).toBe("");
    expect(app.value("id:title")).toBe("");
    await app.type("id:title", "新的");
    await app.type("id:content", "正文");
    await app.press("id:copy");
    expect(app.clipboard()).toBe("正文");
    await app.press("id:pin");
    expect(app.value("id:title")).toBe("新的");
    await app.press("id:delete");
    expect(screen(app)).not.toContain("新的");
    expect(app.value("id:title")).toBe("Plan Mode");
  });

  test("the last prompt can be deleted", async () => {
    const app = await openManagement();
    for (let i = 0; i < 6; i++) await app.press("id:delete");
    expect(screen(app)).toContain("点右上角的“新建”写一条");
  });

  test("the filter and the arrow keys find a prompt", async () => {
    const app = await openManagement();
    await app.type("id:filter", "o");
    await app.keyboard.press("down");
    expect(app.value("id:title")).toBe("Code Review");
    await app.keyboard.press("down");
    expect(app.value("id:title")).toBe("Debug Root Cause");
    await app.type("id:filter", "zzz");
    expect(screen(app)).toContain("没有匹配的 Prompt");
  });

  test("opening it again keeps the prompt, from the settings too", async () => {
    const app = await openManagement();
    await app.press("text:Code Review");
    await app.press("id:open-settings");
    expect(screen(app)).toContain("开机自动启动");
    await app.press("id:back");
    expect(app.value("id:title")).toBe("Code Review");
  });

  test("⌘W closes the window", async () => {
    const app = await openManagement();
    await app.keyboard.press("mod+w");
    expect(app.windowIds()).not.toContain("management");
  });

  test("settings are saved", async () => {
    const app = await openManagement();
    await app.press("id:open-settings");
    await app.press("id:launch-at-login");
    await app.press("id:page-quickAsk");
    await app.type("id:chat-model", "-large");
    await app.press("id:page-voice");
    await app.press("id:voice-enabled");
    await app.press("id:voice-pause");
    await app.type("id:voice-polish-model", "small");
    await app.type("id:voice-vocabulary", "PromptPal\noMLX");
    await app.press("id:voice-polish");
    await app.press("text:正式");
    const now = await report(app);
    expect(now).toContain('"model":"qwen-large"');
    expect(now).toContain('"systemPrompt":"简洁"');
    expect(now).toContain('"enabled":false');
    expect(now).toContain('"pauseMedia":false');
    expect(now).toContain('"polish":"formal","polishModel":"small","vocabulary":"PromptPal\\noMLX"');
    expect(now).toContain("launches true");
  });

  test("reading the window in front is off until the user allows it", async () => {
    const app = await openManagement();
    await app.press("id:open-settings");
    await app.press("id:page-voice");
    expect(screen(app)).not.toContain("屏幕录制");
    expect(await report(app)).toContain('"readScreen":false');
    const allowed = () => screen(app).split("已授权").length;
    const before = allowed();
    await app.press("id:voice-screen");
    expect(screen(app)).toContain("屏幕录制");
    expect(allowed()).toBe(before + 1);
    expect(await report(app)).toContain('"readScreen":true');
  });

  test("tells how long the last text took", async () => {
    const app = await openManagement();
    await app.press("id:open-settings");
    await app.press("id:page-voice");
    expect(screen(app)).toContain("还没有记录");
    await app.press("id:take time");
    expect(screen(app)).toContain("识别 0.6 秒，未润色");
    await app.press("id:take time");
    expect(screen(app)).toContain("识别 0.6 秒，润色 1.8 秒");
  });

  test("a shortcut goes back to its default", async () => {
    const app = await openManagement();
    await app.press("id:change to alt+p");
    await app.press("id:open-settings");
    await app.press("id:page-shortcuts");
    expect(screen(app)).toContain("⌥P");
    await app.press("id:reset-picker");
    expect(await report(app)).toContain("label ⌥Space");
  });
});
