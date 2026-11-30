import { render, waitFor } from "@testing-library/react";
import "@testing-library/jest-dom";

const mockGetToken = jest.fn<string | null, []>();
const mockGetUserProfile = jest.fn();
const mockSetUser = jest.fn();

jest.mock("@/lib/api", () => ({
  getToken: () => mockGetToken(),
  getUserProfile: () => mockGetUserProfile(),
  setUser: (user: unknown) => mockSetUser(user),
}));

import { AccountRefresh } from "../account-refresh";

const SERVER_USER = {
  id: "11111111-1111-1111-1111-111111111111",
  nickname: "只在这台机器上叫这个名字",
  created_at: "2026-01-01T00:00:00Z",
  wallet_address: null,
  member_since: null,
};

/** Listen for the event the rest of the app uses to re-read the account. */
function watchAuthChange() {
  const spy = jest.fn();
  window.addEventListener("auth-change", spy);
  return { spy, stop: () => window.removeEventListener("auth-change", spy) };
}

beforeEach(() => {
  jest.clearAllMocks();
});

describe("AccountRefresh", () => {
  it("匿名访问不额外打接口", async () => {
    mockGetToken.mockReturnValue(null);

    render(<AccountRefresh />);

    await waitFor(() => expect(mockGetToken).toHaveBeenCalled());
    expect(mockGetUserProfile).not.toHaveBeenCalled();
  });

  it("登录后用服务端账号覆盖本地快照", async () => {
    mockGetToken.mockReturnValue("token");
    mockGetUserProfile.mockResolvedValue({ user: SERVER_USER, total_roses: 0 });
    const { spy, stop } = watchAuthChange();

    render(<AccountRefresh />);

    await waitFor(() => expect(mockSetUser).toHaveBeenCalledWith(SERVER_USER));
    expect(spy).toHaveBeenCalled();
    stop();
  });

  it("网络抖动时保留本地快照，不把用户踢下线", async () => {
    // Token still present after the failure ⇒ the session is alive, the request
    // just did not land. Dropping the cached account here would sign people out
    // every time a phone switches network.
    mockGetToken.mockReturnValue("token");
    mockGetUserProfile.mockRejectedValue(new Error("Failed to fetch profile"));
    const { spy, stop } = watchAuthChange();

    render(<AccountRefresh />);

    await waitFor(() => expect(mockGetUserProfile).toHaveBeenCalled());
    expect(mockSetUser).not.toHaveBeenCalled();
    expect(spy).not.toHaveBeenCalled();
    stop();
  });

  it("会话已失效时通知 UI 收起登录态", async () => {
    // `authFetch` clears the token when a 401 cannot be refreshed, so a missing
    // token after the failure is the signal that the account is gone.
    mockGetToken.mockReturnValueOnce("token").mockReturnValue(null);
    mockGetUserProfile.mockRejectedValue(new Error("Failed to fetch profile"));
    const { spy, stop } = watchAuthChange();

    render(<AccountRefresh />);

    await waitFor(() => expect(spy).toHaveBeenCalled());
    stop();
  });
});
