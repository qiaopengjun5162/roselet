# Roselet 生产部署指南

## 当前实际生产部署

当前已执行的生产路线是：

- 入口（唯一对外地址）：`https://roselet.47.131.238.0.sslip.io`
- Web + API：**同一台 AWS Lightsail**，Caddy 按路径同源分流（`/api/*`、`/health` → 3001，其余 → 3000）
- DB：Lightsail 内 Docker Postgres（每日 dump + 每周恢复演练）
- 前端镜像构建参数：`NEXT_PUBLIC_API_URL=same-origin`（产物里只有相对路径）

已下线、**不要再对外发**：

| 入口 | 状态 |
| --- | --- |
| `https://roselet-web.vercel.app` | 国内解析 SERVFAIL，连不上（Vercel 项目本身还在，但不再作为主线） |
| `https://roselet.paxonqiao.com` | 域名已失效，`.com` 权威返回 NXDOMAIN |

> 为什么改成同源：写死 `NEXT_PUBLIC_API_URL=http://47.131.238.0` 之后，页面一旦用 https
> 打开，浏览器会把所有 `http://` 请求当混合内容**静默拦掉**（注册点了没反应，控制台只有一行
> warning）。同源相对路径从根上没有这个可能，且不需要 CORS。详见 `apps/web/src/lib/api-base.ts`。

完整操作记录、命令和踩坑处理见：

- [docs/AWS_LIGHTSAIL_DEPLOYMENT.md](docs/AWS_LIGHTSAIL_DEPLOYMENT.md)
- `DEVLOG.md` 会话 #71 ~ #73、第三十四节

**换正式域名**（两步，第一步不改任何东西）：

```bash
# 1. 演练：拼出配置、放进临时副本、真的跑一次 caddy validate。DNS 没配好也能演练。
bash scripts/enable-tls-domain.sh roselet.ccwu.cc --dry-run
# 2. DNS 生效后再执行。会先核对国内两台 DNS 是否都解析到本机，再写配置 + reload + 轮询验收
sudo bash scripts/enable-tls-domain.sh roselet.ccwu.cc
```

解析没过来时脚本直接拒绝——避免撞 Let's Encrypt 每小时 5 次失败上限。验收要求
`/` 返回 200 且标题正确、`/health` 返回 `status:ok`，**只要一个 200 是不够的**：
证书签下来但上游指错时页面照样 200，注册照样点不动。失败会提示查 `journalctl -u caddy -n 50`。

**只有分域部署（Vercel / Cloudflare Pages）才需要配这些绝对地址**；同源的单机部署不要配，
配了反而会把协议钉死：

```env
NEXT_PUBLIC_API_URL=https://roselet.47.131.238.0.sslip.io
NEXT_PUBLIC_AUTH_API_URL=https://roselet.47.131.238.0.sslip.io
NEXT_PUBLIC_READ_API_URL=https://roselet.47.131.238.0.sslip.io
NEXT_PUBLIC_WS_URL=wss://roselet.47.131.238.0.sslip.io
```

Cloudflare Pages 镜像还要额外注意：

- `apps/web/public/_worker.js` 只用于 `/rose/:id` 的静态导出兜底。
- 必须同时提交 `apps/web/public/_routes.json`，把 Functions 调用限制在 `/rose/*`。
- 否则 Cloudflare Pages 一旦检测到 Function，默认所有请求都会先进入 Functions，首页、静态资源、WASM 也会消耗 daily requests 配额。

## 环境要求

- Docker 20.10+
- Docker Compose 2.0+
- PostgreSQL 14+（如果不使用 Docker）
- Node.js 20+（如果不使用 Docker）
- Rust 1.75+（如果不使用 Docker）

## 快速部署（Docker）

### 1. 克隆仓库

```bash
git clone https://github.com/qiaopengjun5162/roselet.git
cd roselet
```

### 2. 配置环境变量

```bash
# 生成强 JWT 密钥（64 字节）
export JWT_SECRET="$(openssl rand -base64 48)"

# 可选：配置 OpenAI API（AI 回复功能）
export OPENAI_API_KEY="your-api-key"
export OPENAI_BASE_URL="https://api.openai.com/v1"
export OPENAI_MODEL="gpt-4"
```

### 3. 启动服务

```bash
docker-compose up -d
```

服务地址：
- 前端：http://localhost:3000
- 后端 API：http://localhost:3001
- Swagger 文档：http://localhost:3001/swagger

### 4. 验证部署

