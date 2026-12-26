# Roselet 开发进度

## 当前状态

- 当前阶段：`Web 已上线运营；小程序上线代码已合入 main 并部署，等待真机与外部配置验收`
- 项目定位：`能用的产品已交付；下一步是补齐小程序发布配置并继续找人试用`
- 更新时间：`2026-12-26`（小程序上线代码已部署到生产 `9f17d91`；迁移 016/017 已执行；本地 `just ci-local` 四关实测 1071 项测试）

### 总体进度（2026-12-25 复核）

```text
产品功能        [##########] 100%  种花/花圃/详情/点赞/送礼/AI 回复/账号全通
工程质量        [##########] 100%  1071 测试全过，覆盖率全过门禁，本地四关全绿
生产部署        [##########] 100%  裸 IP 入口 200，浏览器冒烟 11/11，站外探活常开
Web3 / 会员     [##########] 100%  部署级开关已收起，线上全 false（按用户要求暂不上）
小程序落地      [#########-]  90%  代码与测试就绪，卡在 AppID 凭证 + 真机
真实用户验证    [#---------]   ~0%  唯一还在缺口上：需要 5 个真人试用
```

> 本段取代旧的「总体进度 75%」主观快照。数字来源：CI 日志 + 生产实测，不是估算。

## 最终目标

1. 做成一个可以公开访问、可分享、可持续演示的社区情绪花圃产品。
2. 先完成 Web 端稳定上线，再补齐小程序真机闭环。
3. 在真实用户试用后，验证产品价值，再决定是否继续做国际化和 Web3 扩展。

## 路线图

### Phase 1：产品内核完成

- 状态：`已完成`
- 目标：把 Roselet 做成一个完整可玩的产品，而不是只有 demo 页面
- 已完成：
  - 核心玩法：种花、花圃、详情、编辑、删除、点赞、送玫瑰、资料页
  - 核心体验：AI 回复、音效、动态背景、烟花、实时更新
  - 核心安全：JWT、Refresh Token、速率限制、私密玫瑰、账号软删除
  - 核心工程：WASM 业务下沉、测试覆盖率、CI、Docker、Swagger

### Phase 2：上线准备

- 状态：`进行中`
- 目标：把当前项目从“本地开发可用”推进到“外网可访问、可稳定演示”
- 当前小目标：
  - [x] 明确 Cloudflare 方案边界：Web 先上，后端按 API 分阶段迁移到 Workers
  - [x] 确定生产部署拓扑：Vercel Web + AWS Lightsail Rust API + Docker Postgres
  - [x] 补充部署文档、环境变量、服务器操作记录与故障处理
  - [x] 完成 Rust 后端线上环境并跑通基本冒烟检查
  - [x] 新增 GitHub Actions 自动构建 GHCR 镜像并部署到 Lightsail
  - [x] 修复自动部署 compose 项目名漂移，避免 `lightsail_*` 临时容器抢占端口或数据卷漂移
  - [x] 验证 `Deploy Backend` workflow 端到端成功，服务器已运行 GHCR 后端镜像
  - [x] 配置 Caddy HTTPS 临时域名，避免 Vercel HTTPS 页面调用 HTTP API 被浏览器拦截
  - [x] 将应用统计后台迁回 Rust `/api/stats`，减少 Worker 作为生产依赖
  - [x] 将 Vercel 生产环境变量切到 Lightsail HTTPS 后端并重新部署
  - [x] 完成线上 Web + Rust HTTPS 后端冒烟：注册、私密种花、详情、反馈、统计后台
  - [x] 新增 Cloudflare Pages 国内镜像 `https://roselet.paxonqiao.com`，解决国内访问 Vercel 困难的问题

### Phase 3：多端闭环

- 状态：`进行中`
- 目标：让小程序不只是“代码存在”，而是能真机走通核心路径
- 当前小目标：
  - [x] 接入微信登录：`wx.login()` → `/api/auth/wechat-login`，含服务端 `code2session`、昵称防冒用与 `msgSecCheck`
  - [x] 小程序内注销账号、隐私政策/用户协议页、公开玫瑰举报入口
  - [ ] 配置生产 `WECHAT_APP_ID` / `WECHAT_APP_SECRET`、备案 HTTPS 域名与微信 request 合法域名
  - [ ] 完成真机联调：登录、种花、花圃、详情、静默刷新、WASM
  - [ ] 补一轮小程序体验问题修复

