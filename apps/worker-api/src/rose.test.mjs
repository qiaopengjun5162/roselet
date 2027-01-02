import assert from "node:assert/strict";
import test from "node:test";

import { canAccessRose, extractBearerToken, getUserIdFromRequest } from "../.tmp-test/rose.js";

test("extractBearerToken returns token from Authorization header", () => {
  const request = new Request("https://example.com/api/rose/1", {
    headers: {
      Authorization: "Bearer token-123",
    },
  });

  assert.equal(extractBearerToken(request), "token-123");
});

test("extractBearerToken returns null for missing bearer token", () => {
  const request = new Request("https://example.com/api/rose/1");

  assert.equal(extractBearerToken(request), null);
});

test("getUserIdFromRequest returns null without JWT secret", async () => {
  const request = new Request("https://example.com/api/rose/1", {
    headers: {
      Authorization: "Bearer token-123",
    },
  });

  assert.equal(await getUserIdFromRequest(request, {}), null);
});

test("canAccessRose allows public rose without user", () => {
  assert.equal(
    canAccessRose(
      {
        is_private: false,
        user_id: "owner-id",
        recipient_user_id: "recipient-id",
      },
      null,
      "true"
    ),
    true
  );
});

test("canAccessRose rejects private rose without user", () => {
  assert.equal(
    canAccessRose(
      {
        is_private: true,
        user_id: "owner-id",
        recipient_user_id: "recipient-id",
      },
      null,
      "true"
    ),
    false
  );
});

test("canAccessRose allows private rose owner", () => {
  assert.equal(
    canAccessRose(
      {
        is_private: true,
        user_id: "owner-id",
        recipient_user_id: "recipient-id",
      },
      "owner-id",
      "true"
    ),
    true
  );
});

test("canAccessRose allows private rose recipient", () => {
  assert.equal(
    canAccessRose(
      {
        is_private: true,
        user_id: "owner-id",
        recipient_user_id: "recipient-id",
      },
      "recipient-id",
      "true"
    ),
    true
  );
});

test("canAccessRose rejects unrelated user for private rose", () => {
  assert.equal(
    canAccessRose(
      {
        is_private: true,
        user_id: "owner-id",
        recipient_user_id: "recipient-id",
      },
      "other-id",
      "true"
    ),
    false
  );
});

// 植入负例：公开花圃关/非法/未设时，非私密玫瑰也不能被他人看到，
// 否则未审核内容仍可通过详情 id 绕过空列表。
test("canAccessRose hides public rose from others when garden is closed", () => {
  const rose = { is_private: false, user_id: "owner-id", recipient_user_id: "recipient-id" };
  assert.equal(canAccessRose(rose, null, undefined), false);
  assert.equal(canAccessRose(rose, "other-id", "false"), false);
  assert.equal(canAccessRose(rose, "other-id", "maybe"), false);
  assert.equal(canAccessRose(rose, "owner-id", undefined), true);
  assert.equal(canAccessRose(rose, "recipient-id", undefined), true);
});
