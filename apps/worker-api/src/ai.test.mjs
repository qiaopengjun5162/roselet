import assert from "node:assert/strict";
import test from "node:test";

import { parseAiReplyEnabled, visibleAiReply } from "../.tmp-test/ai.js";

test("parseAiReplyEnabled defaults off and fails closed", () => {
  assert.equal(parseAiReplyEnabled(undefined), false);
  assert.equal(parseAiReplyEnabled(null), false);
  assert.equal(parseAiReplyEnabled(""), false);
  assert.equal(parseAiReplyEnabled("false"), false);
  assert.equal(parseAiReplyEnabled("maybe"), false);
  assert.equal(parseAiReplyEnabled("enabled"), false);
});

test("parseAiReplyEnabled accepts only the explicit on values", () => {
  assert.equal(parseAiReplyEnabled("1"), true);
  assert.equal(parseAiReplyEnabled("true"), true);
  assert.equal(parseAiReplyEnabled("yes"), true);
  assert.equal(parseAiReplyEnabled(" ON "), true);
});

// 植入负例：历史 ai_reply 存在但开关关/非法时，下发必须为 null，
// 否则个人主体提审版本仍会展示 AI 生成内容。
test("visibleAiReply hides historical reply when switch is off", () => {
  assert.equal(visibleAiReply("历史 AI 回复", undefined), null);
  assert.equal(visibleAiReply("历史 AI 回复", "false"), null);
  assert.equal(visibleAiReply("历史 AI 回复", "maybe"), null);
});

test("visibleAiReply passes reply through only when switch is on", () => {
  assert.equal(visibleAiReply("历史 AI 回复", "true"), "历史 AI 回复");
  assert.equal(visibleAiReply(null, "true"), null);
});
