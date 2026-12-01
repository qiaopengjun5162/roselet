"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { LockKeyhole } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Fireworks } from "@/components/fireworks";
import { RosePlayer } from "@/components/rose-player";
import { MemberOnly } from "@/components/member-only";
import InteractiveRose from "@/components/interactive-rose";
import { PlantingGarden } from "@/components/planting-garden";
import {
  PLANTED_CONFIRMATION,
  PLANTED_CONFIRMATION_PRIVATE,
  PLANTED_TITLE,
  colorLabelFallback,
} from "@roselet/core";
import { COLORS, FIELD_CONFIG, type Field, type PlantFlow } from "./use-plant-flow";
import { HintModal, NicknameModal } from "./plant-modals";

export function ColorStep({ flow }: { flow: PlantFlow }) {
  return (
    <main className="relative min-h-full flex items-center justify-center p-4 z-10 pt-16">
      <div className="max-w-lg w-full space-y-8 my-auto">
        <div className="text-center space-y-2">
          <h2 className="text-xl font-bold text-rose-300">选择玫瑰的颜色</h2>
          <p className="text-slate-400">每种颜色代表不同的心情</p>
          {/* Web3 入口：普通界面零痕迹，只有切换到会员版才出现；
              部署关掉 Aleo 这一块时连这个链接都不渲染。 */}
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
        {(flow.recLoading || flow.rec) && (
          <div className="glass-card p-5 space-y-3">
            <p className="text-sm font-medium text-rose-300">智能推荐</p>
            {flow.recLoading ? (
              <p className="text-sm text-slate-400 animate-pulse">分析你的种花历史...</p>
            ) : flow.rec && (
              <>
                <div className="space-y-1">
                  <p className="text-sm font-medium text-purple-300">花语：{flow.rec.flower_language.title}</p>
                  <p className="text-xs text-slate-400">{flow.rec.flower_language.content}</p>
                </div>
                <div className="space-y-1">
                  <p className="text-sm font-medium text-green-300">试试：{flow.rec.theme.title}</p>
                  <p className="text-xs text-slate-400">{flow.rec.theme.content}</p>
                </div>
                <button
                  onClick={() => flow.pickColor(flow.rec!.color_suggestion.color)}
                  className="w-full text-left rounded-lg border border-rose-500/30 bg-rose-500/10 p-3 hover:bg-rose-500/20 transition-colors cursor-pointer"
                >
                  <p className="text-sm font-medium text-rose-300">推荐颜色：{colorLabelFallback(flow.rec.color_suggestion.color)}</p>
                  <p className="text-xs text-slate-400">{flow.rec.color_suggestion.reason}</p>
                </button>
              </>
            )}
          </div>
        )}

        <div className="grid grid-cols-3 gap-6">
          {COLORS.map((c) => (
            <button
              key={c.id}
              onClick={() => flow.pickColor(c.id)}
              className="p-8 rounded-2xl glass-card border-white/10 hover:border-rose-300/50 hover:scale-105 transition-all cursor-pointer"
            >
              <div className="text-5xl">{c.emoji}</div>
              <div className="mt-3 font-semibold text-lg text-slate-100">{c.label}</div>
            </button>
          ))}
        </div>
      </div>
    </main>
  );
}

// 颜色对应的霓虹光晕
const GLOW_MAP: Record<string, string> = {
  red: "rgba(244,63,94,0.8)",
  white: "rgba(226,232,240,0.7)",
  yellow: "rgba(234,179,8,0.8)",
};

