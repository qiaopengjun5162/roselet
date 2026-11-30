import { fireEvent, render, screen } from "@testing-library/react";
import "@testing-library/jest-dom";

let store: unknown = null;
const mockLogout = jest.fn();

jest.mock("next/navigation", () => ({
  useRouter: () => ({ push: jest.fn() }),
}));

jest.mock("@/lib/wallet", () => ({
  connectSolanaWallet: jest.fn(),
  listSolanaWalletOptions: () => [],
  onSolanaWalletsChanged: () => () => {},
}));

jest.mock("@/lib/api", () => ({
  getUser: () => store,
  setUser: (user: unknown) => {
    store = user;
  },
  setToken: jest.fn(),
  setRefreshToken: jest.fn(),
  logout: () => {
    mockLogout();
    store = null;
  },
  requestWalletChallenge: jest.fn(),
  verifyWalletLogin: jest.fn(),
}));

import { MembershipProvider } from "@/app/membership-context";

// 部署开关：默认全开，关闭态单独改。
const ALL_ON = {
  enabled: true,
  membership: true,
  onchain: true,
  nft: true,
  ipfs: true,
  aleo: true,
};
let mockWeb3 = { ...ALL_ON };
jest.mock("@/app/features-context", () => ({
  useWeb3Features: () => mockWeb3,
  useFeatures: () => ({
    features: { web3: mockWeb3 },
    ready: true,
    refresh: () => {},
  }),
}));

import MembershipPage from "../page";

const ADDRESS = "5FHwkrdxntdK24hgQU8qgBjn35Y1zwhz1GZwCkP2UJnM";

function renderPage() {
  return render(
    <MembershipProvider>
      <MembershipPage />
    </MembershipProvider>,
  );
}

describe("MembershipPage", () => {
  beforeEach(() => {
    jest.clearAllMocks();
    store = null;
    mockWeb3 = { ...ALL_ON };
    window.localStorage.clear();
  });

  it("未登录时给出两条登录路径", () => {
    renderPage();
    expect(screen.getByText("会员中心")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "钱包登录 · 开通会员" })).toHaveAttribute(
      "href",
      "/login?mode=wallet",
    );
    expect(screen.getByRole("link", { name: "用昵称登录" })).toHaveAttribute(
      "href",
      "/login",
    );
  });

  it("已登录但没绑钱包时提示绑定", () => {
    store = {
      id: "u1",
      nickname: "alice",
      created_at: new Date().toISOString(),
      wallet_address: null,
    };
    renderPage();
    expect(screen.getByText("绑定钱包，开通会员")).toBeInTheDocument();
    expect(screen.getByText(/未检测到 Solana 钱包/)).toBeInTheDocument();
  });

  it("会员展示绑定地址、加入时间与会员功能", () => {
    store = {
      id: "u1",
      nickname: "alice",
      created_at: new Date().toISOString(),
      wallet_address: ADDRESS,
      member_since: "2026-11-25T00:00:00Z",
    };
    renderPage();

    expect(screen.getByText("已开通会员")).toBeInTheDocument();
    expect(screen.getByText(/5FHwkr…UJnM/)).toBeInTheDocument();
    expect(screen.getByText("2026/11/25")).toBeInTheDocument();
    expect(screen.getByText("玫瑰上链存证")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "打开上链面板" })).toBeInTheDocument();
  });

  it("会员可以进入会员版浏览（不弹上链面板）", () => {
    store = {
      id: "u1",
      nickname: "alice",
      created_at: new Date().toISOString(),
      wallet_address: ADDRESS,
      member_since: "2026-11-25T00:00:00Z",
    };
    renderPage();

    fireEvent.click(screen.getByRole("button", { name: "进入会员版浏览" }));
    expect(
      screen.queryByRole("button", { name: "进入会员版浏览" }),
    ).not.toBeInTheDocument();
  });

  it("退出登录会清空账号状态", () => {
    store = {
      id: "u1",
      nickname: "alice",
      created_at: new Date().toISOString(),
      wallet_address: ADDRESS,
      member_since: "2026-11-25T00:00:00Z",
    };
    renderPage();

    fireEvent.click(screen.getByRole("button", { name: "退出登录" }));
    expect(mockLogout).toHaveBeenCalledTimes(1);
  });

  it("角色：Web3 关闭时直接访问也给出说明，而不是 404 或空页", () => {
    mockWeb3 = { ...ALL_ON, enabled: false };
    renderPage();

    expect(screen.getByText("会员功能暂未开放")).toBeInTheDocument();
    // 主流程的出口必须在：不能让人停在一个只剩说明的页面。
    expect(screen.getByRole("link", { name: "去花圃看看" })).toHaveAttribute(
      "href",
      "/garden",
    );
    expect(screen.getByRole("link", { name: "种一朵玫瑰" })).toHaveAttribute(
      "href",
      "/plant",
    );
    // 会员中心的内容一个都不该出现。
    expect(screen.queryByText("会员中心")).not.toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "钱包登录 · 开通会员" })).not.toBeInTheDocument();
  });
});
