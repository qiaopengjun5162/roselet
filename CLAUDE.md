# CLAUDE.md - Roselet

> **新会话开始时，先读 `DEVLOG.md` 了解上次进度。**

## 项目简介
Roselet 是一个社区破冰互动 Web 应用：用户种下玫瑰（感恩）、花苞（期待）、尖刺（焦虑），形成社区花圃。

## 技术栈
- 后端：Rust（**MSRV 1.85**，见根 `Cargo.toml` 的 `rust-version`；本地 `rustc 1.98.1` 实测通过）+ Axum + SQLx + PostgreSQL（端口 3001）
- 各 crate 的具体依赖版本以 `crates/*/Cargo.toml` 为准，本文档不硬编码版本号，避免与代码漂移。
- 前端：Next.js 16 + shadcn UI + pnpm + Tone.js（端口 3000）
- 小程序：Taro 4 + React 18 + TypeScript + WXWebAssembly
- 数据库：PostgreSQL（本地 roselet 数据库）
- AI：OpenAI 兼容 API（异步生成个性化回复）
- WASM：Rust → wasm-bindgen（客户端智能推荐 + 情绪分析）
- 部署：Docker Compose（一键启动）
- 版本与 MSRV：依赖精确版本见各 crate 的 Cargo.toml；MSRV 声明为 Rust 1.85（由依赖树推导的下限，非强制选依赖，需 resolver 3 / edition 2024 才生效）

## 项目结构
```
roselet/
├── apps/web/          # Next.js 前端
├── apps/miniprogram/  # Taro 微信小程序
├── apps/agent-api/    # Solana + GOAT x402 HTTP / MCP
├── packages/core/     # 共享 TypeScript 类型
├── crates/backend/    # Rust Axum 后端
├── crates/recommend/  # Rust WASM 推荐模块
├── Cargo.toml         # Rust workspace
└── package.json       # pnpm workspace
```

## 架构原则（最高优先级）

**90/10 Rust-TS 架构**：Rust WASM 承载全部业务逻辑，TS 退化为纯平台调用层 + UI 渲染壳。

**铁律（违反即错误）：**
- **Rust WASM 拥有（`crates/recommend/src/`）**：业务算法、数据校验、状态机、颜色元数据、音频参数映射、情绪分析、花瓣轨迹、天空时段、粒子生成、日期格式化、花圃布局、表单验证、推荐引擎、敏感词检测、字符串处理
- **TS 仅拥有**：`fetch()` / `localStorage`、Web Audio API / Tone.js 扬声器、Taro API / wx.request、React/Taro 组件渲染、Tailwind CSS 样式
- **判断标准**：凡是可以写 Rust 单元测试的逻辑，一律不留在 TS 里。新增功能必须先问"这个逻辑能不能放进 `crates/recommend/src/`？"
- **TS 文件里的 `if/switch/for/while` 必须能解释为什么不能是 Rust WASM 调用**
- **多语言原则**：当前默认中文，暂不产品化完整中英文切换；若启动 i18n，跨端文案、日期、颜色、情绪、花语、主题推荐、AI prompt 等可测试本地化逻辑优先放 Rust WASM，策略见 `docs/I18N_STRATEGY.md`

认证：双令牌 (Access 15min + Refresh 30天，DB 存 SHA-256 哈希)，令牌桶限流 30req/60s。
Web + 小程序：401 → 静默刷新（Promise 复用锁防并发）→ 原请求重试。
账号注销：软删除 + 30 天冷却期；冷却期内同昵称登录恢复原账号（**仅限没有绑定钱包或微信的账号**——昵称是花圃里公开展示的，绑了钱包必须走 SIWS 验签，绑了微信必须走微信登录，见 `SECURITY.md` 4.1），过期后旧账号昵称匿名化、清空钱包与微信绑定并释放。
玫瑰种下后的正文内容不可修改，也暂不提供删除入口；`PUT /api/rose/{id}` 只做 owner 设置更新，目前仅允许公开转私密，或为「公开且未送礼」的玫瑰补填 `recipient_nickname` 完成送礼。

