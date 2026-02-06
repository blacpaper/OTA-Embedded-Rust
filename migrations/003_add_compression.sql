-- 添加压缩相关字段
ALTER TABLE firmwares ADD COLUMN is_compressed BOOLEAN DEFAULT 0;
ALTER TABLE firmwares ADD COLUMN original_size INTEGER;
ALTER TABLE firmwares ADD COLUMN compressed_size INTEGER;
ALTER TABLE firmwares ADD COLUMN checksum TEXT;  -- SHA256 校验