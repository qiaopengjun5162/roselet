"use client";

import { useEffect, useState, type FormEvent } from "react";
import {
  createRose,
  getMyRoses,
  getToken,
  register,
  setRefreshToken,
  setToken,
  setUser,
} from "@/lib/api";
import { registerErrorMessage } from "@/lib/auth-errors";
import { playClick, playComplete, playPlant } from "@/lib/sound";
import { getRecommendation, validatePlantInput, type Recommendation } from "@/lib/recommend";
import { COLOR_FALLBACK } from "@roselet/core";

// 颜色元数据统一来自 @roselet/core（Rust WASM `color_options` 为权威）。
// crates/recommend/src/contract.rs 会守卫本文件不再复制颜色文案。
export const COLORS = COLOR_FALLBACK;

export type Field = "gratitude" | "anxiety" | "hope";
export type PlantStep = "color" | "interactive" | "success";

type FieldMeta = {
  label: string;
  placeholder: string;
  hint: string;
  rule: string;
  color: string;
  icon: string;
};

export const FIELD_CONFIG: Record<Field, FieldMeta> = {
  gratitude: {
    label: "玫瑰",
    placeholder: "这周让你感到幸福或感恩的事情是...",
    hint: "一件让你感恩的事",
    rule: "在社区的这一周，一件让你感到幸福或感恩的事情是什么？",
    color: "text-rose-600",
    icon: "🌹",
  },
  anxiety: {
    label: "尖刺",
    placeholder: "现在有什么让你感到焦虑或需要帮助的...",
    hint: "有什么让你焦虑",
    rule: "现在有什么让你感到焦虑或者需要帮助的事情吗？",
    color: "text-amber-600",
    icon: "🌵",
  },
  hope: {
    label: "花苞",
    placeholder: "你现在期待的事情或新灵感...",
    hint: "你现在有什么期待",
    rule: "你现在有什么期待的事情吗？这周有什么新灵感想要实现呢？",
    color: "text-green-600",
    icon: "🌱",
  },
};

/** 种植页的全部状态与动作。视图只消费这个对象，不自己管状态。 */
export type PlantFlow = ReturnType<typeof usePlantFlow>;

