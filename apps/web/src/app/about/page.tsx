import { Metadata } from "next";
import Link from "next/link";
import { buttonVariants } from "@/components/ui/button";
import { AboutHealth } from "@/components/about-health";
import { FeedbackBottle } from "@/components/feedback-bottle";
import { StarBottle } from "@/components/star-bottle";
import { StarParticles } from "@/components/star-particles";
import { SilentErrorBoundary } from "@/components/silent-error-boundary";
import { getAppVersionInfo } from "@/lib/version";
import { PRODUCT_ORIGIN_ZH, PRODUCT_PLAIN_ZH } from "@roselet/core";

export const metadata: Metadata = {
  title: "关于 - Roselet",
  description: "Roselet 状态、帮助、反馈与联系方式",
};

export default function AboutPage() {
  const versionInfo = getAppVersionInfo();

  return (
    <div className="relative h-full w-full overflow-hidden flex flex-col">
      <StarParticles />

      {/* 标题 — 浮在星座上方的毛笔字 */}
      <h1
        className="absolute top-6 left-1/2 -translate-x-1/2 text-3xl md:text-4xl font-light tracking-widest text-slate-200/90 z-10"
        style={{ fontFamily: '"Ma Shan Zheng", "STXingkai", "KaiTi", cursive' }}
      >
        关于
      </h1>

      {/* 三栏星轨画布 */}
      <div className="flex-1 flex flex-col md:flex-row items-center justify-center gap-6 md:gap-8 px-4 md:px-10 pt-16 pb-4 z-10">
        {/* 左栏: 项目与帮助 */}
        <div className="w-full md:w-1/4 flex items-start justify-center md:self-start md:mt-6">
          <SilentErrorBoundary>
          <StarBottle
            delay={100}
            glowColor="rgba(167,139,250,0.12)"
            className="w-full max-w-xs p-5 md:p-6"
          >
            <h3
              className="text-base md:text-lg tracking-wider text-slate-200 mb-3"
              style={{ fontFamily: '"Ma Shan Zheng", "STXingkai", "KaiTi", cursive' }}
            >
              这是什么
            </h3>
            {/* 先讲动作（大白话），再讲这是什么地方。原先把这句藏进折叠项，
                新用户找不到「这个产品是干什么的」。 */}
            <p className="text-xs md:text-sm leading-relaxed text-slate-300">
              {PRODUCT_PLAIN_ZH}
            </p>
            <p className="mt-2 text-xs md:text-sm text-slate-400 leading-relaxed">
              {PRODUCT_ORIGIN_ZH}
            </p>
            <p className="mt-2 text-xs md:text-sm text-slate-400 leading-relaxed">
              颜色由你选择；每朵花都会留在花圃里，点开能看到它背后那句话。
            </p>
            <AboutHealth />
            <div className="mt-4 space-y-2">
              {[
                ["如何种花？", "登录后进入种花页，填写感恩、期待或焦虑中的任意一项，选择颜色后提交。"],
                ["私密模式怎么用？", "种花时打开私密开关后，玫瑰只会出现在你的个人花圃里，不进入公共花圃。"],
                ["反馈会记录身份吗？", "登录状态下会关联用户 id，匿名状态也可以提交，内容只用于改进产品。"],
              ].map(([summary, detail]) => (
                <details
                  key={summary}
                  className="group rounded-lg border border-white/10 bg-white/[0.03] px-3 py-2 text-xs text-slate-400"
                >
                  <summary className="cursor-pointer list-none text-slate-300">
                    <span>{summary}</span>
                    <span className="float-right text-slate-500 group-open:rotate-45">+</span>
                  </summary>
                  <p className="mt-2 leading-relaxed text-slate-500">{detail}</p>
                </details>
              ))}
            </div>
          </StarBottle>
          </SilentErrorBoundary>
        </div>

        {/* 中栏: 反馈瓶 — 略下沉，视觉重心，辉光随情绪实时渐变 */}
        <div className="w-full md:w-2/5 flex items-center justify-center md:self-center md:-mt-4">
          <SilentErrorBoundary>
          <FeedbackBottle />
          </SilentErrorBoundary>
        </div>

        {/* 右栏: 开发者瓶 — 中部微偏上 */}
        <div className="w-full md:w-1/4 flex items-center justify-center md:self-start md:mt-16">
          <SilentErrorBoundary>
          <StarBottle
            delay={200}
            glowColor="rgba(234,179,8,0.1)"
            className="w-full max-w-xs p-5 md:p-6"
          >
            <h3
              className="text-base md:text-lg tracking-wider text-slate-200 mb-3"
              style={{ fontFamily: '"Ma Shan Zheng", "STXingkai", "KaiTi", cursive' }}
            >
              联系方式
            </h3>
            <p className="text-xs md:text-sm text-slate-400 leading-relaxed mb-3">
              寻月隐君，全栈开发者，在虚空里用代码种花。
            </p>
            <p className="text-[11px] md:text-xs bg-rose-500/10 border border-rose-500/20 rounded-lg px-2 md:px-3 py-1.5 md:py-2 text-rose-300/80 leading-relaxed">
              关注微信公众号《寻月隐君》
            </p>
            <div className="flex gap-2 md:gap-3 mt-3 md:mt-4">
              <Link
                href="https://github.com/qiaopengjun5162"
                target="_blank"
                className={buttonVariants({
                  variant: "outline",
                  size: "sm",
                  className:
                    "border-white/10 text-slate-400 hover:text-slate-200 hover:bg-white/5 text-[11px] md:text-xs h-7 md:h-8",
                })}
              >
                GitHub
              </Link>
              <Link
                href="mailto:qiaopengjun5162@gmail.com"
                className={buttonVariants({
                  variant: "outline",
                  size: "sm",
                  className:
                    "border-white/10 text-slate-400 hover:text-slate-200 hover:bg-white/5 text-[11px] md:text-xs h-7 md:h-8",
                })}
              >
                Email
              </Link>
            </div>
          </StarBottle>
          </SilentErrorBoundary>
        </div>
      </div>

      {/* 版本 — 浮在左下角的微光。
          手机上它是绝对定位，会压在反馈表单上（390×844 实测挡住输入框）。
          版本号不是手机上要做的事，直接隐藏，桌面端保留。 */}
      <div className="absolute bottom-3 left-4 hidden max-w-[calc(100%-2rem)] rounded-xl border border-white/10 bg-slate-950/40 px-3 py-2 text-[10px] text-slate-500 backdrop-blur z-10 md:block md:text-xs">
        <p className="text-slate-400">当前版本</p>
        <p className="mt-0.5 tracking-wider text-slate-300">Roselet {versionInfo.version}</p>
        <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1">
          <span>提交：{versionInfo.commit}</span>
          <span>构建：{versionInfo.buildTime ?? "本地开发"}</span>
          <span>MIT</span>
          {versionInfo.releaseNotesUrl && (
            <Link
              href={versionInfo.releaseNotesUrl}
              target="_blank"
              className="text-rose-300/80 underline-offset-4 hover:text-rose-200 hover:underline"
            >
              查看本次更新
            </Link>
          )}
        </div>
      </div>
    </div>
  );
}
