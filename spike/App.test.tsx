import { expect, open, test } from "nsh/test";

test("diagnostics lists every probe", async () => {
  const app = await open("./App.tsx", { platform: "macos" });
  const texts = app.texts().join("\n");
  expect(texts).toContain("1. 浮窗不抢前台");
  expect(texts).toContain("3. Option 监听");
  expect(texts).toContain("4. 组词时漏出的按键");
});
