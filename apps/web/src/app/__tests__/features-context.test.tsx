import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import "@testing-library/jest-dom";

import { FeaturesProvider, useFeatures, useWeb3Features } from "../features-context";

const fetchMock = jest.fn();

function jsonResponse(body: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
  } as Response;
}

const ON = {
  web3: {
    enabled: true,
    membership: true,
    onchain: true,
    nft: true,
    ipfs: true,
    aleo: true,
  },
};

const OFF = {
  web3: {
    enabled: false,
    membership: false,
    onchain: false,
    nft: false,
    ipfs: false,
    aleo: false,
  },
};

beforeAll(() => {
  (globalThis as unknown as { fetch: unknown }).fetch = fetchMock;
});

afterAll(() => {
  delete (globalThis as unknown as { fetch?: unknown }).fetch;
});

beforeEach(() => {
  fetchMock.mockReset();
  window.localStorage.clear();
});

/** 把 Context 的四个可见输出摊平，方便断言。 */
function Probe() {
  const { features, ready, refresh } = useFeatures();
  const web3 = useWeb3Features();
  return (
    <>
      <span data-testid="enabled">{String(web3.enabled)}</span>
      <span data-testid="nft">{String(features.web3.nft)}</span>
      <span data-testid="ready">{String(ready)}</span>
      <button onClick={refresh}>refresh</button>
    </>
  );
}

describe("FeaturesProvider", () => {
  it("拉到答案后下发给子组件并置 ready", async () => {
    fetchMock.mockResolvedValue(jsonResponse(ON));
    render(
      <FeaturesProvider>
        <Probe />
      </FeaturesProvider>,
    );

    await waitFor(() =>
      expect(screen.getByTestId("ready")).toHaveTextContent("true"),
    );
    expect(screen.getByTestId("enabled")).toHaveTextContent("true");
    expect(screen.getByTestId("nft")).toHaveTextContent("true");
  });

  it("请求失败时按关闭处理，而不是留着缓存里的旧答案", async () => {
    // 开源项目里最常见的部署事故：后端换了、地址写错了，前端还在拿上一次
    // 的成功响应展示会员入口。宁可少一个入口，也不要留一个点进去 503 的按钮。
    window.localStorage.setItem("roselet:features:v1", JSON.stringify(ON));
    fetchMock.mockRejectedValue(new Error("network down"));

    render(
      <FeaturesProvider>
        <Probe />
      </FeaturesProvider>,
    );

    await waitFor(() =>
      expect(screen.getByTestId("ready")).toHaveTextContent("true"),
    );
    expect(screen.getByTestId("enabled")).toHaveTextContent("false");
  });

  it("请求还没回来时先用缓存占位，减少首屏闪动", async () => {
    window.localStorage.setItem("roselet:features:v1", JSON.stringify(ON));
    // 永不 resolve：模拟慢网络，此时只能看到缓存。
    fetchMock.mockReturnValue(new Promise(() => {}));

    render(
      <FeaturesProvider>
        <Probe />
      </FeaturesProvider>,
    );

    await waitFor(() =>
      expect(screen.getByTestId("enabled")).toHaveTextContent("true"),
    );
    // 还没问到后端，所以 ready 仍是 false（页面据此决定是否显示「暂未开放」）。
    expect(screen.getByTestId("ready")).toHaveTextContent("false");
  });

  it("refresh 会重新问一次（部署切换开关后不用刷新页面）", async () => {
    fetchMock
      .mockResolvedValueOnce(jsonResponse(OFF))
      .mockResolvedValueOnce(jsonResponse(ON));

    render(
      <FeaturesProvider>
        <Probe />
      </FeaturesProvider>,
    );

    await waitFor(() =>
      expect(screen.getByTestId("ready")).toHaveTextContent("true"),
    );
    expect(screen.getByTestId("enabled")).toHaveTextContent("false");

    fireEvent.click(screen.getByText("refresh"));

    await waitFor(() =>
      expect(screen.getByTestId("enabled")).toHaveTextContent("true"),
    );
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });
});

describe("useFeatures 的兜底", () => {
  it("没有 Provider 时按全开处理，并保持 ready", () => {
    // 隔离渲染（单测、Storybook）没有部署上下文，组件应保持原有行为。
    // 生产布局永远包了 Provider，所以这条兜底不会让线上多露出入口。
    render(<Probe />);

    expect(screen.getByTestId("enabled")).toHaveTextContent("true");
    expect(screen.getByTestId("nft")).toHaveTextContent("true");
    expect(screen.getByTestId("ready")).toHaveTextContent("true");

    // 兜底的 refresh 是空操作：调用它不该抛错，也不该触发请求。
    fireEvent.click(screen.getByText("refresh"));
    expect(fetchMock).not.toHaveBeenCalled();
  });
});