### Phase 4：用户验证

- 状态：`进行中`
- 目标：验证 Roselet 是否真的让人愿意用，而不是只在代码层面完整
- 当前小目标：
  - [x] 增加公开使用动态页，用现有数据库聚合判断是否有人在用
  - [ ] 邀请至少 5 个真实用户试用
  - [ ] 收集反馈：注册是否顺滑、种花是否有表达欲、花圃是否有互动感
  - [ ] 以 100 个活跃注册用户作为是否买服务器/域名的第一条判断线
  - [ ] 根据反馈决定优先级：国际化 / 社交传播 / 运营玩法 / Web3

## 接下来 3 个小目标

1. 邀请 5 个真实用户试用 **`http://47.131.238.0`**（国内唯一可用入口；`sslip.io` 在国内解析不到，不要对外发）。转发时提醒：HTTP 明文，别用常用密码。
2. 观察 `/stats` 后台数据，判断是否接近 100 用户目标线；**跑过冒烟的账号会被注销掉**，不会灌水。
3. 小程序真机联调（需 AppID 凭证 + 真机）；正式域名按需再换，不阻塞上线。

## 下一步

- 我们下一步应该先做：`邀请真实用户试用线上 Web，并用 stats 后台观察是否有人在用`
- 当前已经完成：
  - `Vercel` 前端真实上线
  - `AWS Lightsail` 服务器创建并绑定静态 IP：`47.131.238.0`
  - `Rust Axum backend + Docker Postgres` 已在 Lightsail 启动
  - `Caddy` 已监听 `80` 并反代到后端 `3001`
  - `Caddy` 已通过 `roselet.47.131.238.0.sslip.io` 提供 HTTPS 入口，给 Vercel 前端使用
  - `Deploy Backend` GitHub Actions 已新增：CI 绿后构建 GHCR 镜像并 SSH 部署到 Lightsail
  - `scripts/lightsail-deploy.sh` 已固定 `COMPOSE_PROJECT_NAME=roselet`，避免自动部署生成第二套 compose 项目
  - `Deploy Backend` run `28082921658` 已成功，当前后端镜像为 `ghcr.io/qiaopengjun5162/roselet-backend:648d2747da283f3e956e44c3438e3337b980fe97`
  - `GET /health`、`GET /api/garden`、注册、种花、详情读取均已公网冒烟通过
  - Vercel 生产环境变量已切到 `https://roselet.47.131.238.0.sslip.io`
  - Vercel bundle 已确认包含新后端地址，未命中旧 Worker/localhost 地址
  - 线上冒烟通过：注册、私密种花、详情读取、反馈提交，公开花圃总数未被私密测试污染
  - `GET /api/garden` Worker 真实查 `Neon`
  - `GET /api/rose/:id` Worker 迁移完成，私有访问规则已对齐 Rust
  - `POST /api/auth/refresh` / `POST /api/auth/logout` Worker 最小闭环已迁移
  - `GET /api/stats` Worker 聚合统计已迁移
  - Rust `GET /api/stats` 已实现并要求 `ADMIN_USER_IDS` 管理员白名单
  - Web 已开始把 `refresh/logout` 和 `garden/rose detail` 切到 Worker 基址
  - Web 已新增 `/stats` 使用动态后台，显示 100 用户判断线进度
- 现在最有价值的动作变成：
  - 邀请真实用户试用线上 Web
  - 观察 `/stats` 后台数据和反馈
  - 再考虑正式域名、备份、监控和小程序上线

### Cloudflare 判断

- 当前结论：`可以部署，但推荐 Web 先上 Cloudflare，后端分阶段迁移`
- 详细路线图：`docs/CLOUDFLARE_DEPLOYMENT_ROADMAP.md`

### 当前最低成本部署判断

- 当前推荐：`Vercel + AWS Lightsail Rust backend + Docker Postgres`
- 对比文档：`docs/DEPLOYMENT_OPTIONS_COMPARISON.md`
- 当前操作手册：`docs/AWS_LIGHTSAIL_DEPLOYMENT.md`

### 当前免费部署方案