## 测试状态
> 以下为 **2026-12-25 本地 `just ci-local`（四关与 CI 等价）实测值**，四个 job 全绿。数字会随提交变化，**以 CI 最新执行为准**；跨文件若与此冲突以此处为权威。
```
Rust workspace: 409 passed / 1 skipped (cargo nextest --workspace --all-features -j1)
Web frontend:   540 passed (72 suites)
Miniprogram:     83 passed (8 suites)
Agent API:       39 passed (9 files)
Total:         1071 passed / 1 skipped
注：Worker API 不在 CI 四 job 内，已不是生产主线，不再计入总数。

llvm-cov (workspace, 2026-11 本地快照；CI 不跑 llvm-cov): 90.37% 行覆盖 / 88.41% region
  100%: flowers, petal, sky, keywords, pagination, user, docs, state
  99%+: garden (99.61%)
  97%+: audio (97.87%), api_client (98.15%)
  96%+: color (96.39%), fireworks (96.30%)
  90%+: plant (93.06%), emotion (91.43%), store (90.21%), rose routes (94.87%)

Jest coverage (同一本地 ci-local run):
  Web: 91.13% statements / 93.77% lines / 80.84% branches / 86.34% functions
  Miniprogram: 99.39% statements / 100% lines / 97% branches / 100% functions
Vitest coverage (同一本地 ci-local run):
  Agent API: 97.25% statements / 97.25% lines / 94.11% branches
Coverage gates:
  pnpm test:coverage  # Web + Miniprogram + Agent API coverage threshold
Quality gates:
  pnpm typecheck      # Web + Miniprogram + Agent API tsc
  pnpm lint           # Web ESLint
  cargo deny check    # Rust dependency audit
  cd apps/web && pnpm build  # Next production build
  cd apps/miniprogram && pnpm build:weapp  # Taro production build
  pnpm agent:build    # Agent API production build
```

> 注：以上数字为最近一次快照，精确计数以 CI（`cargo nextest` / `pnpm test:coverage`）实测为准；CLAUDE.md 与 PROGRESS.md 以本段为权威，可能滞后于最新提交。

## WASM 模块清单（crates/recommend/src/）
| 模块 | 功能 | WASM 导出 |
|------|------|----------|
| `emotion.rs` | 文本→情绪→音频参数 | `analyze_text` |
| `audio.rs` | 玫瑰属性→示波器参数 + 音频互斥策略 | `rose_to_sound_params_wasm`, `audio_playback_policy_wasm` |
| `color.rs` | 颜色元数据（emoji/label） | `color_emoji`, `color_label`, `color_options` |
| `petal.rs` | 确定性花瓣轨迹（seed） | `generate_petals_wasm` |
| `datefmt.rs` | 日期格式化（中文） | `format_date_wasm` |
| `garden.rs` | 花圃布局 + 过滤 | `compute_layout`, `filter_roses` |
| `plant.rs` | 种花表单校验 | `validate_plant_input`, `format_plant_request_wasm` |
| `store.rs` | 全局状态机 | `store_dispatch`, `store_get_snapshot` |
| `api_client.rs` | URL/请求体构造 | `build_garden_url`, `build_plant_body` |
| `fireworks.rs` | 烟花粒子生成（seed RNG） | `burstFireworks`, `getFireworkLaunches` |
| `offline.rs` | 乐观更新 + 花圃缓存合并 | `build_optimistic_rose_wasm`, `apply_garden_cache_action_wasm` |
| `aleo.rs` | Aleo 私密记录的 domain-separated commitments | `build_aleo_vault_inputs_wasm` |

