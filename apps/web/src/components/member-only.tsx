"use client";

import type { ReactNode } from "react";
import { useOptionalMembership } from "@/app/membership-context";
import { useWeb3Features } from "@/app/features-context";
import type { Web3Features } from "@/lib/features";

/** 可以单独开关的 Web3 子能力。`enabled` 是总闸，不在这里当参数用。 */
type Capability = Exclude<keyof Web3Features, "enabled">;

/**
 * 普通版里所有 Web3 UI 的唯一闸门。
 *
 * 两层判断，缺一不可：
 *
 * 1. **这个部署有没有开**（`useWeb3Features`）。关掉 `WEB3_ENABLED` 之后，
 *    整站不该再出现任何钱包、上链、NFT、IPFS 的痕迹——不是灰掉，是不渲染。
 * 2. **这个人是不是会员**（`useOptionalMembership`）。开着 Web3 的部署里，
 *    普通访客依然看到干净的界面，只有进会员版的人才看到这些入口。
 *
 * `requires` 用来收窄到某一项能力：`onchain` 关掉但钱包登录还开着时，
 * 链上存证和 NFT 按钮要各自消失，而不是整块会员功能一起没了。
 *
 * 新增任何 Web3 UI 时，必须先包 `<MemberOnly>`，不要另写一套判断。
 */
export function MemberOnly({
  children,
  requires,
}: {
  children: ReactNode;
  requires?: Capability;
}) {
  const web3 = useWeb3Features();
  const membership = useOptionalMembership();

  if (!web3.enabled) return null;
  if (requires && !web3[requires]) return null;
  if (!membership?.isMember) return null;
  return <>{children}</>;
}
