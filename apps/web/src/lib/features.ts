/**
 * 这个部署到底开放了哪些功能。
 *
 * 为什么不走 `NEXT_PUBLIC_*`：那是**构建期**注入，改一个开关要重建 web 镜像，
 * 还得保证后端镜像和前端镜像同时换成同一组值——两边一旦漂移，就会出现
 * 「界面有按钮、接口回 503」这种最难排查的状态。改成运行时问后端
 * `/api/features`，开关只有一个真相来源（后端的环境变量），前端重启都不用。
 *
 * 默认值是**全关**。理由：Web3 的每一块都依赖外部条件（RPC、合约、IPFS 凭据、
 * 浏览器钱包插件）。新部署没说开，就当作没开——让主流程（起名、种花、逛花圃）
 * 永远是干净的。要开，显式写 `WEB3_ENABLED=true`。
 */

import { resolveApiBase } from "./api-base";
import { fetchWithTimeout } from "./net";

export interface Web3Features {
  /** 总闸。后端已经把它和各子功能折叠过：为 true 表示至少有一项真的可用。 */
  enabled: boolean;
  membership: boolean;
  onchain: boolean;
  nft: boolean;
  ipfs: boolean;
  aleo: boolean;
}

export interface Features {
  web3: Web3Features;
}

const OFF: Web3Features = {
  enabled: false,
  membership: false,
  onchain: false,
  nft: false,
  ipfs: false,
  aleo: false,
};

const ON: Web3Features = {
  enabled: true,
  membership: true,
  onchain: true,
  nft: true,
  ipfs: true,
  aleo: true,
};

/** 后端明确说「没有 Web3」。 */
export const FEATURES_OFF: Features = { web3: OFF };

/**
 * 全部开放。只在两种地方用：
 * 1. 单元测试里隔离渲染组件；
 * 2. 没有 `FeaturesProvider` 的场景（`useFeatures` 的兜底）。
 * 生产布局永远包了 Provider，所以首屏不会用它。
 */
export const FEATURES_ON: Features = { web3: ON };

const API_BASE = resolveApiBase(process.env.NEXT_PUBLIC_API_URL);
const CACHE_KEY = "roselet:features:v1";

function coerceBoolean(value: unknown): boolean {
  return value === true;
}

/**
 * 把后端的响应收敛成已知形状：字段缺失、类型不对，一律当 false。
 * 后端多返回字段不会影响这里，少返回则会安全地关掉对应入口。
 */
export function normalizeFeatures(raw: unknown): Features {
  if (!raw || typeof raw !== "object") return FEATURES_OFF;
  const web3 = (raw as { web3?: unknown }).web3;
  if (!web3 || typeof web3 !== "object") return FEATURES_OFF;
  const source = web3 as Record<string, unknown>;
  const enabled = coerceBoolean(source.enabled);
  return {
    web3: {
      enabled,
      // 总闸关着时子项一律按关处理，避免出现「总闸关了但某个按钮还在」。
      membership: enabled && coerceBoolean(source.membership),
      onchain: enabled && coerceBoolean(source.onchain),
      nft: enabled && coerceBoolean(source.nft),
      ipfs: enabled && coerceBoolean(source.ipfs),
      aleo: enabled && coerceBoolean(source.aleo),
    },
  };
}

/** 上一轮的答案，只用来让首屏少闪一下。读不到就是 null。 */
export function readCachedFeatures(): Features | null {
  if (typeof window === "undefined") return null;
  try {
    const raw = window.localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    return normalizeFeatures(JSON.parse(raw));
  } catch {
    return null;
  }
}

function cacheFeatures(features: Features) {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(CACHE_KEY, JSON.stringify(features));
  } catch {
    /* 隐私模式 / 存储被禁用：缓存只是优化，没有也能跑 */
  }
}

/** 问后端要能力表。失败一律抛错，由调用方决定降级。 */
export async function fetchFeatures(): Promise<Features> {
  const res = await fetchWithTimeout(`${API_BASE}/api/features`, {
    headers: { accept: "application/json" },
    cache: "no-store",
  });
  if (!res.ok) {
    throw new Error(`features request failed: ${res.status}`);
  }
  return normalizeFeatures(await res.json());
}

/**
 * 拉取并缓存。失败时返回 `null` 而不是抛错——调用方据此保持 fail-closed，
 * 即「问不到就别露出入口」。
 */
export async function loadFeatures(): Promise<Features | null> {
  try {
    const features = await fetchFeatures();
    cacheFeatures(features);
    return features;
  } catch {
    return null;
  }
}

/** 清掉缓存。登出或手动切换时用得上。 */
export function clearFeaturesCache() {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.removeItem(CACHE_KEY);
  } catch {
    /* nothing to do */
  }
}
