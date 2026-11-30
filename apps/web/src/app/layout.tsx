import type { Metadata } from "next";
import Link from "next/link";
import { Nav } from "@/components/nav";
import { FeaturesProvider } from "@/app/features-context";
import { MembershipProvider } from "@/app/membership-context";
import { AccountRefresh } from "@/components/account-refresh";
import { MembershipPanel } from "@/components/membership-panel";
import { MembershipBanner } from "@/components/membership-banner";
import { CyberBackground } from "@/components/cyber-background";
import { DayNightBackground } from "@/components/day-night-bg";
import { PRODUCT_TAGLINE_ZH } from "@roselet/core";
import { FallingPetals } from "@/components/falling-petals";
import { RoseClickBloom } from "@/components/rose-click-bloom";
import "./globals.css";

export const metadata: Metadata = {
  title: `Roselet - ${PRODUCT_TAGLINE_ZH}`,
  description: "社区破冰互动：种下玫瑰（感恩）、花苞（期待）、尖刺（焦虑），形成社区花圃",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html
      lang="zh-CN"
      className="h-full antialiased overscroll-none overflow-hidden"
      suppressHydrationWarning
    >
      <body className="h-[100dvh] w-screen flex flex-col overflow-hidden overscroll-none" suppressHydrationWarning>
        {/* FeaturesProvider 必须在 MembershipProvider 外面：会员相关的自动重连、
            钱包列表、面板渲染都要先知道这个部署有没有 Web3。 */}
        <FeaturesProvider>
          <MembershipProvider>
            <AccountRefresh />
            <DayNightBackground />
            <CyberBackground />
            <FallingPetals />
            <RoseClickBloom />
            <header className="sticky top-0 z-50 backdrop-blur-2xl" style={{background:"linear-gradient(135deg, rgba(15,8,30,0.92) 0%, rgba(40,12,30,0.88) 50%, rgba(15,8,30,0.92) 100%)",borderBottom:"1px solid rgba(244,63,94,0.15)",boxShadow:"0 1px 20px rgba(244,63,94,0.06)"}}>
              <div className="max-w-4xl mx-auto px-3 sm:px-5 h-14 flex items-center justify-between">
                <Link href="/" className="shrink-0 whitespace-nowrap text-base sm:text-xl font-bold text-rose-300 tracking-[0.1em] sm:tracking-[0.15em]" style={{fontFamily:"Ma Shan Zheng, STXingkai, KaiTi, cursive"}}>
                  玫 · 瑰 · 源
                </Link>
                <Nav />
              </div>
            </header>
            <MembershipBanner />
            <main className="flex-1 overflow-y-auto">{children}</main>
            <MembershipPanel />
          </MembershipProvider>
        </FeaturesProvider>
      </body>
    </html>
  );
}
