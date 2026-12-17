-- 为 uploads 表增加原图 URL 字段，默认加载压缩 WebP，灯箱按需查看原图
ALTER TABLE uploads ADD COLUMN original_media_url TEXT;