## 已知坑（勿重踩）
- **Swagger UI / 构建阻塞（已根治）**：`/swagger` 路由返回手写的 `swagger.html`，运行时经 unpkg CDN 加载 Swagger UI 资源。原先依赖 `utoipa-swagger-ui` 是死依赖（代码从未 `use` 它或调用 `SwaggerUi`），其 build script 会在编译期从 GitHub 下载 Swagger UI 压缩包（`curl` SSL 超时 exit 28），使 `cargo build` 在受限网络下卡死；**已移除该依赖**，无代理也能干净构建。若需页面也完全离线，再把 `swagger.html` 里的 unpkg 链接改为 vendored 资源即可。
- **reqwest 测试 502**：本地开启 Clash 代理时，加 `NO_PROXY=localhost,127.0.0.1`
- **wasm-opt bulk-memory**：Cargo.toml 设 `wasm-opt = false`
- **小程序 document.baseURI**：Webpack BannerPlugin 注入 document mock（非运行时 polyfill）
- **小程序 typecheck 依赖 WASM pkg**：`src/utils/wasm.ts` / `useWasmStore.ts` 动态 import `../../pkg/roselet_recommend`；CI 干净 checkout 时必须先 `wasm-pack build --out-dir ../../apps/miniprogram/pkg` + `node scripts/patch-wasm.js`，再跑 `pnpm --filter @roselet/miniprogram typecheck`
- **小程序离线花圃缓存**：wx storage 只保存公共花圃快照；`set/optimistic_create/confirm_create/reject_create` 必须经 `offline.rs` 的 `apply_garden_cache_action_wasm`，不要在 TS 复制合并规则
- **小程序预构建 JSON 请求体**：`createRose()` 使用 Rust `build_plant_body` 的 JSON 字符串；`request.ts` 必须识别字符串 body 并原样传给 `wx.request`，避免二次 JSON 编码
- **微信登录与账号占用（2026-12-25）**：小程序只走 `POST /api/auth/wechat-login`，由后端用 `code2session` 把 `wx.login()` 的一次性 code 换成 openid，绝不信任客户端传来的 openid；`users.wechat_openid` 唯一索引，注销冷却期内同一微信登录恢复，冷却过期匿名化时清空 openid。已绑定微信的账号不能再走昵称注册或昵称恢复（否则昵称可冒用他人账号）；昵称唯一占用检查同时覆盖未过期的软删除账号。`WECHAT_APP_ID` / `WECHAT_APP_SECRET` 只留在服务端环境变量，两项必须同时配置，缺一项时登录接口保持 503。
- **内容安全与举报（2026-12-25）**：首次微信昵称、种花文字、收花人昵称与反馈在用户绑定微信 openid 时走 `msgSecCheck`；命中 87014 直接拒绝（400），微信接口或网络故障只记日志并放行（fail-open），不能因为微信抖动堵死种花主路径。举报 `POST /api/rose/{id}/report` 只允许公开玫瑰，需登录 + 按举报人限流；管理员收件箱 `GET /api/admin/reports` 复用 `ADMIN_USER_IDS` 白名单。微信登录与举报属于普通功能，不得被 Web3 gate 关掉（`routes/features.rs` 单测守住）。
- **小程序协议与隐私**：隐私政策、用户协议单源在 `packages/core/src/legal.ts`，小程序「协议与隐私」页、登录页与关于页入口都读它；30 天注销提示和举报原因文案需与协议及后端保持一致。`apps/miniprogram/src/__tests__/wechat-launch.test.ts` 守住登录方式、注销入口、举报入口与法律文案。
- **wasm-bindgen Option<&str>**：改用 `&str`，空字符串表示 None
- **后端集成测试共享 DB**：`create_test_app()` 必须 `TRUNCATE feedbacks, refresh_tokens, likes, roses, users RESTART IDENTITY CASCADE`；nextest 用 `-j1` 避免并发清库互踩
- **Next 构建不依赖 Google Fonts**：避免 `next/font/google` 在受限网络里拖垮 build；全局字体走系统中文字体栈
- **pnpm 沙箱 fetch failed**：Codex 沙箱内 `pnpm exec` / `pnpm test:*` 可能触发 `[ERROR] fetch failed`；优先用已安装依赖重跑，必要时按审批走外部执行
- **cargo deny advisory DB**：沙箱内可能因 `~/.cargo` 只读或网络失败不能更新 advisory DB；本地用 `https_proxy=http://127.0.0.1:7890 cargo deny check`
- **虚拟 Cargo workspace clippy**：根目录没有 default-members 时，质量门禁显式跑 `cargo clippy --workspace --all-targets --all-features --tests --benches -- -D warnings`
- **后端 nextest 本地 DB**：沙箱内可能因本地数据库连接 `Operation not permitted` 失败；用 `NO_PROXY=localhost,127.0.0.1 cargo nextest run --workspace --all-features --no-fail-fast`
- **已发布迁移不可改写**：`crates/backend/migrations/*.sql` 一旦在线上执行过，后续只能新增 migration，不能改旧文件哪怕只是注释；`sqlx` 会在启动时校验 checksum，不一致就报 `VersionMismatch(n)`
- **Solana 会员上链核验**：`POST /api/rose/{id}/solana` 只有在后端配置了 `SOLANA_RPC_URL` 时才会用 `getTransaction` 核验交易（签名 / 付款钱包 / Memo 程序 / 交易成功 / memo 内含该 rose id 防重放）；未配置则跳过核验，生产必须配，否则可存入伪造引用。前后端 RPC 必须指向同一集群（后端 `SOLANA_RPC_URL` ↔ 前端 `NEXT_PUBLIC_SOLANA_RPC_URL`），且前端 Memo 程序 ID 必须落在后端 `MEMO_PROGRAM_IDS` 白名单内——官方标准 ID 是 `MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr`（`MemoSqLa…` 是 v3 变体，也接受）。后端只存链上引用，绝不接触钱包私钥。
- **Web3 有一层部署级开关（2026-11-30）**：整个 Web3 层可以用 `WEB3_ENABLED` 一次性收起，默认 `false`——新部署、新 checkout 默认只有主流程（起名、种花、逛花圃），这是刻意的：Web3 的每一块都依赖外部设施（RPC、合约、IPFS 凭据、浏览器钱包），没配好就露出来只会变成「按钮点了 503」。子开关 `WEB3_MEMBERSHIP` / `WEB3_ONCHAIN` / `WEB3_NFT` / `WEB3_IPFS` / `WEB3_ALEO` 可单独暂停一项，留空 = 跟随默认（**空字符串算未设置，不是 false**，否则 compose 的 `KEY: ${KEY:-}` 会把默认值悄悄覆盖掉）。
  - **单一真相在后端**：`Config::features` 读环境变量，`GET /api/features` 对外公布，前端运行时拉取（`app/features-context.tsx` + `lib/features.ts`，localStorage 只做首帧缓存，请求失败一律 fail-closed）。**禁止用 `NEXT_PUBLIC_*` 承载这个开关**——那是构建期注入，改一次要重建 web 镜像，前后端两份配置还会漂移。
  - **服务端必须真拦**：`routes/features.rs` 的 `web3_gate` 中间件按路径把钱包登录、上链、NFT、IPFS 打成 503（`code: web3_disabled`）。新增任何 Web3 路由时，**同时**在 `required_feature()` 里登记路径——只加前端 gate 等于没关。
  - **前端入口一律走 `MemberOnly`**：它现在同时判断「部署开了没有」（`useWeb3Features`）和「这个人是不是会员」。子能力用 `requires="onchain" | "nft" | "ipfs" | "aleo"` 收窄，暂停一项不该把整块会员功能带走。会员身份不能绕过部署开关。
  - 直接输网址进来的页面（`/membership`、`/private-vault`）要显示 `Web3ClosedNotice` 而不是 404；用 `useFeatures().ready` 区分「还没问到」和「问了是关的」，否则网络正常时也会闪一下「暂未开放」。
