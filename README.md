
---

## README.md

```markdown
# OTA 固件升级服务器 (Rust + Actix-web)

基于 Rust 的高性能 OTA (Over-The-Air) 固件升级服务器，支持设备管理、固件分发、增量更新和 Web 管理界面。

## 功能特性

- ✅ **JWT + HMAC-SHA256 设备认证** - 安全防伪造
- ✅ **Web 管理界面** - 实时设备状态、批量操作
- ✅ **固件上传** - 拖拽上传，自动 gzip 压缩
- ✅ **断点续传** - HTTP Range 支持
- ✅ **增量更新** - bsdiff 差分包
- ✅ **心跳保活** - 设备在线状态实时显示
- ✅ **升级历史** - 完整记录追踪
- ✅ **流量统计** - 压缩率、节省流量图表

## 技术栈

| 组件 | 技术 |
|------|------|
| 后端框架 | Actix-web 4 |
| 数据库 | SQLite (sqlx) |
| 认证 | JWT + HMAC-SHA256 |
| 压缩 | gzip (async-compression) |
| 差分 | bsdiff |
| 前端 | Tailwind CSS + Chart.js |

## 快速开始

### 1. 克隆并构建

```bash
git clone <your-repo>
cd OTA-Service
cargo build --release
```

### 2. 准备目录

```bash
mkdir -p firmwares patches static/css static/js
```

### 3. 创建测试固件

```bash
# 创建随机固件
dd if=/dev/urandom of=firmwares/v1.0.0.bin bs=1024 count=100
dd if=/dev/urandom of=firmwares/v1.0.1.bin bs=1024 count=120
dd if=/dev/urandom of=firmwares/v1.1.0.bin bs=1024 count=150
```

### 4. 启动服务器

```bash
cargo run
# 或 release 模式
cargo run --release
```

服务启动后：
- API: http://127.0.0.1:8080
- 管理界面: http://127.0.0.1:8080/admin

### 5. 连接设备（模拟）

```bash
./scripts/device_keepalive.sh
```

或使用完整测试脚本：
```bash
./scripts/test_device.sh
```

## 项目结构

```
OTA-Service/
├── Cargo.toml
├── README.md
├── migrations/
│   └── init.sql              # 数据库初始化
├── firmwares/                # 固件存放目录
│   ├── v1.0.0.bin
│   └── v1.0.0.bin.gz        # 自动压缩
├── patches/                  # 差分包目录
├── scripts/                  # 测试脚本
│   ├── device_keepalive.sh   # 设备在线模拟
│   └── test_device.sh        # 完整测试流程
├── src/
│   ├── main.rs               # 入口
│   ├── state.rs              # 应用状态
│   ├── jwt.rs                # JWT/HMAC 认证
│   ├── compress.rs           # gzip 压缩
│   ├── delta.rs              # 差分包生成
│   ├── handlers/
│   │   ├── mod.rs            # 公共工具
│   │   ├── device.rs         # 设备 API
│   │   ├── auth.rs           # 认证 API
│   │   ├── admin.rs          # 管理 API
│   │   └── delta.rs          # 增量更新 API
│   └── models/
│       └── mod.rs            # 数据模型
└── static/                   # Web 前端
    ├── index.html
    ├── css/style.css
    └── js/
        ├── api.js
        ├── app.js
        └── charts.js
```

## API 文档

### 设备端 API

| 接口 | 方法 | 说明 |
|------|------|------|
| `/api/register` | POST | 设备注册 |
| `/api/auth/login` | POST | HMAC 登录获取 JWT |
| `/api/auth/refresh` | POST | 刷新 Token |
| `/api/check` | GET | 检查更新（含 target_version）|
| `/api/heartbeat` | POST | 心跳保活 |
| `/api/progress` | POST | 上报升级进度 |
| `/api/result` | POST | 上报升级结果 |
| `/firmwares/{file}` | GET | 下载固件（支持 Range）|
| `/api/delta/check` | GET | 检查差分包 |
| `/api/delta/download` | GET | 下载差分包 |

### 管理端 API

| 接口 | 方法 | 说明 |
|------|------|------|
| `/admin` | GET | Web 管理界面 |
| `/admin/devices` | GET | 设备列表 |
| `/admin/devices/batch` | POST | 批量设置目标版本 |
| `/admin/devices/batch-rollback` | POST | 批量回滚 |
| `/admin/firmwares` | GET/POST | 固件列表/添加 |
| `/admin/firmwares/upload` | POST | 上传固件 |
| `/admin/stats` | GET | 统计数据 |
| `/admin/logs/recent` | GET | 最近日志 |

## 设备端集成（STM32）

### 1. HMAC-SHA256 签名

```c
#include "hmac_sha256.h"

void login(const char* device_id, const char* secret) {
    int64_t timestamp = get_timestamp();
    
    char message[128];
    snprintf(message, sizeof(message), "%s:%lld", device_id, timestamp);
    
    uint8_t hash[32];
    hmac_sha256((uint8_t*)secret, strlen(secret), 
                (uint8_t*)message, strlen(message), hash);
    
    // hex encode signature...
    // POST /api/auth/login
}
```

### 2. 心跳 + 检查升级

```c
void main_loop() {
    while (1) {
        // 每 10 秒心跳
        send_heartbeat();
        
        // 每 30 秒检查升级
        if (count % 3 == 0) {
            UpdateInfo info = check_update(current_version);
            if (info.has_update) {
                download_firmware(info.download_url);
                install_firmware();
                report_result(true, info.version);
            }
        }
        
        sleep(10);
    }
}
```

### 3. 断点续传下载

```c
bool download_with_resume(const char* url, uint32_t flash_addr) {
    uint32_t offset = get_saved_offset();  // 从 EEPROM 读取
    
    while (offset < total_size) {
        http_request_t req = {
            .headers = {
                "Authorization: Bearer {token}",
                "Range: bytes={offset}-{offset+4095}"
            }
        };
        
        // 下载分片 -> 写入 Flash -> 保存 offset
        // 断电后从 offset 继续
    }
}
```

## Web 界面操作

1. **查看设备状态** - 在线/离线、当前版本、升级状态
2. **批量操作** - 勾选多个设备，批量升级/回滚
3. **上传固件** - 拖拽 .bin 文件，自动压缩
4. **查看统计** - 升级趋势、版本分布、流量节省
5. **强制升级** - 点击"升级"按钮，设置目标版本

## 测试脚本

```bash
# 设备在线模拟（保持心跳，等待升级指令）
./scripts/device_keepalive.sh

# 完整测试（注册、登录、升级全流程）
./scripts/test_device.sh
```

## 配置说明

### JWT Secret（生产环境必须修改）

`src/jwt.rs`:
```rust
const JWT_SECRET: &[u8] = b"your-secret-key-here";
```

### 数据库

SQLite 文件 `ota.db` 不会自动生成，如需重置：
```bash
rm ota.db
touch ota.db
cargo run
```
