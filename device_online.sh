#!/bin/bash

API="http://localhost:8080"
DEVICE_ID="STM32_TEST_002"
CURRENT_VERSION="1.0.0"  # 当前版本

# 获取 secret
SECRET=$(sqlite3 ota.db "SELECT secret FROM device_secrets WHERE device_id='${DEVICE_ID}';" 2>/dev/null)
[ -z "$SECRET" ] && SECRET="test_secret_123"

echo "========================================"
echo "  设备在线保活 - $DEVICE_ID"
echo "  当前版本: $CURRENT_VERSION"
echo "========================================"

# 登录
TIMESTAMP=$(date +%s)
SIGNATURE=$(echo -n "${DEVICE_ID}:${TIMESTAMP}" | openssl dgst -sha256 -hmac "${SECRET}" 2>/dev/null | cut -d' ' -f2)

TOKEN=$(curl -s -X POST "${API}/api/auth/login" \
  -H 'Content-Type: application/json' \
  -d "{\"device_id\":\"${DEVICE_ID}\",\"signature\":\"${SIGNATURE}\",\"timestamp\":${TIMESTAMP}}" \
  | grep -o '"access_token":"[^"]*"' | cut -d'"' -f4)

[ -z "$TOKEN" ] && { echo "登录失败"; exit 1; }

echo "登录成功，开始在线..."

# 心跳 + 检查升级循环
COUNT=0
while true; do
    COUNT=$((COUNT + 1))
    TIME=$(date +%H:%M:%S)

    # 发送心跳
    HB=$(curl -s -X POST "${API}/api/heartbeat" -H "Authorization: Bearer ${TOKEN}")

    if ! echo "$HB" | grep -q '"success":true'; then
        echo "[$TIME] ❌ 心跳失败"
        sleep 10
        continue
    fi

    # 每3次心跳（30秒）检查一次升级
    if [ $((COUNT % 3)) -eq 0 ]; then
        echo -ne "\r[$TIME] 💚 在线 (#$COUNT) | 检查升级... "

        CHECK=$(curl -s -H "Authorization: Bearer ${TOKEN}" \
            "${API}/api/check?device_id=${DEVICE_ID}&version=${CURRENT_VERSION}")

        # 解析是否有更新
        HAS_UPDATE=$(echo "$CHECK" | grep -o '"has_update":[^,]*' | cut -d':' -f2)
        TARGET_VER=$(echo "$CHECK" | grep -o '"version":"[^"]*"' | cut -d'"' -f4)

        if [ "$HAS_UPDATE" = "true" ] && [ -n "$TARGET_VER" ]; then
            echo -e "\n\n🚀 收到升级指令: $CURRENT_VERSION → $TARGET_VER"

            # 模拟升级过程（上报进度）
            echo "[1/3] 下载中..."
            curl -s -X POST "${API}/api/progress" \
                -H "Authorization: Bearer ${TOKEN}" \
                -H 'Content-Type: application/json' \
                -d "{\"device_id\":\"${DEVICE_ID}\",\"progress\":50,\"status\":\"downloading\"}" > /dev/null
            sleep 2

            echo "[2/3] 安装中..."
            curl -s -X POST "${API}/api/progress" \
                -H "Authorization: Bearer ${TOKEN}" \
                -H 'Content-Type: application/json' \
                -d "{\"device_id\":\"${DEVICE_ID}\",\"progress\":100,\"status\":\"installing\"}" > /dev/null
            sleep 2

            echo "[3/3] 升级完成，上报结果..."
            curl -s -X POST "${API}/api/result" \
                -H "Authorization: Bearer ${TOKEN}" \
                -H 'Content-Type: application/json' \
                -d "{\"device_id\":\"${DEVICE_ID}\",\"success\":true,\"new_version\":\"${TARGET_VER}\"}" > /dev/null

            echo "✅ 升级成功: $TARGET_VER"
            CURRENT_VERSION=$TARGET_VER
            echo -e "\n继续在线等待...\n"
        else
            echo "无更新"
        fi
    else
        echo -ne "\r[$TIME] 💚 在线 (#$COUNT) | 版本: $CURRENT_VERSION    "
    fi

    sleep 10
done