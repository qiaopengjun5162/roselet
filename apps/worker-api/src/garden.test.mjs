import assert from "node:assert/strict";
import test from "node:test";

import { getGarden } from "../.tmp-test/garden.js";
import { parsePublicGardenEnabled } from "../.tmp-test/public-garden.js";

test("parsePublicGardenEnabled defaults off and fails closed", () => {
  assert.equal(parsePublicGardenEnabled(undefined), false);
  assert.equal(parsePublicGardenEnabled(null), false);
  assert.equal(parsePublicGardenEnabled(""), false);
  assert.equal(parsePublicGardenEnabled("false"), false);
  assert.equal(parsePublicGardenEnabled("maybe"), false);
  assert.equal(parsePublicGardenEnabled("enabled"), false);
});

test("parsePublicGardenEnabled accepts only the explicit on values", () => {
  assert.equal(parsePublicGardenEnabled("1"), true);
  assert.equal(parsePublicGardenEnabled("true"), true);
  assert.equal(parsePublicGardenEnabled("yes"), true);
  assert.equal(parsePublicGardenEnabled(" ON "), true);
});

// 植入负例：花圃关时即使不查库也必须返回空列表，而不是把
// 未审核内容下发或因缺 DATABASE_URL 报错掩盖降级状态。
test("getGarden returns empty page while public garden is closed", async () => {
  for (const env of [{}, { PUBLIC_GARDEN_ENABLED: "false" }, { PUBLIC_GARDEN_ENABLED: "maybe" }]) {
    const result = await getGarden(env, "https://example.com/api/garden?page=2&per_page=5&color=red");
    assert.deepEqual(result, { data: [], total: 0, page: 2, per_page: 5 });
  }
});

test("getGarden still rejects invalid color while closed", async () => {
  await assert.rejects(
    () => getGarden({}, "https://example.com/api/garden?color=blue"),
    /Invalid color/
  );
});