export function SuccessStep({ flow }: { flow: PlantFlow }) {
  const router = useRouter();
  const glowColor = GLOW_MAP[flow.color] ?? "rgba(244,63,94,0.8)";

  return (
    <main className="relative min-h-full flex items-center justify-center p-4 z-10">
      <Fireworks />
      <div
        className="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 w-80 h-80 rounded-full blur-3xl pointer-events-none"
        style={{ background: `radial-gradient(circle, ${glowColor.replace("0.8", "0.15")} 0%, transparent 70%)` }}
      />
      <div className="relative max-w-md w-full text-center space-y-8 my-auto">
        <div
          className="text-9xl animate-success-float animate-success-glow inline-block"
          style={{ "--glow-color": glowColor } as React.CSSProperties}
        >
          {flow.colorMeta?.emoji}
        </div>
        <div className="space-y-3 animate-text-reveal">
          <h2 className="text-xl font-bold text-transparent bg-clip-text bg-gradient-to-r from-rose-300 to-purple-300">
            {PLANTED_TITLE}
          </h2>
          <p className="text-slate-400">
            {flow.isPrivate ? PLANTED_CONFIRMATION_PRIVATE : PLANTED_CONFIRMATION}
          </p>
        </div>
        <div className="flex justify-center pt-2">
          <PlantingGarden color={flow.color} />
        </div>
        <div className="flex justify-center animate-text-reveal" style={{ animationDelay: "1.2s" }}>
          <RosePlayer
            rose={{
              id: "preview",
              color: flow.color,
              gratitude: flow.getFieldValue("gratitude").trim() || null,
              anxiety: flow.getFieldValue("anxiety").trim() || null,
              hope: flow.getFieldValue("hope").trim() || null,
              user_id: null,
              nickname: null,
              like_count: 0,
              ai_reply: null,
              is_private: flow.isPrivate,
              created_at: new Date().toISOString(),
              recipient_nickname: flow.recipientNickname.trim() || null,
              is_gift: flow.recipientNickname.trim().length > 0,
            }}
            autoPlay
            durationMs={12000}
            canvasSize={140}
          />
        </div>
        <div className="flex gap-3 justify-center animate-text-reveal" style={{ animationDelay: "0.3s" }}>
          <button
            onClick={() => router.push(flow.isPrivate ? "/my" : "/garden")}
            className="px-6 py-2.5 rounded-full text-sm font-medium glass-card text-slate-200 hover:border-white/30 transition-all"
          >
            {flow.isPrivate ? "查看我的花圃" : "查看花圃"}
          </button>
          <button
            className="px-6 py-2.5 rounded-full text-sm font-medium bg-gradient-to-r from-rose-500 to-pink-500 text-white shadow-lg shadow-rose-500/30 hover:shadow-rose-500/50 hover:-translate-y-0.5 transition-all"
            onClick={flow.resetForAnother}
          >
            再种一朵
          </button>
        </div>
      </div>
    </main>
  );
}

