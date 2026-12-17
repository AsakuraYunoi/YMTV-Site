-- 为 uploads 表增加服务端视频转码状态、错误信息及多码流 WebM 变体列表 JSON
ALTER TABLE uploads ADD COLUMN transcode_status TEXT NOT NULL DEFAULT 'none';
ALTER TABLE uploads ADD COLUMN transcode_error TEXT;
ALTER TABLE uploads ADD COLUMN variants_json TEXT;
