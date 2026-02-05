好的，这是一个完整的 README.md 文件，包含项目介绍、架构说明和所有测试指令：

```markdown
# OTA 服务器 (Rust + Actix-web)

基于 Rust 和 Actix-web 的 OTA (Over-The-Air) 固件升级服务器，支持设备注册、版本检查、固件下载和升级进度跟踪。

## 功能特性

- ✅ 设备注册与 Token 认证
- ✅ 固件版本检查与更新提示
- ✅ 带 Token 验证的固件下载
- ✅ 升级进度实时上报
- ✅ 升级结果记录
- ✅ 自动扫描 + 手动管理固件
- ✅ SQLite 数据持久化

## 技术栈

- **框架**: Actix-web
- **数据库**: SQLite (sqlx)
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
│   └── 001_init.sql        # 数据库初始化脚本
└── src/
├── main.rs             # 入口
├── state.rs            # 应用状态 + 数据库连接
├── handlers/
│   ├── mod.rs          # 设备 API 处理器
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

### 设备接口

#### 1. 设备注册
```bash
POST /api/register
Content-Type: application/json

{
    "device_id": "device_001"
}
```

**响应:**
```json
{
    "token": "550e8400-e29b-41d4-a716-446655440000",
    "message": "Successfully created new device"
}
```

**测试命令:**
```bash
curl -X POST http://localhost:8080/api/register \
  -H "Content-Type: application/json" \
  -d '{"device_id": "device_001"}'
```

---

#### 2. 检查更新
```bash
GET /api/check?device_id=xxx&version=1.0.0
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
curl "http://localhost:8080/api/check?device_id=device_001&version=1.0.0"
```

---

#### 3. 下载固件 (需 Token)
```bash
GET /firmwares/{filename}
Authorization: Bearer {token}
```

**测试命令:**
```bash
curl -H "Authorization: Bearer 你的Token" \
  http://localhost:8080/firmwares/v1.0.3.bin \
  --output firmware.bin
```

---

#### 4. 上报进度
```bash
POST /api/progress
Authorization: Bearer {token}
Content-Type: application/json

{
    "device_id": "device_001",
    "progress": 45,
    "status": "downloading"
}
```

**状态值:** `downloading`, `installing`, `completed`, `failed`

**测试命令:**
```bash
curl -X POST http://localhost:8080/api/progress \
  -H "Authorization: Bearer 你的Token" \
  -H "Content-Type: application/json" \
  -d '{
    "device_id": "device_001",
    "progress": 45,
    "status": "downloading"
  }'
```

---

#### 5. 上报结果
```bash
POST /api/result
Authorization: Bearer {token}
Content-Type: application/json

{
    "device_id": "device_001",
    "success": true,
    "new_version": "1.0.3",
    "error_message": null
}
```

**测试命令:**
```bash
curl -X POST http://localhost:8080/api/result \
  -H "Authorization: Bearer 你的Token" \
  -H "Content-Type: application/json" \
  -d '{
    "device_id": "device_001",
    "success": true,
    "new_version": "1.0.3",
    "error_message": null
  }'
```

### 管理接口

#### 1. 列出所有固件
```bash
GET /admin/firmwares
```

**测试命令:**
```bash
curl http://localhost:8080/admin/firmwares
```

---

#### 2. 手动添加固件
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
  -H "Content-Type: application/json" \
  -d '{
    "version": "1.0.5",
    "download_path": "/firmwares/v1.0.5.bin",
    "release_notes": "新功能发布",
    "min_old_version": "1.0.0"
  }'
```

---

#### 3. 手动触发扫描
```bash
POST /admin/scan
```

**测试命令:**
```bash
curl -X POST http://localhost:8080/admin/scan
```

## 完整测试流程

```bash
# 1. 注册设备
TOKEN=$(curl -s -X POST http://localhost:8080/api/register \
  -H "Content-Type: application/json" \
  -d '{"device_id":"test_device"}' | grep -o '"token":"[^"]*"' | cut -d'"' -f4)

echo "Token: $TOKEN"

# 2. 检查更新
curl "http://localhost:8080/api/check?device_id=test_device&version=1.0.0"

# 3. 下载固件
curl -H "Authorization: Bearer $TOKEN" \
  http://localhost:8080/firmwares/v1.0.3.bin \
  --output test_firmware.bin

# 4. 上报进度
curl -X POST http://localhost:8080/api/progress \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"device_id":"test_device","progress":50,"status":"downloading"}'

# 5. 上报成功
curl -X POST http://localhost:8080/api/result \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"device_id":"test_device","success":true,"new_version":"1.0.3"}'
```

## 数据库查看

```bash
# 查看所有设备
sqlite3 ota.db "SELECT device_id, token, current_version FROM devices;"

# 查看所有固件
sqlite3 ota.db "SELECT version, download_path FROM firmwares;"

# 查看升级日志
sqlite3 ota.db "SELECT device_id, status, progress, created_at FROM update_logs ORDER BY created_at DESC LIMIT 10;"

# 查看表结构
sqlite3 ota.db ".schema"
```

## 固件命名规范

自动扫描支持以下格式：
- `v1.0.3.bin` → 版本 `1.0.3`
- `1.0.3.bin` → 版本 `1.0.3`
- `v1.0.3_release.bin` → 版本 `1.0.3`

## 注意事项

1. **Token 持久化**: 设备 Token 存储在数据库中，重启服务器不会丢失
2. **固件扫描**: 服务器启动时自动扫描 `firmwares/` 目录，也可通过 `/admin/scan` 手动触发
3. **权限**: 管理接口目前无认证，仅在内网使用

## 后续优化方向

- [ ] 添加 JWT 认证
- [ ] 支持多版本灰度发布
- [ ] 添加 Web 管理界面
- [ ] 支持断点续传下载
- [ ] 添加设备在线状态监控
```

把这个保存为项目根目录的 `README.md` 即可！