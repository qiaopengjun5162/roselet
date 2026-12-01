"use client";

import { Button } from "@/components/ui/button";
import { FIELD_CONFIG, type Field, type PlantFlow } from "./use-plant-flow";

/**
 * 点光点弹出的聚焦提示卡：淡字显示这一栏的规则原文，一开始打字淡字就消失。
 * 主输入框仍在页面上（融合方案），关闭这张卡照样能写。
 */
export function HintModal({ flow, field }: { flow: PlantFlow; field: Field }) {
  const meta = FIELD_CONFIG[field];

  return (
    <div
      className="fixed inset-0 bg-black/55 backdrop-blur-sm flex items-center justify-center p-4 z-40"
      onClick={() => flow.setHintField(null)}
    >
      <div
        className="glass-card rounded-2xl p-6 max-w-md w-full space-y-4 border border-white/15 bg-[#0f081e]/95"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <span className="text-2xl" aria-hidden="true">{meta.icon}</span>
            <h3 className="font-semibold text-slate-100">{meta.label}</h3>
          </div>
          <button
            type="button"
            onClick={() => flow.setHintField(null)}
            aria-label="关闭提示"
            className="text-slate-400 hover:text-slate-200 text-xl leading-none px-2"
          >
            ×
          </button>
        </div>
        <div className="relative">
          <p
            className={`pointer-events-none absolute left-0 top-0 right-0 text-base leading-relaxed text-slate-500 transition-opacity duration-300 ${
              flow.getFieldValue(field).trim() ? "opacity-0" : "opacity-100"
            }`}
          >
            {meta.rule}
          </p>
          <textarea
            aria-label="在这句话里写下你的心事"
            autoFocus
            value={flow.getFieldValue(field)}
            onChange={(e) => flow.setFieldValue(field, e.target.value)}
            maxLength={500}
            className="w-full rounded-xl border border-white/10 bg-white/5 text-slate-100 placeholder:text-transparent px-4 py-3 pt-7 text-base min-h-[120px] resize-none focus:outline-none focus:ring-2 focus:ring-rose-400"
          />
        </div>
        <div className="flex justify-end">
          <button
            type="button"
            onClick={() => flow.setHintField(null)}
            className="px-5 py-2 rounded-full text-sm font-medium bg-rose-500 hover:bg-rose-600 text-white"
          >
            写好了
          </button>
        </div>
      </div>
    </div>
  );
}

/** 提交时才要名字：内容已经写好了，这一步只是给玫瑰一个主人。 */
export function NicknameModal({ flow }: { flow: PlantFlow }) {
  return (
    <div
      className="fixed inset-0 bg-black/50 flex items-center justify-center p-4 z-50"
      onClick={() => { if (!flow.authSubmitting) flow.setNeedsNickname(false); }}
    >
      <form
        onSubmit={flow.handleRegisterAndPlant}
        className="glass-card rounded-2xl p-6 max-w-md w-full space-y-4 border border-white/10"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="space-y-1">
          <h3 className="text-xl font-bold text-slate-200">先给自己取个名字</h3>
          <p className="text-sm text-slate-400">
            玫瑰要有个主人。不用手机号，也不用邮箱，写完这朵就是你的。
          </p>
        </div>
        <input
          type="text"
          value={flow.nicknameDraft}
          onChange={(e) => flow.setNicknameDraft(e.target.value)}
          placeholder="你想叫什么名字？"
          maxLength={50}
          autoFocus
          className="w-full rounded-lg border border-white/10 bg-white/5 text-slate-200 placeholder:text-slate-500 px-4 py-3 text-sm focus:outline-none focus:ring-2 focus:ring-rose-400"
        />
        <input
          type="password"
          value={flow.passphraseDraft}
          onChange={(e) => flow.setPassphraseDraft(e.target.value)}
          placeholder="密码（可选，设了更安全）"
          maxLength={100}
          className="w-full rounded-lg border border-white/10 bg-white/5 text-slate-200 placeholder:text-slate-500 px-4 py-3 text-sm focus:outline-none focus:ring-2 focus:ring-rose-400"
        />
        {flow.authError && <p className="text-sm text-red-500">{flow.authError}</p>}
        <div className="flex items-center justify-between gap-3">
          <button
            type="button"
            onClick={() => flow.setNeedsNickname(false)}
            disabled={flow.authSubmitting}
            className="text-sm text-slate-400 hover:text-slate-200 transition-colors disabled:opacity-50"
          >
            返回修改
          </button>
          <Button
            type="submit"
            disabled={!flow.nicknameDraft.trim() || flow.authSubmitting}
            className="bg-rose-500 hover:bg-rose-600 rounded-full px-6"
          >
            {flow.authSubmitting ? "准备中..." : "种下这朵玫瑰"}
          </Button>
        </div>
      </form>
    </div>
  );
}