- **会员身份的判定边界（2026-11-25 重做）**：默认普通模式仍然必须**零 Web3 痕迹**，但会员不再是前端开关。`membership-context.tsx` 里 `isMember` 只是「会员视图」开关，`hasMembership` 才是身份，来源于账号的 `users.wallet_address`。该字段只能由 `POST /api/auth/wallet/verify` 在验签通过后写入（Sign-In With Solana：`challenge` 发一次性 nonce + 待签消息，5 分钟过期、单次使用，后端用 ed25519 对**存储的原文**验签）。`verify` 带 Bearer token 时是「绑定钱包到当前账号」，不带时是「钱包登录/注册」；带 token 但 token 无效必须 401，**绝不回落成注册**，否则过期 token 会把一个人拆成两个账号。会员功能（`/api/rose/{id}/solana`、`/api/rose/{id}/solana/nft`、`/api/ipfs/upload`）统一用 `auth::require_member_wallet` 做服务端鉴权，并要求请求里的钱包地址等于绑定地址；前端 gate 只是体验层，绕过它也必须被后端拒绝。`/private-vault` 直接输网址时同样按 `hasMembership` 拦截。新增任何会员能力时，先加后端校验，再加前端入口。
  - **Web3 UI 一律走统一门闩（2026-11-17 补）**：`components/member-only.tsx` 的 `MemberOnly` 是唯一入口级开关，所有 Web3 UI——首页 / 种花页的 Aleo Vault 链接、`/private-vault` 整页、详情页的 `RoseMemorial` / `RoseSolanaMint` / `RoseNftMint`、右上角会员面板——都必须包它，不要再在组件里各写一套 `isMember` 判断。历史教训：此前只有详情页两个组件各自 gate，结果首页、种花页、独立 Aleo 页面和 Base 纪念版四处把「连接钱包 / 上链」直接暴露给所有普通用户，违背本条「零 Web3 痕迹」规则。独立 Web3 页面要连**直接输网址**也拦住：非会员只显示「切换到会员版」提示卡，且不要实例化钱包适配器（把 `new LeoWalletAdapter` / `WalletProvider` 放进会员分支的子组件）。会员模式要有可见状态条（`membership-banner.tsx`）和随时退出入口，不能只弹一个浮层。读会员状态一律用 `useOptionalMembership()`（无 Provider 返回 null），只有确定在 Provider 内（如 `MembershipPanel`）才用会抛错的 `useMembership()`；`RoseSolanaMint` 等组件保持「外层判断会员 + 内层才有 hooks」两层结构。`isMember` 现在是「已开通会员 + 主动进入会员视图」，未绑定钱包的账号无论怎么点都不会变 true。
  - **钱包连接只能有一个入口（2026-11-25 补）**：链和钱包的清单统一登记在 `lib/wallet-chains.ts`，UI 统一走 `components/wallet-picker.tsx`，导航里唯一入口是 `components/connect-wallet-button.tsx`。禁止再在页面里手写「检测到 N 个钱包 → 每个钱包一个按钮」的列表——登录页、会员中心、上链面板曾各自维护一份，改一处文案就要同步三处，且安装链接会漂移。加新链只改注册表：`mode: "inline"`（Wallet Standard，可在原地连）或 `mode: "external"`（provider 必须只挂在该链页面，如 Aleo 的 `WalletProvider`——不要为了「统一」把它提升到根布局，否则普通模式会整包打进 Leo SDK，违反零 Web3 痕迹）。不引入 Reown AppKit / Web3Modal：它们覆盖 EVM/Solana/Bitcoin/TON/TRON 但**不支持 Aleo**，接进来只会变成「Reown 一个入口 + Aleo 一个入口」，还多一个 projectId 依赖和 700KB 包体。导航里不要再并排放「会员」和「连接钱包」两个图标（375px 已经挤满）：连接钱包按钮本身就是会员入口，无 Provider 时才回退成静态 `/membership` 链接。
