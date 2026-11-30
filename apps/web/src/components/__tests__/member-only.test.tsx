import { render, screen, fireEvent } from "@testing-library/react";
import "@testing-library/jest-dom";

// MembershipProvider 顶层会加载 lib/wallet；jsdom 下用最小桩替掉，
// 与 membership-panel.test.tsx 的做法一致。
jest.mock("@/lib/wallet", () => ({
  connectSolanaWallet: jest.fn(),
  listSolanaWalletOptions: () => [],
  onSolanaWalletsChanged: () => () => {},
}));

// 部署级开关。默认全开，让下面的用例继续描述「开着 Web3 的部署」；
// 关闭态单独改这个对象。
let mockWeb3 = {
  enabled: true,
  membership: true,
  onchain: true,
  nft: true,
  ipfs: true,
  aleo: true,
};
jest.mock("@/app/features-context", () => ({
  useWeb3Features: () => mockWeb3,
}));

import { MembershipProvider, useMembership } from "@/app/membership-context";
import { MemberOnly } from "../member-only";

function Controls() {
  const { openPanel, toggleMember } = useMembership();
  return (
    <>
      <button onClick={openPanel}>enter-member</button>
      <button onClick={toggleMember}>toggle-member</button>
    </>
  );
}

function renderGate() {
  return render(
    <MembershipProvider>
      <Controls />
      <MemberOnly>
        <div data-testid="web3">连接钱包 / 上链</div>
      </MemberOnly>
    </MembershipProvider>,
  );
}

/** Membership now comes from the stored account (server-verified). */
function seedMember() {
  window.localStorage.setItem(
    "user",
    JSON.stringify({
      id: "u1",
      nickname: "member",
      created_at: new Date().toISOString(),
      wallet_address: "5FHwkrdxntdK24hgQU8qgBjn35Y1zwhz1GZwCkP2UJnM",
      member_since: new Date().toISOString(),
    }),
  );
}

beforeEach(() => {
  window.localStorage.clear();
  mockWeb3 = {
    enabled: true,
    membership: true,
    onchain: true,
    nft: true,
    ipfs: true,
    aleo: true,
  };
});

describe("MemberOnly", () => {
  it("默认普通模式零 Web3 痕迹", () => {
    renderGate();
    expect(screen.queryByTestId("web3")).not.toBeInTheDocument();
  });

  it("非会员点开关不会解锁 Web3（前端开关不再是权限）", () => {
    renderGate();
    fireEvent.click(screen.getByText("toggle-member"));
    expect(screen.queryByTestId("web3")).not.toBeInTheDocument();
  });

  it("已绑定钱包的会员进入会员版后渲染 Web3 内容", () => {
    seedMember();
    renderGate();
    fireEvent.click(screen.getByText("enter-member"));
    expect(screen.getByTestId("web3")).toBeInTheDocument();
  });

  it("退出会员版后重新隐藏", () => {
    seedMember();
    renderGate();
    fireEvent.click(screen.getByText("enter-member"));
    expect(screen.getByTestId("web3")).toBeInTheDocument();
    fireEvent.click(screen.getByText("toggle-member"));
    expect(screen.queryByTestId("web3")).not.toBeInTheDocument();
  });

  it("没有 MembershipProvider 时静默隐藏（独立页面 / 单测安全）", () => {
    render(
      <MemberOnly>
        <div data-testid="web3">连接钱包 / 上链</div>
      </MemberOnly>,
    );
    expect(screen.queryByTestId("web3")).not.toBeInTheDocument();
  });
});

describe("MemberOnly · 部署开关", () => {
  it("WEB3_ENABLED 关闭时，会员也看不到任何 Web3 内容", () => {
    // 这是最关键的一条：会员身份不该绕过部署开关。服务端同样会拒绝对应
    // 接口（503），所以这不是「藏起来」而是「确实没有」。
    mockWeb3 = { ...mockWeb3, enabled: false };
    seedMember();
    renderGate();
    expect(screen.getByText("enter-member")).toBeInTheDocument();
    fireEvent.click(screen.getByText("enter-member"));
    expect(screen.queryByTestId("web3")).not.toBeInTheDocument();
  });

  it("单项能力关掉时只收走那一块", () => {
    mockWeb3 = { ...mockWeb3, nft: false };
    seedMember();
    render(
      <MembershipProvider>
        <Controls />
        <MemberOnly requires="nft">
          <div data-testid="nft">铸造 NFT</div>
        </MemberOnly>
        <MemberOnly requires="onchain">
          <div data-testid="onchain">上链存证</div>
        </MemberOnly>
      </MembershipProvider>,
    );
    fireEvent.click(screen.getByText("enter-member"));

    expect(screen.queryByTestId("nft")).not.toBeInTheDocument();
    expect(screen.getByTestId("onchain")).toBeInTheDocument();
  });

  it("requires 指定的能力开着时正常渲染", () => {
    seedMember();
    render(
      <MembershipProvider>
        <Controls />
        <MemberOnly requires="aleo">
          <div data-testid="aleo">私密 Vault</div>
        </MemberOnly>
      </MembershipProvider>,
    );
    fireEvent.click(screen.getByText("enter-member"));
    expect(screen.getByTestId("aleo")).toBeInTheDocument();
  });
});