```bash
# 检查服务状态
docker-compose ps

# 查看日志
docker-compose logs -f

# 健康检查
curl http://localhost:3001/api/garden
```

## 本地开发部署

### 1. 数据库初始化

```bash
# 创建数据库
createdb roselet

# 运行迁移
just migrate
```

### 2. 构建 WASM 模块

```bash
just wasm
```

### 3. 启动开发服务器

```bash
# 启动后端（3001）+ 前端（3000）
just dev
```

## 生产环境配置

### 环境变量

| 变量 | 必需 | 默认值 | 说明 |
|------|------|--------|------|
| `DATABASE_URL` | 是 | `postgres://localhost/roselet` | PostgreSQL 连接字符串 |
| `PORT` | 否 | `3001` | 后端服务端口 |
| `JWT_SECRET` | **是** | `roselet-dev-secret` | JWT 签名密钥（生产环境必须设置，≥32 字节） |
| `OPENAI_API_KEY` | 否 | - | OpenAI API 密钥（AI 回复功能） |
| `OPENAI_BASE_URL` | 否 | `https://api.openai.com/v1` | OpenAI API 地址 |
| `OPENAI_MODEL` | 否 | `gpt-4` | OpenAI 模型名称 |
| `WEB3_ENABLED` | 否 | `false` | Web3 总开关，见下节 |

### 功能开关：Web3 是否上线

主流程（起名、种花、逛花圃、点赞、评论）不依赖任何链上设施。钱包登录、上链存证、NFT、IPFS、Aleo Vault 是一层可选功能，用一个环境变量整体控制：

| 变量 | 默认 | 作用 |
|------|------|------|
| `WEB3_ENABLED` | `false` | 总闸。关掉后前端没有任何 Web3 入口，相关接口返回 503 |
| `WEB3_MEMBERSHIP` | 跟随总闸 | 钱包登录 / 绑定（`/api/auth/wallet/*`） |
| `WEB3_ONCHAIN` | 跟随总闸 | 上链存证（Solana Memo、Base 纪念合约） |
| `WEB3_NFT` | 跟随总闸 | Token-2022 玫瑰 NFT |
| `WEB3_IPFS` | 跟随总闸 | 图片上传到 IPFS |
| `WEB3_ALEO` | 跟随总闸 | Aleo 私密 Vault 入口 |

**怎么改**（只动后端，前端不用重建）：

```bash
# 1. 编辑服务器上的 .env.production
WEB3_ENABLED=true          # 要开放就写 true；收起就写 false 或删掉这一行

# 2. 只重启后端容器
docker compose --env-file .env.production -f deploy/lightsail/docker-compose.backend.yml up -d backend

# 3. 确认这一版实际开放了什么（这个接口永远可访问，不走开关）
curl -s https://<你的域名>/api/features
```

返回示例（关闭时）：

```json
{"web3":{"enabled":false,"membership":false,"onchain":false,"nft":false,"ipfs":false,"aleo":false}}
```

为什么不是 `NEXT_PUBLIC_WEB3_ENABLED`：那是**构建期**注入，改一次要重建 web 镜像，而且前后端两份配置容易漂移，出现「有按钮但接口 503」。现在前端在浏览器里运行时问 `/api/features`，开关只有一个真相来源。

**注意**：开关只决定「允不允许」，不决定「能不能跑」。上链仍需要 `SOLANA_RPC_URL`，IPFS 仍需要 `PINATA_JWT`；缺了对应功能会降级或返回 503，这和开关是两件事。

**已有会员数据不会丢**：关掉只是不展示、不接受请求，`users.wallet_address` 和链上记录都在。重新打开即恢复，不需要迁移。

### 安全建议

1. **JWT_SECRET 强度**
   ```bash
   # 生成 64 字节随机密钥
   openssl rand -base64 48
   ```
   - 最小长度：32 字节
   - 建议长度：64 字节
   - 启动时会检查并警告

2. **数据库连接**
   - 使用 SSL 连接：`DATABASE_URL=postgres://user:pass@host/db?sslmode=require`
   - 限制连接池大小：默认 5 个连接

3. **CORS 配置**
   - 当前允许所有来源（开发模式）
   - 生产环境建议修改 `crates/backend/src/main.rs` 限制来源

4. **速率限制**
   - 当前未实现
   - 建议在反向代理层（Nginx/Caddy）添加

## 性能优化

### 数据库索引

