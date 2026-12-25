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
});
