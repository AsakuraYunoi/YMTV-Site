# CHANGELOG

## 2026-12-17

### 工程规范化与后端普查
- 新增对齐 `example` 标准规范的四层文档：`README.md`、`READFORAI.md`、`READFORME.md`、`CHANGELOG.md`。
- 新增 `.agents/rules/project-conventions.md` 工作区工程规范。
- 补齐 `backend/src/models/common.rs`（统一 `ApiResponse<T>`）、`backend/src/models/mod.rs`、`backend/src/db/mod.rs`、`backend/src/handlers/mod.rs` 模块入口。
- 完成 `api.rs`、`queries.rs` 与 `domain.rs` 的深度安全与性能审计，待修项已登记于 `READFORAI.md`。
