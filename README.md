以下是完整更新后的 README.md，包含 **断点续传** 和 **gzip 压缩**：

```markdown
# OTA 服务器 (Rust + Actix-web)

基于 Rust 和 Actix-web 的 OTA (Over-The-Air) 固件升级服务器，支持设备注册、版本检查、固件下载和升级进度跟踪。

## 功能特性

- ✅ 设备注册与 JWT Token 认证
- ✅ HMAC-SHA256 签名验证（防伪造）
- ✅ **HTTP Range 断点续传下载**
- ✅ **gzip 压缩传输**（减少 50-70% 流量）
- ✅ 固件版本检查与更新提示
- ✅ 带 Token 验证的固件下载
- ✅ 升级进度实时上报
- ✅ 升级结果记录
- ✅ 自动扫描 + 手动管理固件
- ✅ SQLite 数据持久化
- ✅ Token 自动刷新机制

## 技术栈

- **框架**: Actix-web
- **数据库**: SQLite (sqlx)
- **认证**: JWT (jsonwebtoken) + HMAC-SHA256
- **压缩**: async-compression (gzip)
- **序列化**: serde + serde_json
- **时间处理**: chrono
- **UUID 生成**: uuid

## 项目结构

```
OTA-Service/
├── Cargo.toml
├── README.md
├── ota.db                  # SQLite 数据库（手动创建）
├── firmwares/              # 固件存放目录
│   ├── v1.0.3.bin
│   └── v1.0.3.bin.gz       # 自动生成的压缩文件
├── migrations/
│   ├── 001_init.sql        # 数据库初始化脚本
│   └── 002_add_secrets.sql # 设备密钥表
└── src/
├── main.rs             # 入口
├── state.rs            # 应用状态 + 数据库连接
├── jwt.rs              # JWT 生成与验证
├── compress.rs         # gzip 压缩工具
├── handlers/
│   ├── mod.rs          # 设备 API 处理器
│   ├── auth.rs         # 认证接口（JWT）
│   └── admin.rs        # 管理 API 处理器
└── models/
└── mod.rs          # 数据结构定义
```

## 快速开始

### 1. 安装依赖

```bash
cargo build
```

### 2. 创建固件目录

```bash
mkdir -p firmwares
```

### 3. 放置测试固件

```bash
# 创建假固件用于测试
echo "FAKE_FIRMWARE_v1.0.3" > firmwares/v1.0.3.bin
dd if=/dev/zero bs=1024 count=100 | tr '\0' 'A' > firmwares/v1.1.0.bin
```

### 4. 初始化数据库（手动）

```bash
touch ota.db
```

### 5. 启动服务器

```bash
cargo run
```

服务器启动后会：
- 自动扫描 `firmwares/` 目录添加固件
- **自动 gzip 压缩固件**（生成 `.gz` 文件）
- 监听 `http://127.0.0.1:8080`

## API 文档

### 认证接口（JWT）

#### 1. 获取测试签名（开发调试）
```bash
GET /api/auth/signature?device_id=xxx
```

**响应:**
```json
{
    "device_id": "STM32_001",
    "timestamp": 1770398345,
    "signature": "eab40d78e15bcee5961c70efe693503ee4a5899b2f94461388a439c2235e0cbb",
    "curl": "curl -X POST ..."
}
```

**测试命令:**
```bash
curl "http://localhost:8080/api/auth/signature?device_id=STM32_001"
```

---

#### 2. 设备登录（获取 JWT）
```bash
POST /api/auth/login
Content-Type: application/json

{
    "device_id": "STM32_001",
    "signature": "HMAC-SHA256签名",
    "timestamp": 1770398345
}
```

**响应:**
```json
{
    "access_token": "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9...",
    "refresh_token": "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9...",
    "expires_in": 2592000,
    "token_type": "Bearer"
}
```

**测试命令:**
```bash
curl -X POST http://localhost:8080/api/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"device_id":"STM32_001","signature":"eab40d78...","timestamp":1770398345}'
```

---

#### 3. 刷新 Token
```bash
POST /api/auth/refresh
Content-Type: application/json

{
    "refresh_token": "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9..."
}
```

**测试命令:**
```bash
curl -X POST http://localhost:8080/api/auth/refresh \
  -H 'Content-Type: application/json' \
  -d '{"refresh_token":"eyJ0eXAiOiJKV1Qi..."}'
```

### 设备接口（需 JWT）

#### 4. 检查更新
```bash
GET /api/check?device_id=xxx&version=1.0.0
Authorization: Bearer {access_token}
```

