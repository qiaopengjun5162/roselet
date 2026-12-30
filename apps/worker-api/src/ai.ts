/**
 * AI 回复显式开关，与 Rust 后端 `crates/backend/src/ai.rs::parse_enabled`
 * 同口径：默认关，只有 `1/true/yes/on`（不分大小写、忽略首尾空白）
 * 算开，其余一律关（fail-closed）。
 *
 * 个人主体小程序无法申请微信「深度合成」类目，上线版本必须能整体
 * 关掉 AI 生成；开关关时历史 `ai_reply` 也不下发，避免提审版本仍
 * 展示 AI 生成内容（规格：docs/sdd/ai-reply-switch/spec.md AC-3/AC-6）。
 */
export function parseAiReplyEnabled(value: string | undefined | null): boolean {
  if (value == null) {
    return false;
  }
  const normalized = value.trim().toLowerCase();
  return normalized === "1" || normalized === "true" || normalized === "yes" || normalized === "on";
}

/** 开关关时把历史 AI 回复抹成 null；开时原样下发。 */
export function visibleAiReply(
  reply: string | null,
  enabledValue: string | undefined | null
): string | null {
  return parseAiReplyEnabled(enabledValue) ? reply : null;
}
