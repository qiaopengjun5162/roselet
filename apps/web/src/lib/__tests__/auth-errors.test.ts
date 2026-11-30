import { registerErrorMessage } from "../auth-errors";

describe("registerErrorMessage", () => {
  it("网络错误提示换域名/稍后重试", () => {
    expect(registerErrorMessage(new Error("Failed to fetch"))).toContain("网络连接失败");
  });

  it("密码相关错误原样翻译", () => {
    expect(registerErrorMessage(new Error("密码错误"))).toBe("密码错误");
    expect(registerErrorMessage(new Error("该昵称已设置密码，请输入密码"))).toContain("已设置密码");
  });

  it("冷却期提示要求输入原密码", () => {
    expect(
      registerErrorMessage(new Error("该昵称正在冷却期内，请输入原密码恢复账号")),
    ).toContain("冷却期");
  });

  // 后端拒绝「昵称登录绑了钱包的账号」时，如果这里落回「登录失败，请重试」，
  // 用户就会在原地反复试同一个动作——错误提示的职责是给出下一步，不是报告失败。
  it("绑定钱包的账号要明确引导去钱包登录", () => {
    const active = registerErrorMessage(new Error("这个昵称已绑定钱包，请用钱包登录"));
    const cooling = registerErrorMessage(new Error("这个账号已绑定钱包，请用钱包登录恢复"));

    for (const message of [active, cooling]) {
      expect(message).toContain("钱包登录");
      expect(message).not.toBe("登录失败，请重试");
    }
  });

  it("Web3 收起时不再引导去钱包登录（那个页签不存在）", () => {
    const message = registerErrorMessage(
      new Error(
        "这个账号绑定了钱包，但本站正在暂停钱包登录，暂时无法用昵称进入；请联系管理员",
      ),
    );
    expect(message).toContain("暂未开放钱包登录");
    expect(message).not.toContain("切换到");
    expect(message).not.toBe("登录失败，请重试");
  });

  it("未知错误仍有兜底文案", () => {
    expect(registerErrorMessage(new Error("boom"))).toBe("登录失败，请重试");
    expect(registerErrorMessage(undefined)).toBe("登录失败，请重试");
  });
});