- **托管 Postgres TLS**：Neon / Render Postgres 需要 `sqlx` 启用 `runtime-tokio-rustls`，只开 `runtime-tokio` 会在编译期 SQLx 宏连接和运行期连库时报 “TLS upgrade required”
- **Jest 生成物冲突**：`next build` / Playwright / WASM 会生成重复 package metadata；`apps/web/jest.config.ts` 必须忽略 `.next`、`playwright/.cache`、`public/wasm`
- **小程序云测**：必须上传体验版或线上版，开发者/管理员身份进入；本地 Jest 仍是提交前门禁，云测用于真机兼容、黑白屏、性能和 JsError 验收
- **AIMonkey**：云测 AI Monkey 会生成可回放 Minium 代码；不支持智能化 Monkey 的前置步骤，固定账号状态优先用测试账号或 Minium 自定义用例
- **AI 自定义测试**：适合把明确业务路径写成自然语言用例；成功结果仍需人工核对报告截图和生成的 Minium 代码，再沉淀为确定性回归
- **认证状态码语义**：缺 token / token 过期 / token 无效返回 401，让前端触发静默刷新；已认证但 owner 不匹配才返回 403/404
- **账号软删除**：所有需要登录身份的后端路由都必须校验 `users.deleted_at IS NULL`；否则旧 access token 在 15 分钟有效期内会继续操作已注销账号
- **注销撤销 token**：Web 端 `/api/auth/logout` 发送的是 refresh token，后端不能只按 access token 解析，必须支持按 refresh token 哈希撤销
- **i18n 不要前端分叉**：当前不做完整双语；后续若加中英文，先加 Rust `Locale` 和 WASM 本地化表，再让 Web / 小程序读取同一套结果
- **git push**：必须用 `https_proxy=http://127.0.0.1:7890 git push`
- **Worker 最小测试**：`apps/worker-api` 当前把 Worker 编译和 Node 测试分开；先跑 `pnpm worker:typecheck`，再跑 `pnpm worker:test`
- **Worker NodeNext 导入**：`apps/worker-api` 内部相对导入在可复用模块里显式写 `.js` 扩展名，避免 NodeNext 编译失败
- **当前生产后端**：AWS Lightsail `http://47.131.238.0`，Caddy 监听 `80` 按路径分流：`/api/*` → Rust Axum `3001`，其余 → Web `3000`（页面与 API 同源）。`https://roselet.47.131.238.0.sslip.io` 已配好证书，但 **sslip.io 在国内解析不到**，只留作境外 / 服务端排查入口，不要对外发。操作记录见 `docs/AWS_LIGHTSAIL_DEPLOYMENT.md`
- **唯一对外试用入口**：`http://47.131.238.0`。历史入口 `roselet-web.vercel.app`（国内 DNS 污染）、`roselet.paxonqiao.com`（域名失效）、`https://roselet.47.131.238.0.sslip.io`（国内解析不到）都不要对外发。此约束由 `apps/web/src/lib/__tests__/deploy-entry.test.ts` 守卫。⚠️ HTTP 明文，转发时提醒用户别用常用密码。
- **生产前端 API 基址**：同源部署用 `NEXT_PUBLIC_API_URL=same-origin`，不要回退到旧 Vercel / Cloudflare Pages 的分域配置。
- **Cloudflare Pages 构建**：`cd apps/web && pnpm build:cf`，输出目录 `apps/web/dist`，与 Vercel `standalone` 构建共存
- **Cloudflare Pages 请求额度**：只要 Pages 项目存在 Function/`public/_worker.js`，默认所有请求都会计入 Functions 调用；必须用 `apps/web/public/_routes.json` 把调用范围限制到 `/rose/*`，否则国内镜像的静态流量也会烧掉每日 100k 配额
- **Stats 后台**：Rust `/api/stats` 需要 JWT + `ADMIN_USER_IDS` 白名单；生产服务器 `.env.production` 必须配置管理员 user id
- **生产密钥**：Lightsail `.env.production` 只留在服务器，不能把 `POSTGRES_PASSWORD` / `JWT_SECRET` / 私钥写入 Git 或文档
- **Base Sepolia 链上纪念版**：只允许公开玫瑰；`ROSE_MEMORIAL_CONTRACT_ADDRESS` 和 `NEXT_PUBLIC_ROSE_MEMORIAL_CONTRACT_ADDRESS` 必须是同一合约地址。后端从 Base RPC 回执校验 `RoseMemorialMinted` 的合约地址、玫瑰编号、钱包、短句哈希和颜色，不保存或使用用户钱包私钥。
- **Aleo 私密 Vault**：原文、本地 AI 回应和分享 nonce 只进入浏览器 Rust WASM；钱包交易只提交四个 `field`，不能发给 Roselet 后端、公开 mapping 或 Leo program input。Leo record owner 必须使用 `self.signer`，不能使用可能为程序地址的 `self.caller`。
- **Solana x402 Agent API**：固定使用 x402 v2 SVM `exact` + Solana Devnet USDC。`X402_SVM_PAY_TO` 只配置公开收款地址，服务端不持有付款方或商户私钥；业务结果来自 `crates/recommend` 的 Node WASM，Rust 变更后运行 `just agent-wasm` 更新生成物。
- **GOAT SDK 状态**：已归档的是旧 `goat-sdk/goat`，不要把它引入核心运行时；官方 `GOATNetwork/x402` 仍在维护。GOAT 支付使用 `goatflow-sdk-server` 的 `DIRECT` 商户订单接口，API key/secret 只留在 Agent API 服务端，Solana 标准 x402/SVM 路径继续独立保留。
- **GOAT 交付边界**：GOAT 订单必须绑定 Rust WASM 规范化后的 reflection 与付款字段；仅在状态为 `INVOICED`、订单字段匹配且 proof 获取并校验通过后生成推荐。`PAYMENT_CONFIRMED` 不是最终交付状态，proof 的 `signature` 只是未签名 checksum，不能当作平台背书。
- **Solana RPC 代理**：Solana Kit v5 会显式写 `Content-Length`，Undici `EnvHttpProxyAgent` 会拒绝；`apps/agent-api/src/client-network.ts` 必须在代理模式删除该 header，由 Undici 重算，不能移除这层兼容处理。
- **Lightsail Caddy 配置源**：生产 Caddy 站点配置以 `deploy/lightsail/Caddyfile` 为仓库共享源；当前对 `127.0.0.1:3001` 开启 `lb_try_duration 15s` / `lb_try_interval 250ms`，用于在单机切镜像时尽量把短暂 `502` 转成客户端等待
- **Lightsail Compose 项目名**：自动部署必须固定 `COMPOSE_PROJECT_NAME=roselet`，复用 `roselet_pgdata`；否则会生成 `lightsail_*` 容器/卷并和旧后端抢占 `3001`
- **Lightsail 环境变量变更**：只改服务器 `.env.production` 后，`docker compose restart backend` 不会把新值注入现有容器；必须结合 `~/roselet/.current_backend_image` 对 backend 执行 `up -d --force-recreate`
- **Lightsail 部署窗口**：当前单机 `docker compose up -d backend` 会在切镜像时短暂释放 `127.0.0.1:3001`；这段时间 `http://47.131.238.0/api/*` 会返回几秒到十几秒 `502`，属于发布窗口，不是持续性崩溃。判断时先看 `http://47.131.238.0/health`、`docker inspect roselet-backend-1` 的 `StartedAt`，再对齐最近 `Deploy Backend` workflow 时间线。
- **前景音频互斥**：听一朵玫瑰 / 示波器试听前必须调用 Web `prepareForegroundAudio()`；是否停掉导航栏背景音乐由 Rust WASM `audio_playback_policy_wasm` 决定，短音效不打断背景音乐
- **生产发布纪律**：按 `docs/RELEASE_PROCESS.md` 执行；功能开发先走分支/预览/冒烟，不要把日常优化直接当作生产发布
- **用户可见版本**：以 Git tag / GitHub Release 为准，关于页展示的版本、commit、构建时间必须能追溯到发布记录

