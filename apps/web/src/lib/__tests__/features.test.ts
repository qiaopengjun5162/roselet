import "@testing-library/jest-dom";

import {
  FEATURES_OFF,
  clearFeaturesCache,
  fetchFeatures,
  loadFeatures,
  normalizeFeatures,
  readCachedFeatures,
} from "../features";

const FULL_ON = {
  web3: {
    enabled: true,
    membership: true,
    onchain: true,
    nft: true,
    ipfs: true,
    aleo: true,
  },
};

/** jsdom 不提供全局 fetch，直接挂一个可控的替身。 */
const fetchMock = jest.fn();

function jsonResponse(body: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
  } as Response;
}

beforeAll(() => {
  (globalThis as unknown as { fetch: unknown }).fetch = fetchMock;
});

afterAll(() => {
  delete (globalThis as unknown as { fetch?: unknown }).fetch;
});

beforeEach(() => {
  window.localStorage.clear();
  fetchMock.mockReset();
});

describe("normalizeFeatures", () => {
  it("读得懂后端正常响应", () => {
    expect(normalizeFeatures(FULL_ON)).toEqual(FULL_ON);
  });

  it("总闸关着时，即使子项写着 true 也全部按关处理", () => {
    // 后端理论上不会这么返回，但前端不能靠「对方一定正确」来保证安全：
    // 一个 enabled=false 的响应里如果有 membership=true，按字面渲染就会
    // 露出一个点进去必然 503 的入口。
    const features = normalizeFeatures({
      web3: { enabled: false, membership: true, nft: true },
    });
    expect(features.web3.enabled).toBe(false);
    expect(features.web3.membership).toBe(false);
    expect(features.web3.nft).toBe(false);
    expect(features.web3.onchain).toBe(false);
  });

  it("缺字段当作关，不抛错", () => {
    const features = normalizeFeatures({ web3: { enabled: true } });
    expect(features.web3.enabled).toBe(true);
    expect(features.web3.membership).toBe(false);
    expect(features.web3.ipfs).toBe(false);
  });

  it('只认真布尔值，字符串 "true" 不算开', () => {
    const features = normalizeFeatures({
      web3: { enabled: "true", membership: 1 },
    });
    expect(features.web3.enabled).toBe(false);
    expect(features.web3.membership).toBe(false);
  });

  it("非对象输入回落到全关", () => {
    for (const value of [null, undefined, 42, "nope", [], {}]) {
      expect(normalizeFeatures(value)).toEqual(FEATURES_OFF);
    }
  });
});

describe("fetchFeatures", () => {
  it("请求 /api/features 并解析", async () => {
    fetchMock.mockResolvedValue(jsonResponse(FULL_ON));

    const features = await fetchFeatures();

    expect(features.web3.enabled).toBe(true);
    expect(fetchMock).toHaveBeenCalledWith(
      expect.stringContaining("/api/features"),
      expect.objectContaining({ cache: "no-store" }),
    );
  });

  it("非 200 抛错（让调用方决定降级）", async () => {
    fetchMock.mockResolvedValue(jsonResponse({}, 503));
    await expect(fetchFeatures()).rejects.toThrow(/503/);
  });
});

describe("loadFeatures", () => {
  it("成功时写入缓存", async () => {
    fetchMock.mockResolvedValue(jsonResponse(FULL_ON));

    const features = await loadFeatures();

    expect(features?.web3.enabled).toBe(true);
    expect(readCachedFeatures()).toEqual(FULL_ON);
  });

  it("失败时返回 null 而不是抛错，并保持没有缓存", async () => {
    fetchMock.mockRejectedValue(new Error("network down"));

    await expect(loadFeatures()).resolves.toBeNull();
    expect(readCachedFeatures()).toBeNull();
  });
});

describe("缓存", () => {
  it("能读回上一次的结果", () => {
    window.localStorage.setItem("roselet:features:v1", JSON.stringify(FULL_ON));
    expect(readCachedFeatures()).toEqual(FULL_ON);
  });

  it("缓存被写坏时当作没有，而不是让整站崩掉", () => {
    window.localStorage.setItem("roselet:features:v1", "{not json");
    expect(readCachedFeatures()).toBeNull();
  });

  it("clearFeaturesCache 之后读不到", () => {
    window.localStorage.setItem("roselet:features:v1", JSON.stringify(FULL_ON));
    clearFeaturesCache();
    expect(readCachedFeatures()).toBeNull();
  });
});
