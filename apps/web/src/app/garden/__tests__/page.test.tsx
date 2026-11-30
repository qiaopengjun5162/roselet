import { act, render, screen, waitFor, fireEvent } from "@testing-library/react";
import "@testing-library/jest-dom";

jest.mock("next/navigation", () => ({
  useRouter: () => ({ push: jest.fn() }),
}));

jest.mock("@/components/rose-card", () => ({
  RoseCard: ({ rose }: { rose: { gratitude?: string; nickname?: string } }) => (
    <div>{rose.gratitude && <span>{rose.gratitude}</span>}{rose.nickname && <span>{rose.nickname}</span>}</div>
  ),
}));

jest.mock("next/link", () =>
  function Link({ children, href }: { children: React.ReactNode; href: string }) {
    return <a href={href}>{children}</a>;
  }
);

const mockGetGarden = jest.fn().mockResolvedValue({ data: [], total: 0, page: 1, per_page: 20 });
const mockGetToken = jest.fn().mockReturnValue(null);
jest.mock("@/lib/api", () => ({
  getGarden: (...args: unknown[]) => mockGetGarden(...args),
  getToken: () => mockGetToken(),
}));

const mockLoadGardenCache = jest.fn().mockResolvedValue(null);
jest.mock("@/lib/garden-cache", () => ({ loadGardenCache: mockLoadGardenCache }));

const mockConnectGardenWs = jest.fn();
jest.mock("@/lib/ws", () => ({ connectGardenWs: mockConnectGardenWs }));
const mockPlayNotify = jest.fn();
jest.mock("@/lib/sound", () => ({ playNotify: mockPlayNotify }));

import GardenPage from "../page";

beforeEach(() => {
  jest.clearAllMocks();
  mockGetToken.mockReturnValue(null);
  mockGetGarden.mockResolvedValue({ data: [], total: 0, page: 1, per_page: 20 });
  mockLoadGardenCache.mockResolvedValue(null);
  mockConnectGardenWs.mockReturnValue(() => {});
});

describe("GardenPage", () => {
  it("shows loading state", () => {
    render(<GardenPage />);
    expect(screen.getByText("加载中...")).toBeInTheDocument();
  });

  it("shows empty state after load", async () => {
    render(<GardenPage />);
    await waitFor(() => {
      expect(screen.getByText("花圃还是空的，去种一朵花吧")).toBeInTheDocument();
    });
  });

  // 空花圃是新用户最可能落地的第一屏：只留一句话等于把他推回首页重新找入口。
  it("空花圃直接给出种花入口", async () => {
    render(<GardenPage />);
    await waitFor(() => {
      expect(screen.getByRole("link", { name: "种第一朵玫瑰" })).toHaveAttribute(
        "href",
        "/plant",
      );
    });
  });

  it("displays roses from API", async () => {
    mockGetGarden.mockResolvedValue({ data: [{ id: "1", color: "red", gratitude: "感恩社区", is_private: false }], total: 1, page: 1, per_page: 20 });
    render(<GardenPage />);
    await waitFor(() => {
      expect(screen.getByText("感恩社区")).toBeInTheDocument();
    });
  });

  it("hydrates from IndexedDB cache before network result", async () => {
    mockLoadGardenCache.mockResolvedValue({
      roses: [{ id: "cached", color: "yellow", gratitude: "缓存玫瑰", is_private: false }],
      total: 1,
      page: 1,
      filter: "",
      updated_at: "2026-06-06T00:00:00Z",
    });
    mockGetGarden.mockReturnValue(new Promise(() => {}));
    render(<GardenPage />);
    await waitFor(() => {
      expect(screen.getByText("缓存玫瑰")).toBeInTheDocument();
    });
  });

  it("keeps cached roses visible when refresh fails", async () => {
    mockLoadGardenCache.mockResolvedValue({
      roses: [{ id: "cached", color: "yellow", gratitude: "缓存玫瑰", is_private: false }],
      total: 1,
      page: 1,
      filter: "",
      updated_at: "2026-06-06T00:00:00Z",
    });
    mockGetGarden.mockRejectedValue(new Error("boom"));

    render(<GardenPage />);

    await waitFor(() => {
      expect(screen.getByText("缓存玫瑰")).toBeInTheDocument();
    });
    await waitFor(() => {
      expect(screen.getByText("加载花圃失败，先看看上次缓存的花圃吧")).toBeInTheDocument();
    });
    expect(screen.queryByText("花圃还是空的，去种一朵花吧")).not.toBeInTheDocument();
  });

  it("calls getGarden with color filter", async () => {
    render(<GardenPage />);
    await waitFor(() => expect(screen.queryByText("加载中...")).not.toBeInTheDocument());
    fireEvent.click(screen.getByText("红玫瑰"));
    await waitFor(() => {
      expect(mockGetGarden).toHaveBeenCalledWith(1, 20, "red");
    });
  });

  it("appends roses received from WebSocket", async () => {
    let onRose: ((rose: { id: string; color: string; gratitude: string; is_private: boolean }) => void) | null = null;
    mockConnectGardenWs.mockImplementation((callback: typeof onRose) => {
      onRose = callback;
      return () => {};
    });

    render(<GardenPage />);
    await waitFor(() => expect(screen.queryByText("加载中...")).not.toBeInTheDocument());
    act(() => {
      onRose?.({ id: "ws-1", color: "white", gratitude: "实时玫瑰", is_private: false });
    });

    expect(screen.getByText("实时玫瑰")).toBeInTheDocument();
    expect(mockPlayNotify).toHaveBeenCalled();
  });

  it("loads more roses", async () => {
    mockGetGarden
      .mockResolvedValueOnce({
        data: [{ id: "1", color: "red", gratitude: "第一页", is_private: false }],
        total: 21,
        page: 1,
        per_page: 20,
      })
      .mockResolvedValueOnce({
        data: [{ id: "2", color: "yellow", gratitude: "第二页", is_private: false }],
        total: 21,
        page: 2,
        per_page: 20,
      });

    render(<GardenPage />);
    await waitFor(() => expect(screen.getByText("第一页")).toBeInTheDocument());
    fireEvent.click(screen.getByText("加载更多"));

    await waitFor(() => expect(screen.getByText("第二页")).toBeInTheDocument());
    expect(mockGetGarden).toHaveBeenCalledWith(2, 20, undefined);
  });

  it("登录后顶部给「这一周」入口，未登录不给", async () => {
    mockGetToken.mockReturnValue("jwt-token");
    const first = render(<GardenPage />);
    expect(await screen.findByTestId("week-entry")).toBeInTheDocument();
    first.unmount();

    mockGetToken.mockReturnValue(null);
    render(<GardenPage />);
    await waitFor(() => expect(screen.getByText("花圃还是空的，去种一朵花吧")).toBeInTheDocument());
    expect(screen.queryByTestId("week-entry")).toBeNull();
  });
});