- **会员图片上传（IPFS）**：`POST /api/ipfs/upload` 是后端代理上传，`PINATA_JWT` 只留在服务端，**禁止**加 `NEXT_PUBLIC_` 前缀或下发到浏览器（AGENTS.md 密钥纪律）。未配置时返回 503 且消息可见（`AppError::ServiceUnavailable`），前端降级为手填 CID，不影响普通模式。该路由单独设了 6 MiB body limit（axum 默认 2 MiB 会挡住 5 MiB 图片）；后端校验 mime 白名单 / 大小 / 文件名清理，并兼容 Pinata v3 `data.cid`、`cid`、经典 `IpfsHash` 三种响应。前端 `uploadImageToIpfs()` 用 FormData，**不要手动设 Content-Type**，否则 multipart boundary 丢失。测试里 `@solana/web3.js` 在 jsdom 下会因缺 `TextEncoder` 加载失败，用最小 `jest.mock` 桩替掉即可（测试不触发上链）。

- **本地全绿 ≠ CI 绿**：`just check-all` / `just pre-commit` 缺 Web 覆盖率门槛和小程序 `taro build --type weapp`，曾因此两次 CI 红（clippy doc-lint 缓存漏报、`@roselet/core` 值导入后首次进 webpack 打包图导致 TS parse error）。push 前跑 `just ci-local`；每次 CI 红的修复要顺带落一条防复发检查。

