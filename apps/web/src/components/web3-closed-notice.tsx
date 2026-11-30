"use client";

import Link from "next/link";

/**
 * Web3 被关掉时，直接访问那些页面的兜底。
 *
 * 为什么不是 404：这些地址可能出现在收藏夹、聊天记录、旧分享链接里。冷不丁
 * 给一个 404 会让人以为站点坏了；说清楚「这一层还没开，账号和玫瑰都还在」
 * 才是真的信息。主流程的入口一直在。
 */
export function Web3ClosedNotice({
  eyebrow = "Membership",
  title = "会员功能暂未开放",
  description = "这个站点目前只开放了种花和花圃。钱包登录、上链存证、NFT 这些属于另一层功能，等它准备好再打开。",
}: {
  eyebrow?: string;
  title?: string;
  description?: string;
}) {
  return (
    <main className="relative z-10 mx-auto max-w-xl px-4 py-16">
      <section className="rounded-2xl border border-white/10 bg-[#0f081e]/90 p-6 backdrop-blur-xl">
        <p className="text-xs uppercase tracking-[0.2em] text-slate-500">{eyebrow}</p>
        <h1 className="mt-1 text-xl font-semibold text-slate-100">{title}</h1>
        <p className="mt-3 text-sm leading-6 text-slate-400">{description}</p>
        <p className="mt-2 text-sm leading-6 text-slate-400">
          你的账号和已经种下的玫瑰都不受影响——起个昵称就能继续用。
        </p>
        <div className="mt-6 flex flex-wrap gap-3">
          <Link
            href="/garden"
            className="rounded-lg border border-rose-500/30 bg-rose-500/20 px-4 py-2 text-sm font-medium text-rose-200 hover:bg-rose-500/30"
          >
            去花圃看看
          </Link>
          <Link
            href="/plant"
            className="rounded-lg border border-white/15 px-4 py-2 text-sm text-slate-300 hover:bg-white/5"
          >
            种一朵玫瑰
          </Link>
        </div>
      </section>
    </main>
  );
}