已自动创建以下索引（`migrations/005_add_indexes.sql`）：
- `idx_roses_user_id` - 用户花圃查询
- `idx_roses_color` - 颜色筛选
- `idx_roses_created_at` - 时间排序
- `idx_likes_user_rose` - 点赞查询

### 连接池配置

```rust
// crates/backend/src/main.rs
PgPoolOptions::new()
    .max_connections(20)  // 根据负载调整
    .connect(&config.database_url)
    .await?
```

### 前端优化

- 已启用 Next.js 生产构建优化
- WASM 模块懒加载（112KB）
- 图片资源使用 Next.js Image 组件

## 监控与日志

### 健康检查端点

```bash
# 花圃 API（验证数据库连接）
curl http://localhost:3001/api/garden

# Swagger 文档（验证服务运行）
curl http://localhost:3001/swagger
```

### 日志查看

```bash
# Docker 日志
docker-compose logs -f backend
docker-compose logs -f frontend

# 本地开发日志
# 后端日志输出到 stderr
# 前端日志输出到 stdout
```

### 推荐监控指标

- HTTP 请求延迟（P50/P95/P99）
- 数据库连接池使用率
- WebSocket 连接数
- AI 回复生成成功率
- 错误率（4xx/5xx）

## 备份与恢复

### 数据库备份

```bash
# 备份
pg_dump roselet > backup_$(date +%Y%m%d).sql

# 恢复
psql roselet < backup_20260529.sql
```

### 迁移回滚

```bash
# SQLx 不支持自动回滚，需手动编写 down 迁移
# 或从备份恢复
```

## 回滚（逃生通道）

上线出事时最贵的动作是「改代码再发一版」。所以部署脚本每次都会把**当时在跑**的镜像
记进 `.previous_backend_image` / `.previous_web_image`，回滚脚本读的就是这两条记录。

在服务器上（`~/roselet`）：

```bash
# 先看有没有退路，以及退到哪
bash scripts/lightsail-rollback.sh --list

# 只打印计划，不碰容器
bash scripts/lightsail-rollback.sh --dry-run

# 后端 + 前端都退
bash scripts/lightsail-rollback.sh

# 只退后端
bash scripts/lightsail-rollback.sh --service backend
```

脚本的几条硬规矩：

| 规矩 | 为什么 |
| --- | --- |
| 记录为空就报错退出 | 绝不悄悄退到 `:latest`，那是「以为在跑旧版，其实在跑未知版本」 |
| 回滚前先确认镜像在本机（没有则 pull） | **在需要这条通道之前，先证明它存在**；出事才发现镜像从没拉过等于没有暗道 |
| 健康检查通过后才改写 `.current_*` | 失败时记录原样保留，下次部署不会拿到一个「以为在跑、其实没起来」的镜像 |
| 记账双向：换下的镜像写回 `.previous_*` | 退过头了还能再退回来，不必重新走一遍部署 |
| 不动数据库 | 回滚代码 ≠ 回滚迁移；两者捆在一起最容易丢数据 |

**注意**：这套通道不依赖应用自身的登录（走 SSH + 本机 docker），所以在改认证、改
Caddy、改域名这类「可能把自己锁在门外」的改动之前，先用 `--dry-run` 确认退路完整。

## 故障排查

### 常见问题

1. **JWT_SECRET 警告**
   ```
   WARNING: JWT_SECRET is too short (< 32 bytes), security risk!
   ```
   解决：设置 ≥32 字节的密钥

2. **数据库连接失败**
   ```
   Error: error connecting to database
   ```
   检查：
   - PostgreSQL 是否运行
   - `DATABASE_URL` 是否正确
   - 网络连接是否正常

3. **WASM 模块加载失败**
   ```
   Failed to load WASM module
   ```
   解决：运行 `just wasm` 重新构建

4. **AI 回复不生成**
   - 检查 `OPENAI_API_KEY` 是否设置
   - 查看后端日志确认 API 调用状态
   - 无 API Key 时功能自动跳过（不影响核心功能）

### 调试模式

```bash
# 后端详细日志
RUST_LOG=debug cargo run

# 前端开发模式
cd apps/web && pnpm dev
```

## 扩展部署

### 反向代理（Nginx）

```nginx
upstream backend {
    server localhost:3001;
}

upstream frontend {
    server localhost:3000;
}

server {
    listen 80;
    server_name roselet.example.com;

    location /api {
        proxy_pass http://backend;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
    }

    location / {
        proxy_pass http://frontend;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
    }
}
```

### 多实例部署