## 常用命令（justfile）
```bash
just dev              # 启动完整开发环境（后端 3001 + 前端 3000）
just build            # 编译后端
just test             # 运行所有测试
just check-all        # 完整检查（格式 + lint + 审计 + 测试）
just pre-commit       # 提交前检查（格式化 + lint + 测试）
just ci-local         # push 前跑：与 CI 四个 job 等价（含覆盖率门槛 + 小程序生产构建）
just db-init          # 数据库初始化（创建 + 迁移）
just db-reset         # 数据库重置
just migrate          # 运行数据库迁移
just fmt              # 格式化代码
just clippy           # clippy lint
just typecheck        # Web + 小程序 TypeScript 类型检查
just lint             # Web ESLint 检查
just coverage         # Web + 小程序覆盖率门禁
just audit            # 依赖审计
just next-build       # Web Next 生产构建
just worker-typecheck # Cloudflare Worker API 类型检查
just worker-test      # Cloudflare Worker API 最小行为验证
just worker-dev       # Cloudflare Worker API 本地开发
just changelog        # 生成 CHANGELOG
just wasm              # 构建 WASM 推荐模块
just wasm-mini         # 为小程序构建 WASM（编译 + WXWebAssembly 补丁）
just miniprogram       # 小程序开发模式
just miniprogram-build # 小程序生产构建
```

## API
```
POST   /api/auth/register  # 用户注册 → 201, 返回 access_token(15min) + refresh_token(30d)
POST   /api/auth/refresh   # 刷新 Access Token
POST   /api/auth/logout    # 注销（撤销 Refresh Token）
POST   /api/auth/deactivate # 注销账号（软删除 + 30 天冷却期）
GET    /health             # 健康检查（数据库连接 + 版本信息）
POST   /api/rose           # 种一朵玫瑰（后台异步生成 AI 回复）→ 201 Created
PUT    /api/rose/:id       # 更新玫瑰设置（仅 owner；允许公开转私密，或给公开且未送礼的玫瑰补送）
GET    /api/garden         # 获取花圃（分页，可选 ?color=red/white/yellow）
GET    /api/rose/:id       # 获取单朵玫瑰
GET    /api/my/roses       # 获取个人花圃（需 JWT，分页）
GET    /api/user/profile   # 获取用户资料 + 种花统计（需 JWT）
POST   /api/rose/:id/like  # 点赞/取消点赞（需 JWT）
GET    /api/ws             # WebSocket 实时推送
GET    /swagger            # Swagger API 文档
GET    /api/openapi.json   # OpenAPI 3.0 规范 JSON
POST   /api/feedback       # 提交反馈（可选 JWT，匿名/登录均可）
```