export function usePlantFlow() {
  const [step, setStep] = useState<PlantStep>("color");
  const [color, setColor] = useState("");
  // 默认就落在「玫瑰」这一栏：输入框常驻，光点只负责换栏。
  const [activeField, setActiveField] = useState<Field>("gratitude");
  const [hintField, setHintField] = useState<Field | null>(null);
  const [gratitude, setGratitude] = useState("");
  const [anxiety, setAnxiety] = useState("");
  const [hope, setHope] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState("");
  const [rec, setRec] = useState<Recommendation | null>(null);
  const [recLoading, setRecLoading] = useState(false);
  const [isPrivate, setIsPrivate] = useState(false);
  const [recipientNickname, setRecipientNickname] = useState("");
  // 未登录不再被踢去登录页：先让人把话写完，点「种下」时才要一个名字。
  const [needsNickname, setNeedsNickname] = useState(false);
  const [nicknameDraft, setNicknameDraft] = useState("");
  const [passphraseDraft, setPassphraseDraft] = useState("");
  const [authError, setAuthError] = useState("");
  const [authSubmitting, setAuthSubmitting] = useState(false);

  const hasContent = Boolean(gratitude.trim() || anxiety.trim() || hope.trim());
  const isGift = recipientNickname.trim().length > 0;
  const colorMeta = COLORS.find((c) => c.id === color);

  // 推荐仍只对已登录用户加载（getMyRoses 需要 token）。
  useEffect(() => {
    if (!getToken()) return;
    let alive = true;
    setRecLoading(true);
    getMyRoses(1, 10)
      .then((res) => {
        const roses = res.data.map((r) => ({
          color: r.color,
          gratitude: r.gratitude,
          anxiety: r.anxiety,
          hope: r.hope,
        }));
        return getRecommendation(roses);
      })
      // 推荐是锦上添花：拿不到就安静地不显示，不能给主流程留下未处理的 rejection。
      .catch(() => null)
      .then((r) => { if (alive && r) setRec(r); })
      .finally(() => { if (alive) setRecLoading(false); });
    return () => { alive = false; };
  }, []);

  function getFieldValue(field: Field): string {
    if (field === "gratitude") return gratitude;
    if (field === "anxiety") return anxiety;
    return hope;
  }

  function setFieldValue(field: Field, value: string) {
    if (field === "gratitude") setGratitude(value);
    else if (field === "anxiety") setAnxiety(value);
    else setHope(value);
  }

  function isFieldFilled(field: Field): boolean {
    return getFieldValue(field).trim().length > 0;
  }

  // 点光点 = 切换要写的栏目 + 弹出对应的淡字提示卡（初心的仪式感）。
  function selectField(field: Field) {
    playClick();
    setActiveField(field);
    setHintField(field);
  }

  // 颜色卡和推荐卡都走同一条路径：选色、记下、进书写屏。
  function pickColor(next: string) {
    playClick();
    setColor(next);
    setStep("interactive");
  }

  function togglePrivate() {
    const next = !isPrivate;
    setIsPrivate(next);
    // 私密玫瑰只给自己看，不能同时送人。
    if (next) setRecipientNickname("");
  }

  function handleRecipientChange(value: string) {
    setRecipientNickname(value);
    // 送礼需要对方能看到，因此必须是公开玫瑰。
    if (value.trim().length > 0) setIsPrivate(false);
  }

  async function plantRose() {
    setSubmitting(true);
    setError("");
    playPlant();

    try {
      const result = await validatePlantInput({
        color,
        gratitude: gratitude.trim() || undefined,
        anxiety: anxiety.trim() || undefined,
        hope: hope.trim() || undefined,
      });

      if (result && !result.valid) {
        setError(result.error || "校验失败");
        setSubmitting(false);
        return;
      }

      const cleaned = result?.cleaned;
      const payload: Parameters<typeof createRose>[0] = {
        color: cleaned?.color || color,
        gratitude: cleaned ? (cleaned.gratitude || undefined) : (gratitude.trim() || undefined),
        anxiety: cleaned ? (cleaned.anxiety || undefined) : (anxiety.trim() || undefined),
        hope: cleaned ? (cleaned.hope || undefined) : (hope.trim() || undefined),
        is_private: isPrivate || undefined,
        recipient_nickname: recipientNickname.trim() || undefined,
      };
      await createRose(payload);
      playComplete();
      // 成功屏会切走，但「再种一朵」会回来。这里不复位，按钮就永远卡在「种下中...」。
      setSubmitting(false);
      setStep("success");
    } catch {
      setError("提交失败，请重试");
      setSubmitting(false);
    }
  }

  function handleSubmit() {
    if (!hasContent || submitting) return;
    if (!getToken()) {
      // 内容已留在 state 里，取完名字会接着种，不会丢。
      setAuthError("");
      setNeedsNickname(true);
      return;
    }
    void plantRose();
  }

  async function handleRegisterAndPlant(e: FormEvent) {
    e.preventDefault();
    const nickname = nicknameDraft.trim();
    if (!nickname || authSubmitting) return;

    setAuthSubmitting(true);
    setAuthError("");
    try {
      const res = await register(nickname, passphraseDraft || undefined);
      setToken(res.access_token);
      setRefreshToken(res.refresh_token);
      setUser(res.user);
      window.dispatchEvent(new Event("auth-change"));
      setNeedsNickname(false);
    } catch (err) {
      // 注册失败才用注册文案。种花失败由 plantRose 在主页面上报错，
      // 否则会弹出一个「登录失败」，而弹窗早已关闭，用户找不到出错的地方。
      setAuthError(registerErrorMessage(err));
      setAuthSubmitting(false);
      return;
    }
    setAuthSubmitting(false);
    await plantRose();
  }

  // 再种一朵：回到选色屏，所有跟这一朵有关的临时状态一起清掉。
  function resetForAnother() {
    setGratitude("");
    setAnxiety("");
    setHope("");
    setRecipientNickname("");
    setHintField(null);
    setError("");
    setSubmitting(false);
    setStep("color");
  }

  return {
    step,
    setStep,
    color,
    colorMeta,
    activeField,
    setActiveField,
    hintField,
    setHintField,
    hasContent,
    isGift,
    isPrivate,
    recipientNickname,
    submitting,
    error,
    rec,
    recLoading,
    needsNickname,
    setNeedsNickname,
    nicknameDraft,
    setNicknameDraft,
    passphraseDraft,
    setPassphraseDraft,
    authError,
    authSubmitting,
    getFieldValue,
    setFieldValue,
    isFieldFilled,
    selectField,
    pickColor,
    togglePrivate,
    handleRecipientChange,
    handleSubmit,
    handleRegisterAndPlant,
    resetForAnother,
  };
}
