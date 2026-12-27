import { expect, open, test } from "nsh/test";

const start = async () => {
  const app = await open("./App.tsx", { platform: "macos" });
  await app.press("打开浮窗");
  expect(app.windowIds()).toContain("picker");
  return app;
};
const screen = (app: { texts(): string[] }) => app.texts().join("\n");

test("arrow and enter copy the selection and close the picker", async () => {
  const app = await start();
  await app.keyboard.press("down");
  await app.keyboard.press("enter");
  expect(app.windowIds()).not.toContain("picker");
  expect(screen(app)).toContain("复制：Code Review");
});

test("typing filters, and mod+1 copies the first match", async () => {
  const app = await start();
  await app.type("id:search", "debug");
  await app.keyboard.press("mod+1");
  expect(screen(app)).toContain("复制：Debug Root Cause");
});

test("enter while composing copies nothing", async () => {
  const app = await start();
  await app.compose("id:search", "dai ma");
  await app.keyboard.press("enter");
  expect(app.windowIds()).toContain("picker");
  expect(screen(app)).not.toContain("复制：");
  await app.compose("id:search", "");
});

test("escape closes the picker and it opens again", async () => {
  const app = await start();
  await app.keyboard.press("escape");
  expect(app.windowIds()).not.toContain("picker");
  await app.press("打开浮窗");
  expect(app.windowIds()).toContain("picker");
});