## 开发工具链
| 工具 | 用途 |
|------|------|
| rustfmt | Rust 格式化 |
| taplo | TOML 格式化 |
| clippy | 静态分析 |
| cargo-deny | 依赖审计（许可证、漏洞） |
| typos | 拼写检查 |
| cargo-nextest | 测试运行器 |
| git-cliff | CHANGELOG 生成 |
| .pre-commit-config.yaml | Git hooks |

## Rust Dev Workflow 经验库
- 经验总结文档：`docs/RUST_DEV_WORKFLOW_EXPERIENCE.md`
- 多语言策略文档：`docs/I18N_STRATEGY.md`
- 新问题处理顺序：先修复 → `DEVLOG.md` 记录问题/根因/解决/验证 → 可复用经验提炼进经验库 → 必要时同步 `AGENTS.md` / `CLAUDE.md` / `PROGRESS.md` → commit + push
- 能跨项目复用的经验，后续再升级到通用 `rust-dev-workflow` skill 或模板配置。

## 开发规范
- **动手前先写轻量规格**：超过「改一行文案」的改动，先把 why / what / how 填一遍 `docs/SPEC_TEMPLATE.md` 再开工。这不是形式主义，是为了避免做完才发现方向不对。用户强调过：执行修复前先对齐目的、目标、做法。规格里填不出来的地方，就是要先问用户的地方。参考来源：Tyr Chen 的 spec-kit（geektime-bootcamp-ai），但故意砍掉 9 步命令链，咱们不需要那么重的仪式。
- **外部调用规范（2026-11-29 补，参考 `cursor-rust-rules` + `tyrchen/llm-sdk`）**：任何调用第三方 HTTP / RPC / AI 的代码，必须满足三条——① **必须有超时**（禁止用默认无限等待，一次外部抖动不能挂住后台任务）；② **错误必须结构化**（用 `thiserror` enum 区分未配置 / 超时 / HTTP 状态码 / 解析失败，禁止 `.ok()?` 把所有失败压成 `None`）；③ **只对可恢复错误做有限重试 + 指数退避**（超时、网络错误、429、5xx 可重试；400/401/脏数据立即失败；次数默认 2、上限 5，参数走环境变量且可测试）。参照实现：`crates/backend/src/ai.rs`。
- **共享状态 / 限流器规范（2026-11-29 补，参考 `tyrchen/system-texture-lite-code`）**：per-key 限流一律用令牌桶（懒填充），不用固定窗口计数器（窗口边界有 2 倍突发）；key 来自用户输入时必须有空闲回收，且清理要按窗口节流、不能每次请求全表扫；持锁只用 `unwrap_or_else(|e| e.into_inner())` 恢复，禁止 `lock().unwrap()` 让一条坏路径拖垮所有请求；窗口 / 配额等配置必须防御 0 值。参照实现：`crates/backend/src/rate_limit.rs`。
- 每次修改都要 commit 和 push（Conventional Commits）
- 测试运行器：cargo-nextest（不是 cargo test）。**必须单并发**：CI 用 `cargo nextest run --workspace --all-features -j1`；本地若用 `cargo test`，要加 `-- --test-threads=1`。原因：`crates/backend/tests/api_test.rs` 每个用例都会 `TRUNCATE ... RESTART IDENTITY CASCADE` 同一个 `roselet_test` 库，并行执行时互相清空数据，会出现几十个莫名的 500 / 401（2026-11-28 实测：默认并行 53 failed，串行 93 passed）。这不是代码回归，别去改断言。
- 测试覆盖率尽可能 100%
- 代码模块化，附必要注释
- 遇到问题先解决，并在 `DEVLOG.md` 记录问题、原因、处理方式、验证命令；可复用经验同步到 `docs/RUST_DEV_WORKFLOW_EXPERIENCE.md`
- 及时更新文档（PROGRESS.md、CLAUDE.md；Codex 入口变更同步 AGENTS.md）