- 当前推荐：`Vercel + Neon Free + Cloudflare Workers（后端迁移中）`
- 详细方案：`docs/FREE_DEPLOYMENT_PLAN.md`
- 执行清单：`docs/FREE_DEPLOYMENT_CHECKLIST.md`
- 无绑卡迁移计划：`docs/CLOUDFLARE_MIGRATION_PLAN.md`

### 当前真实上线状态

- **唯一对外入口**：`http://47.131.238.0`（Caddy `:80` 按路径分流：`/api/*` → Rust Axum `3001`，其余 → Web `3000`）
  - 页面与 API 同源；前端镜像用 `NEXT_PUBLIC_API_URL=same-origin` 构建
  - ⚠️ HTTP 明文，没有 TLS；转发时提醒用户别用常用密码
- 境外 / 服务端排查入口：`https://roselet.47.131.238.0.sslip.io`（证书有效至 2027-01-20，但 **sslip.io 在国内解析不到，不要对外发**）
- 已下线的历史入口（**不要再对外发**）：
  - `https://roselet-web.vercel.app` —— 国内 DNS 污染，连不上
  - `https://roselet.paxonqiao.com` —— 域名已失效（`.com` 权威返回 NXDOMAIN）
- `Render` 与 `Koyeb` 在真实部署中都被支付验证拦住
- 后端：`AWS Lightsail 上运行 Rust Axum + Docker Postgres`
- 当前未完成：小程序真机闭环、异地备份（机器丢了备份一起丢，需对象存储凭证）
- 监控告警：已上线。站挂了 → `Uptime` 工作流每 15 分钟从站外探活；备份停了 → `Backup Monitor` 每天从站外读状态文件。两者都跑在 GitHub runner，机器挂了告警不会跟着挂。见 DEVLOG 三十五、三十九
- 备份：已上线（`scripts/lightsail-backup.sh` + 每日 04:00 定时器，每周一次真恢复演练，留 14 天），见 DEVLOG 三十二
- Worker API 起点：`apps/worker-api`
- Worker 当前已迁移：
  - `GET /health`
  - `GET /api/garden`
  - `GET /api/rose/:id`
  - `GET /api/stats`
  - `POST /api/auth/refresh`
  - `POST /api/auth/logout`
- Web 生产环境已统一指向 Rust HTTPS 后端。
- Worker 保留为历史免费迁移参考，不再是当前生产主线。

## 已完成

### 基础架构
- [x] Rust workspace + Axum 后端框架
- [x] Next.js 16 前端 + shadcn UI
- [x] pnpm monorepo 结构
- [x] PostgreSQL 数据库 + SQLx 迁移
- [x] GitHub Actions CI/CD

### 后端功能
- [x] POST /api/rose - 创建玫瑰（后台异步生成 AI 回复）
- [x] GET /health - 健康检查（数据库连接 + 版本信息）
- [x] GET /api/garden - 获取花圃（分页 + 颜色筛选）
- [x] GET /api/rose/:id - 获取单朵玫瑰
- [x] PUT /api/rose/:id - 编辑玫瑰（仅创建者）
- [x] DELETE /api/rose/:id - 删除玫瑰（仅创建者）
- [x] POST /api/auth/register - 用户注册（JWT）
- [x] POST /api/auth/deactivate - 注销账号（软删除 + 30 天冷却期恢复）
- [x] GET /api/my/roses - 获取个人花圃（需 JWT，分页）
- [x] GET /api/user/profile - 用户资料 + 种花统计（需 JWT）
- [x] POST /api/rose/:id/like - 点赞/取消点赞（需 JWT）
- [x] GET /api/ws - WebSocket 实时推送
- [x] GET /api/openapi.json - OpenAPI 3.0 规范
- [x] GET /api/stats - 应用使用统计后台（需 JWT + ADMIN_USER_IDS 管理员白名单）
- [x] AI 个性化回复（OpenAI 兼容 API，后台异步）
- [x] 输入验证（颜色、字段长度、至少一个字段）
- [x] thiserror 错误处理（404/400/403/500 区分）
- [x] CORS 配置
- [x] JWT 认证（jsonwebtoken v9）
- [x] 钱包登录 / 会员身份（SIWS：challenge + ed25519 验签 + wallet_address 落库）
- [x] 会员接口服务端鉴权（上链 / NFT / IPFS 要求绑定钱包且签名钱包一致）
- [x] tracing 结构化日志（tracing-subscriber）
- [x] Swagger API 文档（/swagger）

