/**
 * 产品一句话的跨载体单源守卫。
 *
 * 这句话同时出现在 Web 首屏、种完反馈、小程序首屏、中英文 README 和发给
 * 试用者的转发卡。前 3 处能 import TS，直接引用 @roselet/core；Markdown 不能，
 * 只能在测试时读文件比对 —— 与 crates/recommend/src/contract.rs 读前端源码
 * 防止「两端各写一份」是同一种手法。AGENTS.md：纸面规则不算数。
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import {
  PLANTED_CONFIRMATION,
  PLANTED_CONFIRMATION_PRIVATE,
  PLANTED_TITLE,
  PRODUCT_ONE_LINER_EN,
  PRODUCT_PLAIN_ZH,
  PRODUCT_TAGLINE_ZH,
  PRODUCT_ONE_LINER_ZH,
  PRODUCT_ONE_LINER_ZH_LINE_1,
  PRODUCT_ONE_LINER_ZH_LINE_2,
  RETURN_PROMISE,
} from "@roselet/core";

const ROOT = resolve(__dirname, "../../../../..");
const read = (file: string) => readFileSync(resolve(ROOT, file), "utf8");

const WEB_HOME = "apps/web/src/app/page.tsx";
// 产品文案与种完反馈跟着视图走：page.tsx 现在只做步骤分发。
const WEB_PLANT_VIEWS = "apps/web/src/app/plant/plant-views.tsx";
const WEB_WEEK = "apps/web/src/app/week/page.tsx";
const MINIPROGRAM_HOME = "apps/miniprogram/src/pages/index/index.tsx";
const UI_SOURCES = [WEB_HOME, WEB_PLANT_VIEWS, WEB_WEEK, MINIPROGRAM_HOME];

describe("产品一句话：所有载体只允许一个来源", () => {
  it("初心标语由单源导出，不手写进页面", () => {
    expect(PRODUCT_TAGLINE_ZH).toBe("一起来种一个玫瑰花圃吧");
    expect(read(WEB_HOME)).toContain("PRODUCT_TAGLINE_ZH");
    expect(read("apps/web/src/app/layout.tsx")).toContain("PRODUCT_TAGLINE_ZH");
  });

  it("小程序两行由主句切分派生，拼回去逐字相同", () => {
    expect(`${PRODUCT_ONE_LINER_ZH_LINE_1}，${PRODUCT_ONE_LINER_ZH_LINE_2}`).toBe(
      PRODUCT_ONE_LINER_ZH,
    );
    expect(PRODUCT_ONE_LINER_ZH_LINE_2.length).toBeGreaterThan(0);
  });

  it("主句与种完反馈共用同一个「一周后回来」的承诺", () => {
    expect(PRODUCT_ONE_LINER_ZH).toContain(RETURN_PROMISE);
    expect(PLANTED_CONFIRMATION).toContain(RETURN_PROMISE);
    expect(PLANTED_TITLE).toBe("种好了");
  });

  it("私密玫瑰的种完反馈不得说「留在花圃里」（它不进公共花圃）", () => {
    // garden.rs 只查 is_private = false：私密玫瑰去 /garden 必然找不到。
    // 所以私密反馈不能复用公开那句，且必须指向「我的花圃」。
    expect(PLANTED_CONFIRMATION_PRIVATE).toContain(RETURN_PROMISE);
    expect(PLANTED_CONFIRMATION_PRIVATE).not.toBe(PLANTED_CONFIRMATION);
    expect(PLANTED_CONFIRMATION_PRIVATE).not.toContain("已经留在花圃里");
    expect(read(WEB_PLANT_VIEWS)).toContain("PLANTED_CONFIRMATION_PRIVATE");
    expect(read(WEB_PLANT_VIEWS)).toContain('"/my"');
  });

  it("Markdown 载体（README / 试用转发卡）显示同一句", () => {
    expect(read("README_zh.md")).toContain(PRODUCT_ONE_LINER_ZH);
    expect(read("README.md")).toContain(PRODUCT_ONE_LINER_EN);
    expect(read("docs/TEAM_REVIEW_CHECKLIST.md")).toContain(PRODUCT_ONE_LINER_ZH);
  });

  it("三处 UI 从 @roselet/core 取文案，不再各自硬编码", () => {
    for (const file of UI_SOURCES) {
      const src = read(file);
      expect(src).toMatch(/from ["']@roselet\/core["']/);
      expect(src).not.toContain(PRODUCT_ONE_LINER_ZH);
      expect(src).not.toContain(RETURN_PROMISE);
    }
    expect(read(WEB_HOME)).toContain("PRODUCT_ONE_LINER_ZH");
    expect(read(WEB_PLANT_VIEWS)).toContain("PLANTED_CONFIRMATION");
    expect(read(MINIPROGRAM_HOME)).toContain("PRODUCT_ONE_LINER_ZH_LINE_1");
    // 一周回顾是那句承诺的兑现处：文案同样只从 core 取。
    expect(read(WEB_WEEK)).toContain("WEEK_EMPTY_BODY");
    expect(read(WEB_WEEK)).toContain("WEEK_READY_FOOTER");
  });

  it("用户可见载体不得改回抽象口号", () => {
    for (const file of [...UI_SOURCES, "README.md", "README_zh.md"]) {
      const src = read(file);
      expect(src).not.toContain("等待宇宙的回响");
      expect(src).not.toContain("wait for the universe to respond");
    }
  });
});

/**
 * 大白话说明：标语有诗意，但新用户需要一句只讲动作的话。它同样只能有一个
 * 来源 —— 否则首页改了、「关于」页忘了改，用户看到的还是两套说法。
 */
describe("大白话说明：同样只有一个来源", () => {
  const PLAIN_SOURCES = [WEB_HOME, "apps/web/src/app/about/page.tsx"];

  it("首页与「关于」页都从 core 取这句，不各写一份", () => {
    for (const file of PLAIN_SOURCES) {
      const src = read(file);
      expect(src).toMatch(/from ["']@roselet\/core["']/);
      expect(src).toContain("PRODUCT_PLAIN_ZH");
      expect(src).not.toContain(PRODUCT_PLAIN_ZH);
    }
  });

  it("这句讲动作，不讲抽象情绪", () => {
    expect(PRODUCT_PLAIN_ZH).toContain("三个问题");
    expect(PRODUCT_PLAIN_ZH).toContain("花圃");
    expect(PRODUCT_PLAIN_ZH).not.toContain("情绪");
    expect(PRODUCT_PLAIN_ZH).not.toContain("疗愈");
  });
});