export function WriteStep({ flow }: { flow: PlantFlow }) {
  return (
    <main className="relative min-h-full flex flex-col items-center p-4 pt-8 z-10">
      <div className="max-w-lg w-full space-y-6 my-auto">
        <div className="text-center space-y-2">
          <h2 className="text-xl font-bold text-rose-300">
            {flow.colorMeta?.emoji} 种下你的玫瑰
          </h2>
          <p className="text-slate-400">写一句就够了，想起别的再点旁边两个光点</p>
        </div>

        <div className="relative flex items-center justify-center py-2">
          <InteractiveRose
            color={flow.color}
            activeField={flow.activeField}
            filled={{
              gratitude: flow.isFieldFilled("gratitude"),
              anxiety: flow.isFieldFilled("anxiety"),
              hope: flow.isFieldFilled("hope"),
            }}
            onFieldSelect={flow.selectField}
          />
        </div>

        {/* 输入框直接摆在页面上：不需要先点光点才能看见 */}
        <div className="space-y-2">
          <div className="flex items-center justify-center gap-2 text-sm">
            <span className="text-lg" aria-hidden="true">{FIELD_CONFIG[flow.activeField].icon}</span>
            <span className="font-medium text-slate-200">{FIELD_CONFIG[flow.activeField].label}</span>
            <span className="text-slate-500">· {FIELD_CONFIG[flow.activeField].hint}</span>
          </div>
          <textarea
            aria-label={FIELD_CONFIG[flow.activeField].label}
            className="w-full rounded-xl border border-white/10 bg-white/5 text-slate-200 placeholder:text-slate-500 px-4 py-3 text-sm min-h-[96px] resize-none focus:outline-none focus:ring-2 focus:ring-rose-400"
            placeholder={FIELD_CONFIG[flow.activeField].placeholder}
            value={flow.getFieldValue(flow.activeField)}
            onChange={(e) => flow.setFieldValue(flow.activeField, e.target.value)}
            maxLength={500}
          />
          <p className="text-right text-xs text-slate-500">
            {flow.getFieldValue(flow.activeField).length}/500
          </p>
        </div>

        {/* 带文字的切换按钮，比三个光点更好认 */}
        <div className="flex justify-center gap-2 text-xs">
          {(["gratitude", "anxiety", "hope"] as Field[]).map((field) => (
            <button
              key={field}
              type="button"
              onClick={() => flow.setActiveField(field)}
              aria-pressed={flow.activeField === field}
              className={`flex items-center gap-1 rounded-full px-3 py-1 border transition-colors ${
                flow.activeField === field
                  ? "border-white/25 bg-white/10 text-slate-200"
                  : flow.isFieldFilled(field)
                    ? `${FIELD_CONFIG[field].color} border-white/10`
                    : "text-slate-400 border-white/5"
              }`}
            >
              <span>{FIELD_CONFIG[field].icon}</span>
              <span>{flow.isFieldFilled(field) ? "已写" : FIELD_CONFIG[field].label}</span>
            </button>
          ))}
        </div>

        {flow.error && <p className="text-sm text-red-500 text-center">{flow.error}</p>}

        <div className="flex flex-col items-center gap-3">
          <button
            type="button"
            onClick={flow.togglePrivate}
            disabled={flow.isGift}
            title={flow.isGift ? "送礼需要公开，对方才能看到" : undefined}
            className={`px-4 py-1.5 rounded-full text-xs transition-all disabled:opacity-40 disabled:cursor-not-allowed ${
              flow.isPrivate
                ? "bg-purple-500/20 border border-purple-500/40 text-purple-300"
                : "bg-white/5 border border-white/10 text-slate-500"
            }`}
          >
            {flow.isPrivate ? "🔒 仅自己可见" : "🌐 公开分享"}
          </button>
          {flow.isPrivate && (
            <p className="text-[10px] text-purple-300/70">私密玫瑰不会送给任何人</p>
          )}

          <div className="w-full max-w-xs">
            <input
              type="text"
              value={flow.recipientNickname}
              onChange={(e) => flow.handleRecipientChange(e.target.value)}
              placeholder="送给谁？（留空=为自己种花；送礼会公开）"
              maxLength={50}
              disabled={flow.isPrivate}
              className="w-full rounded-full border border-white/10 bg-white/5 text-slate-200 placeholder:text-slate-500 px-4 py-2 text-sm text-center focus:outline-none focus:ring-2 focus:ring-rose-400 disabled:opacity-40 disabled:cursor-not-allowed"
            />
          </div>
        </div>

        <div className="flex flex-col items-center gap-2">
          <Button
            className="bg-rose-500 hover:bg-rose-600 px-8 py-6 text-lg rounded-full shadow-lg disabled:opacity-50"
            onClick={flow.handleSubmit}
            disabled={flow.submitting || !flow.hasContent}
          >
            {flow.submitting ? "种下中..." : flow.isGift ? "送出这朵玫瑰吧" : "种下玫瑰吧"}
          </Button>
          {!flow.hasContent && (
            <p className="text-xs text-slate-500">写一个字，按钮就会亮起来</p>
          )}
        </div>

        <div className="text-center">
          <Button variant="ghost" size="sm" onClick={() => flow.setStep("color")}>
            换颜色
          </Button>
        </div>
      </div>

      {flow.hintField && (
        <HintModal flow={flow} field={flow.hintField} />
      )}
      {flow.needsNickname && (
        <NicknameModal flow={flow} />
      )}
    </main>
  );
}
