"use client";

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";

import {
  FEATURES_OFF,
  FEATURES_ON,
  loadFeatures,
  readCachedFeatures,
  type Features,
} from "@/lib/features";

interface FeaturesContextValue {
  features: Features;
  /**
   * 是否已经问过后端。
   *
   * 需要区分「明确没开」和「还不知道」的页面看这个：会员页首帧如果直接按
   * `web3.enabled === false` 渲染「暂未开放」，会在网络正常时也闪一下这句
   * 话。`ready` 为 false 时宁可什么都不画。
   */
  ready: boolean;
  /** 重新问一次。部署切换开关后不用刷新页面。 */
  refresh: () => void;
}

const FeaturesContext = createContext<FeaturesContextValue | null>(null);

/**
 * 没有 Provider 时的兜底：按「全开」处理。
 *
 * 这不是乐观，而是隔离渲染的语义：单元测试、Storybook 之类的场景里没有
 * 部署上下文，组件应当保持它一直以来的行为。生产布局一定包了 Provider，
 * 所以这条兜底不会让线上多露出任何入口。
 */
const FALLBACK: FeaturesContextValue = {
  features: FEATURES_ON,
  ready: true,
  refresh: () => {},
};

export function FeaturesProvider({ children }: { children: ReactNode }) {
  const [features, setFeatures] = useState<Features>(FEATURES_OFF);
  const [ready, setReady] = useState(false);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let alive = true;

    // 上一轮的答案先顶上，减少首屏从「没有会员入口」到「有」的闪动。
    // 它只是首帧的占位，下面的请求一回来就会被覆盖。
    const cached = readCachedFeatures();
    if (cached) setFeatures(cached);

    loadFeatures().then((next) => {
      if (!alive) return;
      // 问不到后端就按关闭处理（fail-closed）：宁可暂时少一个入口，
      // 也不要让用户点进去才发现 503。留着旧缓存更糟——开关刚关掉时
      // 它会继续把会员按钮露出来。
      setFeatures(next ?? FEATURES_OFF);
      setReady(true);
    });

    return () => {
      alive = false;
    };
  }, [attempt]);

  const refresh = useCallback(() => {
    setReady(false);
    setAttempt((n) => n + 1);
  }, []);

  const value = useMemo<FeaturesContextValue>(
    () => ({ features, ready, refresh }),
    [features, ready, refresh],
  );

  return <FeaturesContext.Provider value={value}>{children}</FeaturesContext.Provider>;
}

export function useFeatures(): FeaturesContextValue {
  return useContext(FeaturesContext) ?? FALLBACK;
}

/** 只要那一层 Web3 能力表，避免调用方到处写 `.features.web3`。 */
export function useWeb3Features() {
  return useFeatures().features.web3;
}
