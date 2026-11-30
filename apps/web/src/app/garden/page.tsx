"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import { RoseCard } from "@/components/rose-card";
import { WeekEntryCard } from "@/components/week-entry-card";
import { getGarden, getToken, type Rose } from "@/lib/api";
import { loadGardenCache } from "@/lib/garden-cache";
import { connectGardenWs } from "@/lib/ws";
import { playNotify } from "@/lib/sound";
import { colorOptionsFallback } from "@roselet/core";

// 「全部」是 UI 专属筛选项；其余颜色来自 @roselet/core，与 Rust WASM
// `color_options` 同源。crates/recommend/src/contract.rs 守卫本文件不复制文案。
const FILTERS = [
  { value: "", label: "全部" },
  ...colorOptionsFallback().map((meta) => ({ value: meta.id, label: meta.label })),
];

export default function GardenPage() {
  const [roses, setRoses] = useState<Rose[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [filter, setFilter] = useState("");
  const [page, setPage] = useState(1);
  // 花圃是公开页，未登录也能看；「这一周」只对登录用户有意义。
  // 放在 effect 里读 localStorage，避免服务端渲染和客户端首帧不一致。
  const [loggedIn, setLoggedIn] = useState(false);

  useEffect(() => {
    setLoggedIn(!!getToken());
  }, []);

  useEffect(() => {
    loadGardenCache().then((cache) => {
      if (!cache || cache.filter || cache.roses.length === 0) return;
      setRoses(cache.roses);
      setTotal(cache.total);
      setPage(cache.page);
      setLoading(false);
    });
  }, []);

function loadRoses(pageNum: number, color?: string) {
    setLoading(true);
    setError("");
    getGarden(pageNum, 20, color)
      .then((res) => {
        if (pageNum === 1) setRoses(res.data); else setRoses((prev) => [...prev, ...res.data]);
        setTotal(res.total);
        setPage(res.page);
      })
      .catch(() => setError("加载花圃失败"))
      .finally(() => setLoading(false));
  }

  useEffect(() => { loadRoses(1, filter || undefined); }, [filter]);

  useEffect(() => {
    const disconnect = connectGardenWs((rose) => {
      setRoses((prev) => [rose, ...prev]);
      setTotal((t) => t + 1);
      playNotify();
    });
    return disconnect;
  }, []);

  return (
    <main className="relative h-full px-4 pb-4 pt-24 z-10">
      <div className="max-w-4xl mx-auto space-y-6">
        <div className="flex gap-2 mt-6">
          {FILTERS.map((opt) => (
            <button
              key={opt.value}
              onClick={() => { setFilter(opt.value); setPage(1); }}
              className={`px-4 py-1.5 rounded-full text-sm transition-all ${
                filter === opt.value
                  ? "bg-rose-600/20 border border-rose-500/40 text-rose-400"
                  : "bg-white/5 border border-white/10 text-slate-400 hover:border-white/20"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>

        {loggedIn && <WeekEntryCard />}

        {loading && roses.length === 0 ? (
          <p className="text-slate-500 text-center mt-20">加载中...</p>
        ) : error && roses.length === 0 ? (
          <p className="text-red-400 text-center mt-20">{error}</p>
        ) : roses.length === 0 ? (
          // 空花圃是新用户最可能落地的第一屏：只说「去种一朵」等于把他推回首页。
          // 直接给入口，并顺手说清这里将来会长出什么。
          <div className="mt-20 flex flex-col items-center gap-4 text-center">
            <p className="text-slate-500">花圃还是空的，去种一朵花吧</p>
            <Link href="/plant">
              <button className="rounded-full bg-gradient-to-r from-rose-500 to-pink-500 px-6 py-2.5 text-sm font-semibold text-white shadow-lg shadow-rose-500/30 transition-all hover:-translate-y-0.5">
                种第一朵玫瑰
              </button>
            </Link>
            <p className="max-w-sm text-xs leading-relaxed text-slate-600">
              种下之后，别人也能在这里看到它；点开一朵，能读到它背后那句话。
            </p>
          </div>
        ) : (
          <>
            {error && (
              <p className="text-amber-400 text-center text-sm">
                {error}，先看看上次缓存的花圃吧
              </p>
            )}
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {roses.map((rose) => <RoseCard key={rose.id} rose={rose} showNickname />)}
            </div>
            {page * 20 < total && (
              <div className="text-center pt-4">
                <button
                  onClick={() => loadRoses(page + 1, filter || undefined)}
                  className="px-6 py-2 rounded-full border border-white/10 text-slate-400 text-sm hover:border-white/20"
                >
                  加载更多
                </button>
              </div>
            )}
          </>
        )}
      </div>
    </main>
  );
}
