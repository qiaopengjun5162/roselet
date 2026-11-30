import Link from "next/link";
import { LockKeyhole } from "lucide-react";
import { TipTicker } from "@/components/tip-ticker";
import { ActivityFeed } from "@/components/activity-feed";
import { MemberOnly } from "@/components/member-only";
import { WeekNudge } from "@/components/week-nudge";
import { PRODUCT_ONE_LINER_ZH, PRODUCT_ORIGIN_ZH, PRODUCT_PLAIN_ZH, PRODUCT_TAGLINE_ZH } from "@roselet/core";

export default function Home() {
  return (
    // 不要用 h-full + justify-center：首页比手机屏高时，flex 居中会把顶部
    // 顶到可视区上方，而滚动容器的 scrollTop 不能为负，于是顶上那朵玫瑰
    // 就永远看不到了（390×667 实测被裁掉 47px）。改成 min-h-full + m-auto：
    // 装得下才居中，装不下就从顶部开始排、正常往下滚。
    <main className="relative min-h-full flex flex-col items-center p-6 z-10">
      {/* 中央光晕 */}
      <div className="absolute top-1/3 left-1/2 -translate-x-1/2 -translate-y-1/2 w-[500px] h-[500px] rounded-full bg-rose-500/8 blur-3xl pointer-events-none" />

      {/* 手机端行距收紧到 24px（桌面仍 40px）：纸条改成可换行后会多占约 32px，
          这里恰好把它抵消，避免第三块说明卡被切掉更多。 */}
      <div className="max-w-2xl w-full text-center space-y-6 md:space-y-10 m-auto">
        {/* 标题 */}
        <div className="space-y-3">
          <div className="text-7xl" style={{filter: "drop-shadow(0 0 24px rgba(244,63,94,0.7))"}}>🌹</div>
          <h1 className="text-5xl font-bold font-brush text-transparent font-[KaiTi],楷体,serif bg-clip-text bg-gradient-to-r from-rose-300 via-pink-200 to-purple-300">
            Roselet
          </h1>
          {/* 初心标语：项目最开始就想说的那句话 */}
          <p className="text-2xl md:text-3xl font-brush tracking-[0.08em] text-rose-200/90" data-testid="product-tagline">
            {PRODUCT_TAGLINE_ZH}
          </p>
          <p className="text-lg md:text-xl tracking-[0.06em] font-bold text-transparent bg-clip-text bg-gradient-to-r from-amber-200 via-rose-200 to-amber-100 drop-shadow-[0_0_30px_rgba(244,63,94,0.15)]">{PRODUCT_ONE_LINER_ZH}</p>
        </div>

        {/* 主按钮紧跟产品一句话：390px 手机上三块说明卡会纵向堆叠，把按钮
            挤到折叠线以下 —— 没耐心的人打开看不到入口就走了。说明卡下移，
            按钮本身和文案都不改。 */}
        <div className="flex gap-4 justify-center">
          <Link href="/plant">
            <button className="px-8 py-3 rounded-full font-semibold text-sm bg-gradient-to-r from-rose-500 to-pink-500 text-white shadow-lg shadow-rose-500/30 hover:shadow-rose-500/50 hover:-translate-y-0.5 transition-all">
              种一朵玫瑰
            </button>
          </Link>
          <Link href="/garden">
            <button className="px-8 py-3 rounded-full font-semibold text-sm glass-card text-slate-200 hover:-translate-y-0.5 transition-all">
              参观花圃
            </button>
          </Link>
        </div>

        {/* 「一周后回来」的落点：只有真的满 7 天才出现，未满时是空的。 */}
        <WeekNudge />

        <TipTicker context="home" />
        <ActivityFeed />

        {/* 第一次来的人未必知道这里是什么：先用一句大白话讲清动作，再给三块卡片。
            放在主按钮之后，免得把 CTA 挤到手机折叠线以下（见上方注释）。 */}
        <section className="space-y-2" data-testid="home-explainer">
          <p className="text-base md:text-lg leading-relaxed text-slate-300">
            {PRODUCT_PLAIN_ZH}
          </p>
          <p className="text-xs md:text-sm text-slate-500">{PRODUCT_ORIGIN_ZH}</p>
        </section>

        {/* 三块说明 */}
        <div className="grid gap-4 md:grid-cols-3">
          <div className="glass-card p-5 space-y-2 glow-gratitude">
            <div className="text-3xl">🌹</div>
            <h3 className="font-semibold text-yellow-300">玫瑰</h3>
            <p className="text-sm text-slate-400 leading-relaxed">这周让你感到幸福或感恩的事情是什么？</p>
          </div>
          <div className="glass-card p-5 space-y-2 glow-hope">
            <div className="text-3xl">🌱</div>
            <h3 className="font-semibold text-fuchsia-300">花苞</h3>
            <p className="text-sm text-slate-400 leading-relaxed">你现在有什么期待的事情，或新灵感想实现？</p>
          </div>
          <div className="glass-card p-5 space-y-2 glow-anxiety">
            <div className="text-3xl">🌵</div>
            <h3 className="font-semibold text-sky-300">尖刺</h3>
            <p className="text-sm text-slate-400 leading-relaxed">有什么让你感到焦虑或需要帮助的事情？</p>
          </div>
        </div>

        {/* Web3 入口：普通界面零痕迹，只有切换到会员版才出现；
            Aleo 单独关掉时这一行也不在。 */}
        <MemberOnly requires="aleo">
          <Link
            href="/private-vault"
            className="inline-flex items-center gap-1.5 text-sm text-emerald-300 hover:text-emerald-200"
          >
            <LockKeyhole className="size-4" aria-hidden="true" />
            使用 Aleo 私密 Vault
          </Link>
        </MemberOnly>
      </div>
    </main>
  );
}
