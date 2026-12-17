# YMTV 育明电视台站点服务

基于 Rust（Axum 0.8 + SQLx 0.8 SQLite WAL/FTS5）与 Vue 3 + TypeScript 的单仓一体化校园电视台内部站点，涵盖成员与权限、论坛交流、活动与拷卡进度、台内器材借还、存储卡管理、站内通知与 Cloudflare R2 对象存储。

# 注意

本地开发时，必须下载当前的sqlite数据库到本地，替换掉data中的数据库，然后在打包时打包本地数据库！

## 系统拓扑

```mermaid
flowchart LR
    U[浏览器 / 移动端] --> P[Caddy / Nginx TLS 反代]
    P --> S[ymtv-server :8192]
    S --> F[frontend/dist 静态 SPA]
    S --> DB[(SQLite WAL + FTS5)]
    S --> R2[(Cloudflare R2 对象存储)]
```

## 标准目录结构

```text
ymtv-web/
├── Cargo.toml                 # Cargo Workspace (members = ["backend"])
├── config.example.yaml        # 脱敏配置模板
├── .env.example               # 脱敏环境变量模板
├── Dockerfile                 # 三阶段容器构建（Node -> Rust -> Alpine）
├── Dockerfile.local           # 本地交叉编译产物快速装配镜像
├── docker-compose.yml         # 全参数化编排配置
├── package-docker-amd64.sh    # 根目录打包入口（委托 scripts/）
├── scripts/                   # amd64 交叉编译与无 Docker OCI 打包脚本
├── backend/
│   ├── Cargo.toml             # [lib] + [[bin]] 双目标声明
│   ├── migrations/            # SQLx 数据库迁移 (0001..0011)
│   ├── seed/                  # 初始化种子数据
│   ├── tests/                 # 集成测试目录
│   └── src/
│       ├── config.rs          # 多路径 YAML/TOML 加载、ENV 覆盖与原子写回
│       ├── auth.rs            # Argon2 密码与 Session/CSRF 鉴权
│       ├── error.rs           # 统一 ApiError 映射
│       ├── seed.rs            # 种子数据与管理员同步
│       ├── middleware/        # 限流与安全响应头中间件
│       ├── storage/           # Cloudflare R2 客户端与预签名
│       ├── db/                # SQLite 查询与连接池管理
│       ├── models/            # ApiResponse 与领域模型 DTO
│       └── handlers/          # 业务 HTTP 处理器
├── frontend/                  # Vue 3 + TypeScript + Vite SPA
├── .agents/rules/             # 工作区工程规范
├── README.md
├── READFORAI.md
├── READFORME.md
└── CHANGELOG.md
```

## 核心接口概览

- `/api/health`、`GET /api/bootstrap`：健康检查与启动数据
- `/api/auth/{register,login,logout}`：注册、登录、登出
- `/api/profile/*`、`GET /api/members/{id}`：个人资料、改密、器材与公开主页
- `/api/notes/*`：帖子 CRUD、搜索、点赞、收藏、订阅与评论
- `/api/activities/*`：活动管理、报名与成员拷卡状态
- `/api/storage-cards/*`、`/api/gear-loans/*`：存储卡与器材借还
- `/api/admin/*`：成员审批/角色、权限矩阵、器材目录、论坛版块、注册设置与孤儿媒体清理
- `/api/notifications/*`、`POST /api/uploads`：通知与媒体上传

## 文档索引

- 面向 AI Agent 的交接与架构约束：[`READFORAI.md`](./READFORAI.md)
- 面向运维与本地部署手册：[`READFORME.md`](./READFORME.md)
- 变更记录：[`CHANGELOG.md`](./CHANGELOG.md)
