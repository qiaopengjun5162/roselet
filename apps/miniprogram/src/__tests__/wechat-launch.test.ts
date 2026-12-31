import { readFileSync } from 'fs';
import { resolve } from 'path';
import {
  LEGAL_UPDATED_AT,
  PRIVACY_POLICY_SECTIONS,
  PRIVACY_POLICY_TITLE,
  USER_AGREEMENT_SECTIONS,
  USER_AGREEMENT_TITLE,
} from '@roselet/core';

const src = (path: string) => readFileSync(resolve(__dirname, '..', path), 'utf8');

describe('小程序上线门闩：微信登录、注销、隐私与举报', () => {
  it('登录页只走微信登录，不再走昵称注册', () => {
    const api = src('api/index.ts');
    const login = src('pages/login/index.tsx');
    expect(api).toContain('/api/auth/wechat-login');
    expect(api).not.toContain('/api/auth/register');
    expect(api).not.toContain('deleteRose');
    expect(login).toContain('Taro.login()');
    expect(login).toContain('wechatLogin(');
    expect(login).toContain('/pages/privacy/index');
    expect(login).not.toContain('register(');
  });

  it('我的页提供注销账号、隐私政策与用户协议入口', () => {
    const profile = src('pages/profile/index.tsx');
    expect(profile).toContain('deactivateAccount');
    expect(profile).toContain('Taro.showModal');
    expect(profile).toContain('logout()');
    expect(profile).toContain('Taro.reLaunch');
    expect(profile).toContain('/pages/privacy/index');
    expect(profile).toContain('/pages/privacy/index?tab=agreement');
    expect(profile).toContain('30 天内');
  });

  it('公开玫瑰详情页提供举报入口，私密玫瑰不显示', () => {
    const rose = src('subpkg-garden/pages/rose/index.tsx');
    expect(rose).toContain('reportRose');
    expect(rose).toContain('Taro.showActionSheet');
    expect(rose).toContain('!rose.is_private');
    expect(rose).toContain('getToken()');
    expect(rose).toContain('举报已提交');
  });

  it('隐私政策与用户协议页面已注册，并支持协议 tab 与关于页入口', () => {
    const appConfig = src('app.config.ts');
    const privacy = src('pages/privacy/index.tsx');
    const about = src('pages/about/index.tsx');
    expect(appConfig).toContain("'pages/privacy/index'");
    expect(privacy).toContain('PRIVACY_POLICY_SECTIONS');
    expect(privacy).toContain('USER_AGREEMENT_SECTIONS');
    expect(privacy).toContain("params?.tab === 'agreement'");
    expect(privacy).toContain('LEGAL_UPDATED_AT');
    expect(about).toContain('/pages/privacy/index');
    expect(about).toContain('/pages/privacy/index?tab=agreement');
    expect(about).toContain('举报这朵玫瑰');
  });

  it('法律文案单源非空，覆盖微信登录、内容安全、举报与 30 天注销冷却', () => {
    expect(LEGAL_UPDATED_AT).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    expect(PRIVACY_POLICY_TITLE).toBe('隐私政策');
    expect(USER_AGREEMENT_TITLE).toBe('用户协议');
    for (const sections of [PRIVACY_POLICY_SECTIONS, USER_AGREEMENT_SECTIONS]) {
      expect(sections.length).toBeGreaterThan(0);
      for (const section of sections) {
        expect(section.title.length).toBeGreaterThan(0);
        expect(section.paragraphs.length).toBeGreaterThan(0);
        for (const paragraph of section.paragraphs) {
          expect(paragraph.trim().length).toBeGreaterThan(0);
        }
      }
    }
    const privacyText = PRIVACY_POLICY_SECTIONS.flatMap((s) => s.paragraphs).join('\n');
    const agreementText = USER_AGREEMENT_SECTIONS.flatMap((s) => s.paragraphs).join('\n');
    expect(privacyText).toContain('openid');
    expect(privacyText).toContain('msgSecCheck');
    expect(privacyText).toContain('30 天');
    expect(privacyText).toContain('注销账号');
    expect(agreementText).toContain('举报这朵玫瑰');
    expect(agreementText).toContain('30 天');
    expect(USER_AGREEMENT_SECTIONS.map((s) => s.title).join('\n')).toContain('用户内容与行为规范');
  });

  // 关 AI + 公开花圃降级口径（docs/sdd/miniprogram-ai-copy-cleanup/spec.md）：
  // 界面与协议不得宣称不存在的功能，残留文案植入任一处本组必须变红。
  it('种花成功页与关于页不宣称 AI 回应、社区与波形', () => {
    const plant = src('subpkg-garden/pages/plant/index.tsx');
    const about = src('pages/about/index.tsx');
    expect(plant).not.toContain('AI 正在聆听');
    expect(plant).toContain('留在你的花圃里');
    expect(plant).toContain('/subpkg-garden/pages/my/index');
    expect(about).not.toContain('AI 会为它生成');
    expect(about).not.toContain('社区情绪花园');
    expect(about).not.toContain('转化为波形');
    expect(about).not.toContain('公共花圃');
    expect(about).toContain('个人记录工具');
  });

  it('协议与隐私不写 AI、第三方 AI、点赞/接收人与公开花圃展示', () => {
    const legalText = [...PRIVACY_POLICY_SECTIONS, ...USER_AGREEMENT_SECTIONS]
      .flatMap((s) => [s.title, ...s.paragraphs])
      .join('\n');
    expect(legalText).not.toContain('AI');
    expect(legalText).not.toContain('点赞');
    expect(legalText).not.toContain('接收人');
    expect(legalText).not.toContain('公共花圃');
    expect(legalText).not.toContain('公开展示');
    // 存储地点与实际部署一致：境内部署切换前保留境外表述，不提前宣称境内。
    expect(legalText).toContain('境外');
    expect(legalText).not.toContain('境内');
  });

  it('示波器占位页不注册进提审包，也无跳转入口', () => {
    const appConfig = src('app.config.ts');
    expect(appConfig).not.toContain("root: 'subpkg-oscilloscope'");
    expect(appConfig).not.toContain('pages/oscilloscope/index');
    for (const page of [
      'pages/index/index.tsx',
      'pages/about/index.tsx',
      'pages/profile/index.tsx',
      'subpkg-garden/pages/plant/index.tsx',
      'subpkg-garden/pages/garden/index.tsx',
      'subpkg-garden/pages/my/index.tsx',
      'subpkg-garden/pages/rose/index.tsx',
    ]) {
      expect(src(page)).not.toContain('oscilloscope');
    }
  });
});