**响应:**
```json
{
    "has_update": true,
    "version": "1.0.3",
    "download_url": "/firmwares/1.0.3.bin",
    "release_notes": "修复部分已知问题"
}
```

**测试命令:**
```bash
curl -H "Authorization: Bearer eyJ0eXAiOiJKV1Qi..." \
  "http://localhost:8080/api/check?device_id=STM32_001&version=1.0.0"
```

---

#### 5. 下载固件（支持断点续传 + gzip）

**普通下载：**
```bash
curl -H "Authorization: Bearer {token}" \
  http://localhost:8080/firmwares/v1.0.3.bin \
  --output firmware.bin
```

**断点续传（Range）：**
```bash
# 下载前 4KB
curl -H "Authorization: Bearer {token}" \
  -H "Range: bytes=0-4095" \
  http://localhost:8080/firmwares/v1.1.0.bin \
  --output chunk1.bin

# 下载 4KB-8KB
curl -H "Authorization: Bearer {token}" \
  -H "Range: bytes=4096-8191" \
  http://localhost:8080/firmwares/v1.1.0.bin \
  --output chunk2.bin

# 合并
cat chunk1.bin chunk2.bin > firmware.bin
```

**gzip 压缩下载：**
```bash
curl -H "Authorization: Bearer {token}" \
  -H "Accept-Encoding: gzip" \
  http://localhost:8080/firmwares/v1.1.0.bin \
  --output firmware.bin.gz

# 解压
gunzip firmware.bin.gz
```

---

#### 6. 上报进度
```bash
POST /api/progress
Authorization: Bearer {access_token}
Content-Type: application/json

{
    "device_id": "STM32_001",
    "progress": 45,
    "status": "downloading"
}
```

**状态值:** `downloading`, `installing`, `completed`, `failed`

**测试命令:**
```bash
curl -X POST http://localhost:8080/api/progress \
  -H "Authorization: Bearer eyJ0eXAiOiJKV1Qi..." \
  -H 'Content-Type: application/json' \
  -d '{"device_id":"STM32_001","progress":45,"status":"downloading"}'
```

---

#### 7. 上报结果
```bash
POST /api/result
Authorization: Bearer {access_token}
Content-Type: application/json

{
    "device_id": "STM32_001",
    "success": true,
    "new_version": "1.0.3",
    "error_message": null
}
```

**测试命令:**
```bash
curl -X POST http://localhost:8080/api/result \
  -H "Authorization: Bearer eyJ0eXAiOiJKV1Qi..." \
  -H 'Content-Type: application/json' \
  -d '{"device_id":"STM32_001","success":true,"new_version":"1.0.3"}'
```

### 管理接口

#### 8. 列出所有固件
```bash
curl http://localhost:8080/admin/firmwares
```

---

#### 9. 手动添加固件
```bash
curl -X POST http://localhost:8080/admin/firmwares \
  -H 'Content-Type: application/json' \
  -d '{"version":"1.0.5","download_path":"/firmwares/v1.0.5.bin","release_notes":"新功能","min_old_version":"1.0.0"}'
```

---

#### 10. 手动触发扫描
```bash
curl -X POST http://localhost:8080/admin/scan
```

## 完整测试流程

```bash
#!/bin/bash

# 1. 获取签名
RESPONSE=$(curl -s "http://localhost:8080/api/auth/signature?device_id=STM32_TEST")
SIGNATURE=$(echo $RESPONSE | grep -o '"signature":"[^"]*"' | cut -d'"' -f4)
TIMESTAMP=$(echo $RESPONSE | grep -o '"timestamp":[0-9]*' | cut -d':' -f2)

# 2. 登录获取 JWT
AUTH=$(curl -s -X POST http://localhost:8080/api/auth/login \
  -H 'Content-Type: application/json' \
  -d "{\"device_id\":\"STM32_TEST\",\"signature\":\"$SIGNATURE\",\"timestamp\":$TIMESTAMP}")

TOKEN=$(echo $AUTH | grep -o '"access_token":"[^"]*"' | cut -d'"' -f4)
echo "Token: $TOKEN"

# 3. 检查更新
curl -H "Authorization: Bearer $TOKEN" \
  "http://localhost:8080/api/check?device_id=STM32_TEST&version=1.0.0"

# 4. 断点续传下载（2个分片）
curl -H "Authorization: Bearer $TOKEN" \
  -H "Range: bytes=0-4095" \
  http://localhost:8080/firmwares/v1.1.0.bin \
  --output chunk1.bin

curl -H "Authorization: Bearer $TOKEN" \
  -H "Range: bytes=4096-8191" \
  http://localhost:8080/firmwares/v1.1.0.bin \
  --output chunk2.bin

cat chunk1.bin chunk2.bin > firmware.bin

# 5. gzip 下载对比
curl -H "Authorization: Bearer $TOKEN" \
  -H "Accept-Encoding: gzip" \
  http://localhost:8080/firmwares/v1.1.0.bin \
  --output firmware.gz

ls -lh firmware.bin firmware.gz  # 对比大小

# 6. 上报进度
curl -X POST http://localhost:8080/api/progress \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"device_id":"STM32_TEST","progress":50,"status":"downloading"}'

# 7. 上报成功
curl -X POST http://localhost:8080/api/result \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"device_id":"STM32_TEST","success":true,"new_version":"1.0.3"}'
```