### 前端功能
- [x] 首页：规则介绍 + "种一朵玫瑰"按钮
- [x] 种花页：交互式玫瑰（3 个可点击热点）+ 对话框输入 + 种植成功动画
- [x] 花圃页：分页加载 + 卡片展示 + WebSocket 实时更新 + 颜色筛选
- [x] 玫瑰详情页：/rose/[id] + 编辑/删除（owner）+ 点赞 + AI 回复展示
- [x] 登录页：昵称注册 + JWT 存储
- [x] 登录页：钱包登录页签（连接钱包 + 签名，首次自动建号）
- [x] 会员中心：/membership（绑定钱包、加入时间、权益、签名会话状态）
- [x] 统一钱包入口：链注册表 + `WalletPicker` 分组选择（Solana 就地连接 / Aleo 页内），导航只留一个入口
- [x] 登录页：支持冷却期账号恢复提示
- [x] 导航栏：登录状态 + 昵称显示 + 登出 + 我的花圃 + 资料链接
- [x] 个人花圃页：/my + 只显示自己的玫瑰
- [x] 用户资料页：/profile + 种花统计
- [x] 资料页：注销账号入口 + 冷却期说明
- [x] 关于页：/about + /health 状态 + 帮助折叠 + 反馈表单 + 联系方式
- [x] 音效系统（Tone.js）：种植/点赞/通知/背景音乐 + 静音切换（默认开启）
- [x] 响应式布局
- [x] 深色星空主题（毛玻璃卡片 + 霓虹发光）
- [x] 日夜动态背景（8 时段渐变，跟随系统时间）
- [x] 种花成功烟花粒子动画
- [x] 种花/点赞强制登录，登录后跳回原页面
- [x] 玫瑰点击绽放特效（全局 click → 玫瑰 emoji 弹出动画）
- [x] 玫瑰→声音融合：详情页"听这朵玫瑰" + 成功页自动播放 + 卡片悬停音效
- [x] 情绪示波器：预设模式 + 文字输入实时驱动音乐（TextAnalyzer 接口）

### 测试
- [x] 149 个后端测试
- [x] 153 个 Rust WASM/推荐模块测试
- [x] 208 个 Web 前端测试（30 套件）
- [x] 66 个小程序测试（6 套件）
- [x] 39 个 Agent API 测试（6 套件）
- 注：以上为阶段性统计，可能滞后；最新数值以 CLAUDE.md「测试状态」段与 CI 为准。
- [x] 覆盖率（2026-12-25 本地 `ci-local` 实测）：Rust workspace 90.37% 行覆盖（2026-11 本地 llvm-cov 快照，CI 不跑 llvm-cov）；Web 91.13% statements / 93.77% lines / 80.84% branches / 86.34% functions；小程序 99.39% statements / 100% lines / 97% branches / 100% functions；Agent API 97.25% statements / 97.25% lines / 94.11% branches
- [x] 覆盖率门禁：Web + 小程序 + Agent API 已接入本地脚本与 CI
- [x] 质量门禁：TypeScript、ESLint、cargo-deny、Next build、小程序 build 已接入本地 justfile 与 CI
- [x] RoseCard 通用组件（消除 garden/my 重复代码）

### 部署
- [x] Docker 一键部署（docker-compose：PostgreSQL + 后端 + 前端）
- [x] Swagger API 文档（/swagger，OpenAPI 3.0）

### WASM 推荐模块
- [x] 纯 Rust → WASM 智能内容推荐（crates/recommend）
- [x] 中文关键词词典（45 个词，8 个分类）
- [x] 花语数据库 + 主题推荐 + 颜色推荐算法
- [x] 种花页面集成推荐卡片
- [x] wasm-pack 构建流程（112KB）
- [x] emotion.rs：analyze_text() WASM 函数，48 关键词，三类情绪权重评分

