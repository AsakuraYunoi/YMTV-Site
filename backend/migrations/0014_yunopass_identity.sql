-- 为 members 表新增 YunoPass 身份绑定字段（届别 / 学籍号 / 角色仍由 ymtv-web 本地接管）
ALTER TABLE members ADD COLUMN yunopass_id TEXT;
ALTER TABLE members ADD COLUMN yunopass_uid INTEGER;
ALTER TABLE members ADD COLUMN email TEXT;
ALTER TABLE members ADD COLUMN email_verified INTEGER NOT NULL DEFAULT 0;

CREATE UNIQUE INDEX IF NOT EXISTS idx_members_yunopass_id
  ON members(yunopass_id)
  WHERE yunopass_id IS NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_members_yunopass_uid
  ON members(yunopass_uid)
  WHERE yunopass_uid IS NOT NULL;