## STM32 断点续传示例

```c
#define CHUNK_SIZE 4096  // 4KB 分片
#define BUFFER_SIZE 8192

bool download_firmware(const char* token, const char* version, uint32_t flash_addr) {
    uint32_t offset = 0;
    uint32_t total_size = get_firmware_size(version);
    
    while (offset < total_size) {
        uint32_t end = offset + CHUNK_SIZE - 1;
        if (end >= total_size) end = total_size - 1;
        
        char range[64];
        sprintf(range, "bytes=%lu-%lu", offset, end);
        
        // HTTP 请求
        http_request_t req = {
            .method = "GET",
            .path = format("/firmwares/%s.bin", version),
            .headers = {
                format("Authorization: Bearer %s", token),
                range,
                "Accept-Encoding: gzip"  // 请求压缩
            }
        };
        
        uint8_t buffer[BUFFER_SIZE];
        int status = http_request(&req, buffer, sizeof(buffer));
        
        if (status == 206 || status == 200) {
            // 解压（如果是 gzip）
            size_t data_size = req.body_len;
            if (is_gzip(buffer)) {
                data_size = gzip_decompress(buffer, req.body_len, decompressed, sizeof(decompressed));
                flash_write(flash_addr + offset, decompressed, data_size);
            } else {
                flash_write(flash_addr + offset, buffer, data_size);
            }
            
            offset += data_size;
            report_progress(offset * 100 / total_size);
        } else {
            // 失败重试该片
            delay_ms(1000);
            continue;
        }
    }
    
    return true;
}
```

## 压缩效果对比

| 固件 | 原始大小 | gzip 压缩后 | 压缩率 |
|------|---------|------------|--------|
| v1.0.3.bin | 33B | 134B | -（太小） |
| v1.1.0.bin (测试数据) | 100KB | 134B | **99.87%** |
| 真实固件 (典型) | 512KB | 200-300KB | 40-60% |

## 数据库查看

```bash
# 查看所有设备
sqlite3 ota.db "SELECT device_id, current_version, last_login FROM devices;"

# 查看固件（含压缩信息）
sqlite3 ota.db "SELECT version, is_compressed, original_size, compressed_size FROM firmwares;"

# 查看升级日志
sqlite3 ota.db "SELECT device_id, status, progress, created_at FROM update_logs ORDER BY created_at DESC LIMIT 10;"
```

## 安全说明

| 机制 | 说明 |
|------|------|
| **HMAC 签名** | 设备首次认证，防伪造 |
| **时间戳校验** | ±5分钟有效期，防重放攻击 |
| **JWT Token** | 30天有效期，后续通信凭证 |
| **Token 刷新** | Refresh Token 60天有效期 |
| **Range 请求** | 支持断点续传，防断电丢失 |
| **gzip 压缩** | 减少传输时间，降低断网概率 |

## 注意事项

1. **生产环境**: 修改 `JWT_SECRET`，使用环境变量注入
2. **HTTPS**: 生产环境必须启用 TLS
3. **密钥管理**: 设备密钥应安全烧录，不可读取
4. **数据库**: 目前需手动创建 `touch ota.db`，后续优化
5. **测试接口**: `/api/auth/signature` 仅开发使用，生产环境删除

## 后续优化方向

- [ ] 差分升级（bsdiff/bspatch）
- [ ] 固件签名验证（RSA/ECC）
- [ ] 管理员 JWT 认证
- [ ] 灰度发布（按设备分组）
- [ ] Web 管理界面
- [ ] 自动数据库创建