### 文档
- [x] README.md（英文）+ README_zh.md（中文）
- [x] CONTRIBUTING.md（英文）
- [x] CLAUDE.md / DEVLOG.md / PROGRESS.md
- [x] Rust Dev Workflow 经验库：`docs/RUST_DEV_WORKFLOW_EXPERIENCE.md`
- [x] 小程序云测验收流程：`docs/MINIPROGRAM_CLOUD_TEST.md`（含 AIMonkey / AI 自定义测试）
- [x] Tauri Spike 方案：`docs/TAURI_SPIKE.md`
- [x] 多语言策略：`docs/I18N_STRATEGY.md`（当前默认中文，后续 i18n 优先 Rust WASM 单一事实来源）

## 最近完成（会话 #29–43）

### 覆盖率提升（会话 #29）
- [x] 私密玫瑰后端访问控制补齐：公共花圃隐藏、详情仅 owner、非 owner 点赞返回 404、公共 WebSocket 不广播
- [x] Web 创建玫瑰正确传递 `is_private`，详情请求带认证头
- [x] 后端集成测试改为生产 `create_app` 路由，避免测试路由与线上路由分叉
- [x] 后端测试清库改为 `TRUNCATE ... RESTART IDENTITY CASCADE`，清理 likes/refresh_tokens/feedbacks 残留
- [x] Web 覆盖 RosePlayer、音频、WASM wrapper、认证刷新、反馈、Nav、Fireworks、详情编辑删除等路径
- [x] 修复星尘粒子 `left` 随机数缺少 16-bit mask 导致越界的问题

### 当前测试状态（2026-12-25 本地 `just ci-local` 四关实测）
> 旧快照（297/208/66/16 = 587）已于 2026-12-01 作废，根 CLAUDE.md「测试状态」段为权威。
- Rust nextest: 409 passed / 1 skipped（`--workspace --all-features -j1`）
- Web Jest: 540 passed（72 suites）
- Miniprogram Jest: 83 passed（8 suites）
- Agent API Vitest: 39 passed（9 files）
- Total: **1071 passed / 1 skipped**
- Rust llvm-cov workspace: 90.37% 行覆盖（本地快照；CI 不跑 llvm-cov）
- Web Jest coverage: 91.13% statements / 93.77% lines / 80.84% branches / 86.34% functions
- Miniprogram Jest coverage: 99.39% statements / 100% lines / 97% branches / 100% functions
- Agent API Vitest coverage: 97.25% statements / 97.25% lines / 94.11% branches
- Frontend and Agent coverage gate: `pnpm test:coverage` / `just coverage`
- Quality gates: `just typecheck` / `just lint` / `just audit` / `just next-build` / `just miniprogram-build`
- Worker API 已不在 CI 四 job 内，不计入总数。

### Rust WASM 架构深化
- [x] `audio.rs`：玫瑰属性→示波器音频参数（12 tests）
- [x] `color.rs`：颜色元数据单一事实来源（3 tests），Web + 小程序同源
- [x] `offline.rs`：乐观更新和花圃缓存合并规则（Web IndexedDB + 小程序 wx storage 已接入）
- [x] 双令牌静默刷新拦截器（小程序 request.ts，Promise 并发锁）
- [x] storage.ts 新增 getRefreshToken/setRefreshToken/logout 清除 refresh key

### DRY 大扫除（净删 ~500 行 TS）
- [x] 删 miniprogram/utils/validate.ts（plant.rs 已覆盖）
- [x] 删 miniprogram/utils/constants.ts（color.rs 替代）
- [x] rose-sound.ts：删除 TS fallback，强制 WASM，playRose→playWithParams
- [x] text-to-sound.ts：135行→35行，删 LocalKeywordAnalyzer（emotion.rs 替代）
- [x] 删 52 个 TS 算法测试（Rust 侧已覆盖）
- [x] Web rose-card.tsx + rose/[id]/page.tsx：COLOR_MAP → colorEmoji/colorLabel

### 关于&反馈功能
- [x] `migrations/007_create_feedbacks.sql`：feedbacks 表
- [x] `routes/feedback.rs`：POST /api/feedback（匿名/登录均可提交，登录用户关联 user_id）
- [x] `/api/feedback` 后端路由注册 + OpenAPI 文档 + 8 个集成测试

