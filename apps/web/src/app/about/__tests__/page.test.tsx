import { render, screen } from "@testing-library/react";
import "@testing-library/jest-dom";

jest.mock("next/link", () => {
  return function MockLink({
    href,
    children,
    ...props
  }: React.AnchorHTMLAttributes<HTMLAnchorElement> & { href: string }) {
    return (
      <a href={href} {...props}>
        {children}
      </a>
    );
  };
});

jest.mock("@/components/about-health", () => ({
  AboutHealth: () => <div data-testid="about-health" />,
}));
jest.mock("@/components/feedback-bottle", () => ({
  FeedbackBottle: () => <div data-testid="feedback-bottle" />,
}));
jest.mock("@/components/star-bottle", () => ({
  StarBottle: ({ children }: { children: React.ReactNode }) => <section>{children}</section>,
}));
jest.mock("@/components/star-particles", () => ({
  StarParticles: () => <div data-testid="star-particles" />,
}));
jest.mock("@/components/silent-error-boundary", () => ({
  SilentErrorBoundary: ({ children }: { children: React.ReactNode }) => <>{children}</>,
}));
jest.mock("@/lib/version", () => ({
  getAppVersionInfo: jest.fn(),
}));

const { getAppVersionInfo } = require("@/lib/version") as {
  getAppVersionInfo: jest.Mock;
};

import AboutPage from "../page";
import { PRODUCT_PLAIN_ZH } from "@roselet/core";

describe("AboutPage", () => {
  beforeEach(() => {
    jest.clearAllMocks();
    getAppVersionInfo.mockReturnValue({
      version: "v0.2.0",
      commit: "76738cb",
      buildTime: "2026-06-25T10:00:00Z",
      releaseNotesUrl: "https://github.com/qiaopengjun5162/roselet/releases/tag/v0.2.0",
    });
  });

  it("renders app version metadata and release notes link", () => {
    render(<AboutPage />);

    expect(screen.getByText("当前版本")).toBeInTheDocument();
    expect(screen.getByText("Roselet v0.2.0")).toBeInTheDocument();
    expect(screen.getByText(/76738cb/)).toBeInTheDocument();
    expect(screen.getByText(/2026-06-25T10:00:00Z/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "查看本次更新" })).toHaveAttribute(
      "href",
      "https://github.com/qiaopengjun5162/roselet/releases/tag/v0.2.0"
    );
  });

  // 导航里叫「关于」，页标题却写「留言」，用户找不到产品介绍在哪。
  it("标题是「关于」，并直接说明这是什么", () => {
    render(<AboutPage />);
    expect(screen.getByRole("heading", { level: 1, name: "关于" })).toBeInTheDocument();
    expect(screen.getByText(PRODUCT_PLAIN_ZH)).toBeInTheDocument();
  });

  it("hides release notes link when release URL is absent", () => {    getAppVersionInfo.mockReturnValue({
      version: "dev",
      commit: "unknown",
      buildTime: null,
      releaseNotesUrl: null,
    });

    render(<AboutPage />);

    expect(screen.getByText("Roselet dev")).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "查看本次更新" })).not.toBeInTheDocument();
  });
});