```yaml
# docker-compose.prod.yml
services:
  backend:
    deploy:
      replicas: 3
    environment:
      - DATABASE_URL=postgres://prod-host/roselet
      - JWT_SECRET=${JWT_SECRET}
```

## 更新部署

```bash
# 1. 拉取最新代码
git pull origin main

# 2. 应用数据库迁移
just migrate

# 3. 重新构建并重启
docker-compose down
docker-compose up -d --build

# 4. 验证
curl http://localhost:3001/api/garden
```

## 小程序（真机）

构建产物在 `apps/miniprogram/dist/weapp`，用微信开发者工具打开 `apps/miniprogram`
（`project.config.json` 的 `miniprogramRoot` 已指向那里）。

后端地址在**构建期**确定（真机上没有 `process.env`）：

```bash
# 默认生产构建 → https://roselet.ccwu.cc（需已配置 DNS/HTTPS 并完成 ICP 备案）
pnpm --filter @roselet/miniprogram build:weapp
# 换域名 / 测试环境时只改这一个参数
TARO_APP_API_BASE=https://roselet.ccwu.cc pnpm --filter @roselet/miniprogram build:weapp
```

CI 里 build 之后会跑 `node scripts/verify-miniprogram-build.mjs`：真去翻产物，禁止
`localhost:3001` 漏进去，并要求包里有 https 后端地址。**只编译通过不代表包是对的**——
地址是构建期替换的字面量，参数漏了源码看着也没问题。

后端微信登录需要在服务器 `.env.production` 配置以下变量（`deploy/lightsail/docker-compose.backend.yml`
已透传，不要提交 `.env.production`）：

```env
WECHAT_APP_ID=<小程序 AppID>
WECHAT_APP_SECRET=<小程序 AppSecret，只留在服务器>
```

两项必须同时配置；只配一项时后端会保持微信登录禁用，`POST /api/auth/wechat-login` 返回 503。

真机上还差三件只有账号主人能做的事（代码改不了）：

1. **域名必须是已备案的 https 域名**。`sslip.io` 这类无法备案，真机大概率加不进白名单。
2. 微信公众平台 → 开发管理 → 开发设置 → 服务器域名 → **request 合法域名**里加上它。
3. 开发者工具上传 → 体验版 → 手机扫码验证。

`project.config.json` 里的 `urlCheck: false` 只对开发者工具有效，**真机不走这个开关**。

微信官方[网络说明](https://developers.weixin.qq.com/miniprogram/dev/framework/ability/network.html)的硬性要求
（2026-08 版）：域名必须 https 且**经过 ICP 备案**；不能用 IP / localhost；
**不能配父域名，必须填子域名**（即填 `roselet.ccwu.cc`，不是 `ccwu.cc`）；证书链完整、TLS ≥ 1.2。

网站本身跑在新加坡，**不需要 ICP 备案**——备案是小程序后台加域名时才要求。
`.cc` 后缀在 2020-07 已通过工信部审批，可以备案；是否能备案要看主体和接入商。

`ccwu.cc` 的实测情况（2026-11-21）：Porkbun 注册（2025-08-17，2029 到期），NS 在
`dnshe.org`，当前 A 记录指向 `13.250.16.35`（另一台机器）；`roselet.ccwu.cc` 还没有记录，
也没有 CAA / DNSSEC 限制，因此加上 A 记录后 Caddy 能正常签证书。**备案状态自动化查不到**
（工信部查询有反爬），需在 beian.miit.gov.cn 手工确认。

## 安全检查清单

- [ ] JWT_SECRET 已设置且 ≥32 字节
- [ ] 数据库使用 SSL 连接
- [ ] CORS 限制生产域名
- [ ] 反向代理添加速率限制
- [ ] 定期备份数据库
- [ ] 监控错误日志
- [ ] 依赖审计：`just audit`
- [ ] 更新依赖：`cargo update` + `pnpm update`

## 性能基准

**测试环境**：MacBook Pro M1, 16GB RAM, PostgreSQL 14

| 指标 | 数值 |
|------|------|
| 创建玫瑰 | ~50ms |
| 获取花圃（分页） | ~20ms |
| WebSocket 推送延迟 | <10ms |
| AI 回复生成 | 2-5s（异步，不阻塞） |
| WASM 推荐计算 | <5ms |

## 支持

- GitHub Issues: https://github.com/qiaopengjun5162/roselet/issues
- API 文档: http://localhost:3001/swagger
- 项目文档: [CLAUDE.md](./CLAUDE.md)