### 送玫瑰功能（会话 #37）
- [x] `migrations/009_add_recipient.sql`：roses 表加 `recipient_nickname` + `recipient_user_id`
- [x] CreateRose 加 recipient 字段，种花时查/建接收人，防止送给自己
- [x] `GET /api/my/roses?view=received` 查看收到的玫瑰
- [x] get_rose 允许接收人查看私密玫瑰
- [x] WASM `build_plant_body` 支持 recipient_nickname
- [x] 前端种花页加「送给谁？」输入框，按钮文案联动
- [x] RoseCard + 详情页显示赠送关系

### 可选密码 + 生产安全加固（会话 #37）
- [x] `migrations/010_add_passphrase.sql`：users 表加 `passphrase_hash`
- [x] 三态认证路由：新用户 / 无密码老用户 / 有密码验证
- [x] 密码哈希：SHA-256 → Argon2id（OWASP 推荐，内存硬度防 GPU 爆破）
- [x] CORS：`AllowOrigin` 改为 `ALLOWED_ORIGINS` 环境变量
- [x] 速率限制：接入 register + create_rose 路由
- [x] JWT 强制：生产环境用默认密钥拒绝启动
- [x] docker-compose.yml 加 `NODE_ENV` + `ALLOWED_ORIGINS`

### 文档
- [x] `docs/PRESENTATION.md`：分享讲稿
- [x] `docs/GIFT_ROSE.md`：送玫瑰需求文档
- [x] `docs/screenshots/`：6 张界面截图

## 待办

- [x] **部署上线**：AWS Lightsail + Caddy `:80` 同源分流，唯一对外入口 `http://47.131.238.0`（2026-12-01 复核 `/health`、`/`、`/plant`、`/login`、`/garden` 均 200；`sslip.io` 国内解析不到，不对外发）
- [x] **小程序上线代码缺口**（2026-12-25）：微信登录 `wx.login()` → `/api/auth/wechat-login`、微信绑定防昵称冒用、内容安全 `msgSecCheck`（失败 fail-open）、注销账号、隐私政策/用户协议、公开玫瑰举报；后端 237 测试、小程序 83 测试通过，`wechat-launch.test.ts` 守住入口与文案单源
- [x] **小程序上线代码发布**（2026-12-26）：`feat/miniprogram-launch` 合入 `main`（`9f17d91`），CI 四关通过，`Deploy Backend` 已把后端/Web 切到新镜像并执行迁移 `016` / `017`；微信登录在未配凭证前按预期返回 503
- [ ] **小程序发布外部配置与真机联调**：`WECHAT_APP_ID` / `WECHAT_APP_SECRET` 写入服务器 `.env.production`；`roselet.ccwu.cc` 配 DNS + Caddy HTTPS + ICP 备案并加入微信 request 合法域名；AppID 真机验证双令牌 + WASM 花瓣 —— 需要真机和微信开发者工具
- [ ] **找 5 个真实用户试用**：目前唯一真正的产品验证动作，用 `/stats` 看数据（跑过冒烟的账号已注销）
- [ ] **多语言 Spike**：若试用反馈需要英文，再按 `docs/I18N_STRATEGY.md` 从 Rust `Locale` + WASM 文案映射开始（按需，不预设）
- [ ] Web3 / Grant 功能（Base、Aleo、Solana 本地闭环已实现，待真实 testnet 结算）
  - 已实现：公开玫瑰的 ERC-721 链上纪念版、交易回执验证、详情页钱包入口
  - 已实现：Aleo `PrivateRose` / `RoseShare` record、浏览器 Rust WASM 承诺、Leo Wallet Testnet 交易入口 `/private-vault`
  - 当前上链内容：精选一句话（≤200字）+ 颜色，完整内容留链下
  - Aleo 隐私边界：原文和本地 AI 回应不发后端，钱包只提交四个不可逆 `field`
  - 已实现：Solana Devnet x402 付费 reflection HTTP API 和 MCP tool，复用 Rust WASM 推荐核心
  - 已验证：官方 facilitator 能力发现、HTTP 402 协商、客户端签名重试、交易模拟、MCP 初始化/工具发现/未支付调用
  - 待完成：部署 Aleo testnet program，并用有测试余额的 Leo Wallet 完成端到端交易
  - 待完成：从 Circle Faucet 领取 Devnet USDC 后完成真实结算
