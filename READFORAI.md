# READFORAI — AI Agent 交接契约

## 1. 当前工程状态

- 仓库已完成向 `example` 标准单仓拓扑的目录对齐（四层文档、`.agents/rules/`、`models/common.rs`、`models/mod.rs`、`db/mod.rs`、`handlers/mod.rs`）。
- **编译阻断待完成项**（因当前重构环境无 `cargo` 工具链，未盲目改写 2700+ 行 Rust 业务逻辑）：
  1. 缺少 `backend/src/lib.rs`（导出 `AppState` 与 `create_app(state, dist_path)`）。
  2. `backend/src/main.rs` 仍引用旧模块 `mod api; mod state; mod static_assets;`，需改为极简启动器调用 `ymtv_server_lib::create_app`。
  3. `backend/src/handlers/api.rs` 仍直接写本地 `state.uploads_dir`，尚未切换至 `storage::R2Storage`。
  4. `backend/tests/server_test.rs` 尚待补齐无端口 `tower::ServiceExt::oneshot` 集成测试。

## 2. 配置覆盖优先级

1. 环境变量：`CONFIG_PATH`、`LISTEN_ADDR` / `APP_HOST`+`APP_PORT`、`PUBLIC_URL` / `FRONTEND_ORIGIN`、`DATA_DIR`、`DATABASE_PATH`、`DEV_MODE`、`SECURE_COOKIES`、`CORS_ALLOWED_ORIGINS`、`R2_*`。
2. 配置文件查找顺序：`CONFIG_PATH` -> `config.yaml` -> `../config.yaml` -> `ymtv.toml` -> `../ymtv.toml`。
3. 原子落盘：`config.rs` 使用 `.tmp.{uuid}` + `fs::rename`，遇到单文件 Docker bind mount 的 `EBUSY`/`EXDEV` 时自动回退同 inode 覆写 + `sync_all`。

## 3. 已知安全与架构待修清单（来自代码普查）

### 高优（CRITICAL / HIGH）
- **权限与管理员保护**：`assign_admin_by_student_id` / `update_member_role` 需校验 `role.manage`；`update_member_approval` 补齐禁停用自身与保留最后一位 `approved` `super_admin`；`delete_member` 最后管理员统计需加 `AND approval_status = 'approved'`；`update_role_permissions` 禁止移除 `super_admin` 核心恢复权限。
- **媒体安全**：`upload_file` 增加魔数校验与流式大小限制，接入 R2 预签名与对象归属校验；`collect_referenced_media_urls` 禁止静默跳过 JSON 解析错误（防止误删在线文件）；清理孤儿文件需在 `BEGIN IMMEDIATE` 内完成并校验 `canonicalize()`。
- **未登录数据最小化**：`load_bootstrap` 在 `auth == None` 时裁剪成员列表、活动、器材借用详情与权限矩阵。
- **业务逻辑与一致性**：`toggle_activity_signup` 退报名时清理 `activity_participants` 并重算 `copy_status`；`update_registration_settings` 改为事务先校验后写入；`update_note` 修复 `image_count = 0` 覆盖多图标题；`update_station_gear` / `delete_station_gear` / `return_gear_loan` 保护未归还借用与 `maintenance` 状态；`load_note_detail` 分离读写连接池；`load_activities` / `load_bootstrap` 消除 $O(N \times M)$ 扫描。

## 4. 建议后端拆分目标

- `backend/src/db/`：`mod.rs`, `member_db.rs`, `note_db.rs`, `activity_db.rs`, `gear_db.rs`, `notification_db.rs`, `settings_db.rs`, `media_db.rs`, `bootstrap_db.rs`
- `backend/src/models/`：`mod.rs`, `common.rs`, `member.rs`, `note.rs`, `activity.rs`, `gear.rs`, `notification.rs`, `settings.rs`
- `backend/src/handlers/`：`mod.rs`, `common.rs`, `auth.rs`, `members.rs`, `notes.rs`, `activities.rs`, `storage_cards.rs`, `gear.rs`, `carousel.rs`, `admin.rs`, `notifications.rs`, `media.rs`

## 5. 修改后必跑验证

```bash
npm --prefix frontend run build
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
bash -n package-docker-amd64.sh scripts/package-docker-amd64.sh
python3 -B -m py_compile scripts/package_docker_image.py
```
