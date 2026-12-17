# YMTV 项目工程规范（Agent Rules）

1. **目录规范**：严格对齐单仓全栈模板（`Cargo.toml` workspace + `backend/src/{lib.rs,main.rs,config.rs,db/,models/,handlers/,middleware/,storage/}` + `frontend/` + `scripts/`）。
2. **安全基线**：
   - 所有配置与密钥仅通过 `.env` / `config.yaml` 注入，禁止提交真实密钥或弱密码至版本库（仅提交 `*.example*`）。
   - 所有写操作必须经过鉴权、权限检查与 CSRF 校验；管理员高危操作（提权、审批停用、删除、修改 `super_admin` 权限）必须校验 `role.manage` 并保护自身与最后一位可用管理员。
   - 对象存储（R2）与本地媒体操作必须经过路径/Key 规范化校验与所有权校验，上传需做魔数检测与流式大小限制。
3. **验证清单**（具备 Rust/Node 环境时执行）：
   - `npm --prefix frontend run build`
   - `cargo test`
   - `cargo clippy --all-targets -- -D warnings`
   - `cargo build --release`
   - `bash -n package-docker-amd64.sh scripts/package-docker-amd64.sh`
   - `python3 -B -m py_compile scripts/package_docker_image.py`
