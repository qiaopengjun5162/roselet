/**
 * 公开花圃开关，与 Rust 后端 `PUBLIC_GARDEN_ENABLED` 同口径：
 * 默认关，只有 `1/true/yes/on`（不分大小写、忽略首尾空白）
 * 算开，其余一律关（fail-closed）。
 *
 * 个人主体小程序无法使用公开 UGC 类目，提审版本不能让未审核内容
 * 出现在公开列表；关时所有玫瑰只对作者/接收人可见
 * （规格：docs/sdd/public-garden-downgrade/spec.md）。
 */
export function parsePublicGardenEnabled(value: string | undefined | null): boolean {
  if (value == null) {
    return false;
  }
  const normalized = value.trim().toLowerCase();
  return normalized === "1" || normalized === "true" || normalized === "yes" || normalized === "on";
}
