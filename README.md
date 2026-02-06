以下是更新后的 README.md，包含 JWT 认证、HMAC 签名、新的 API 端点：

```markdown
# OTA 服务器 (Rust + Actix-web)

基于 Rust 和 Actix-web 的 OTA (Over-The-Air) 固件升级服务器，支持设备注册、版本检查、固件下载和升级进度跟踪。

## 功能特性

- ✅ 设备注册与 JWT Token 认证
- ✅ HMAC-SHA256 签名验证（防伪造）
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
- **序列化**: serde + serde_json
- **时间处理**: chrono
- **UUID 生成**: uuid

## 项目结构

```
OTA-Service/
├── Cargo.toml
├── README.md
├── ota.db                  # SQLite 数据库（自动生成）
├── firmwares/              # 固件存放目录
│   ├── v1.0.3.bin
│   └── ...
├── migrations/
│   ├── 001_init.sql        # 数据库初始化脚本
│   └── 002_add_secrets.sql # 设备密钥表
└── src/
├── main.rs             # 入口
├── state.rs            # 应用状态 + 数据库连接
├── jwt.rs              # JWT 生成与验证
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
echo "FAKE_FIRMWARE_v1.0.4" > firmwares/v1.0.4.bin
```

### 4. 启动服务器

```bash
cargo run
```

服务器启动后会：
- 自动创建 SQLite 数据库 (`ota.db`)
- 自动扫描 `firmwares/` 目录添加固件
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

#### 5. 下载固件
```bash
GET /firmwares/{filename}
Authorization: Bearer {access_token}
```

**测试命令:**
```bash
curl -H "Authorization: Bearer eyJ0eXAiOiJKV1Qi..." \
  http://localhost:8080/firmwares/v1.0.3.bin \
  --output firmware.bin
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
GET /admin/firmwares
```

**测试命令:**
```bash
curl http://localhost:8080/admin/firmwares
```

---

#### 9. 手动添加固件
```bash
POST /admin/firmwares
Content-Type: application/json

{
    "version": "1.0.5",
    "download_path": "/firmwares/v1.0.5.bin",
    "release_notes": "新功能发布",
    "min_old_version": "1.0.0"
}
```

**测试命令:**
```bash
curl -X POST http://localhost:8080/admin/firmwares \
  -H 'Content-Type: application/json' \
  -d '{"version":"1.0.5","download_path":"/firmwares/v1.0.5.bin","release_notes":"新功能","min_old_version":"1.0.0"}'
```

---

#### 10. 手动触发扫描
```bash
POST /admin/scan
```

**测试命令:**
```bash
curl -X POST http://localhost:8080/admin/scan
```

## 完整测试流程（JWT 版）

```bash
# 1. 获取签名并自动创建设备
RESPONSE=$(curl -s "http://localhost:8080/api/auth/signature?device_id=STM32_TEST")
SIGNATURE=$(echo $RESPONSE | grep -o '"signature":"[^"]*"' | cut -d'"' -f4)
TIMESTAMP=$(echo $RESPONSE | grep -o '"timestamp":[0-9]*' | cut -d':' -f2)

# 2. 登录获取 JWT
AUTH=$(curl -s -X POST http://localhost:8080/api/auth/login \
  -H 'Content-Type: application/json' \
  -d "{\"device_id\":\"STM32_TEST\",\"signature\":\"$SIGNATURE\",\"timestamp\":$TIMESTAMP}")

ACCESS_TOKEN=$(echo $AUTH | grep -o '"access_token":"[^"]*"' | cut -d'"' -f4)
echo "Access Token: $ACCESS_TOKEN"

# 3. 检查更新
curl -H "Authorization: Bearer $ACCESS_TOKEN" \
  "http://localhost:8080/api/check?device_id=STM32_TEST&version=1.0.0"

# 4. 下载固件
curl -H "Authorization: Bearer $ACCESS_TOKEN" \
  http://localhost:8080/firmwares/v1.0.3.bin \
  --output firmware.bin

# 5. 上报进度
curl -X POST http://localhost:8080/api/progress \
  -H "Authorization: Bearer $ACCESS_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"device_id":"STM32_TEST","progress":50,"status":"downloading"}'

# 6. 上报成功
curl -X POST http://localhost:8080/api/result \
  -H "Authorization: Bearer $ACCESS_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"device_id":"STM32_TEST","success":true,"new_version":"1.0.3"}'
```

## STM32 对接指南

### 预烧录信息（出厂时写入 Flash）
```c
#define DEVICE_ID "STM32_001"
#define SECRET "设备密钥"  // 从服务器获取或预分配
```

### 登录流程
```c
// 1. 计算 HMAC-SHA256
char message[64];
sprintf(message, "%s:%ld", DEVICE_ID, timestamp);
hmac_sha256(SECRET, message, signature);

// 2. POST /api/auth/login
// 3. 保存返回的 access_token 和 refresh_token
// 4. 后续请求 Header: Authorization: Bearer <token>
```

### Token 过期处理
```c
if (response == 401) {
    // 使用 refresh_token 获取新 access_token
    POST /api/auth/refresh
}
```

## 数据库查看

```bash
# 查看所有设备
sqlite3 ota.db "SELECT device_id, current_version, last_login FROM devices;"

# 查看设备密钥
sqlite3 ota.db "SELECT device_id, secret FROM device_secrets;"

# 查看所有固件
sqlite3 ota.db "SELECT version, download_path FROM firmwares;"

# 查看升级日志
sqlite3 ota.db "SELECT device_id, status, progress, created_at FROM update_logs ORDER BY created_at DESC LIMIT 10;"

# 查看表结构
sqlite3 ota.db ".schema"
```

## 安全说明

| 机制 | 说明 |
|------|------|
| **HMAC 签名** | 设备首次认证，防伪造 |
| **时间戳校验** | ±5分钟有效期，防重放攻击 |
| **JWT Token** | 30天有效期，后续通信凭证 |
| **Token 刷新** | Refresh Token 60天有效期 |
| **设备绑定** | Token 与 device_id 绑定，不可混用 |

## 注意事项

1. **生产环境**: 修改 `JWT_SECRET`，使用环境变量注入
2. **HTTPS**: 生产环境必须启用 TLS
3. **密钥管理**: 设备密钥应安全烧录，不可读取
4. **Token 存储**: STM32 应将 Token 存储在加密 Flash 区域

## 后续优化方向

- [ ] 添加管理员 JWT 认证（管理接口保护）
- [ ] 支持断点续传下载（Range 请求）
- [ ] 固件签名验证（RSA/ECC）
- [ ] 差分升级（减少传输量）
- [ ] 灰度发布（按设备分组）
- [ ] Web 管理界面
```

保存为 `README.md`，然后：

```bash
git add .
git commit -m "Phase 3: Add JWT authentication with HMAC-SHA256 signature

- Replace UUID token with JWT (access + refresh)
- Add HMAC-SHA256 device signature verification
- Add /api/auth/login, /api/auth/refresh, /api/auth/signature
- Update all APIs to use JWT Bearer authentication
- Add device_secrets table for pre-shared keys
- Update README with complete JWT documentation"
```

完成！明天继续 **断点续传**！🚀