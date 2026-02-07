#!/bin/bash

API="http://localhost:8080"
DEVICE_ID="STM32_TEST_001"

echo "=== 1. 注册设备（如果不存在）==="
REGISTER=$(curl -s -X POST "${API}/api/register" \
  -H 'Content-Type: application/json' \
  -d "{\"device_id\":\"${DEVICE_ID}\"}")
echo "Register: $REGISTER"

# 从数据库获取 secret（需要安装 sqlite3）
SECRET=$(sqlite3 ota.db "SELECT secret FROM device_secrets WHERE device_id='${DEVICE_ID}';" 2>/dev/null)

# 如果查不到，用默认测试 secret
if [ -z "$SECRET" ]; then
    SECRET="test_secret_123"
    echo "Using default secret: $SECRET"
else
    echo "Got secret from DB: $SECRET"
fi

echo -e "\n=== 2. 计算 HMAC 签名并登录 ==="
TIMESTAMP=$(date +%s)
SIGNATURE=$(echo -n "${DEVICE_ID}:${TIMESTAMP}" | openssl dgst -sha256 -hmac "${SECRET}" 2>/dev/null | cut -d' ' -f2)

echo "Timestamp: $TIMESTAMP"
echo "Signature: $SIGNATURE"

AUTH=$(curl -s -X POST "${API}/api/auth/login" \
  -H 'Content-Type: application/json' \
  -d "{\"device_id\":\"${DEVICE_ID}\",\"signature\":\"${SIGNATURE}\",\"timestamp\":${TIMESTAMP}}")

echo "Login response: $AUTH"
TOKEN=$(echo "$AUTH" | grep -o '"access_token":"[^"]*"' | cut -d'"' -f4)

if [ -z "$TOKEN" ]; then
    echo "❌ 登录失败"
    exit 1
fi

echo "✅ JWT: ${TOKEN:0:50}..."

echo -e "\n=== 3. 检查更新 ==="
curl -s -H "Authorization: Bearer ${TOKEN}" \
  "${API}/api/check?device_id=${DEVICE_ID}&version=1.0.0" | jq . 2>/dev/null || \
curl -s -H "Authorization: Bearer ${TOKEN}" \
  "${API}/api/check?device_id=${DEVICE_ID}&version=1.0.0"

echo -e "\n\n=== 4. 测试心跳（单次）==="
HEARTBEAT=$(curl -s -X POST "${API}/api/heartbeat" \
  -H "Authorization: Bearer ${TOKEN}")
echo "Response: ${HEARTBEAT}"

# 检查是否成功
if echo "${HEARTBEAT}" | grep -q '"success":true'; then
    echo "✅ 心跳成功"
else
    echo "❌ 心跳失败"
    exit 1
fi

echo -e "\n=== 5. 上报进度：30% 下载中 ==="
curl -s -X POST "${API}/api/progress" \
  -H "Authorization: Bearer ${TOKEN}" \
  -H 'Content-Type: application/json' \
  -d "{\"device_id\":\"${DEVICE_ID}\",\"progress\":30,\"status\":\"downloading\"}"

echo -e "\n\n=== 6. 上报进度：100% 安装中 ==="
curl -s -X POST "${API}/api/progress" \
  -H "Authorization: Bearer ${TOKEN}" \
  -H 'Content-Type: application/json' \
  -d "{\"device_id\":\"${DEVICE_ID}\",\"progress\":100,\"status\":\"installing\"}"

echo -e "\n\n=== 7. 上报升级结果：成功 ==="
curl -s -X POST "${API}/api/result" \
  -H "Authorization: Bearer ${TOKEN}" \
  -H 'Content-Type: application/json' \
  -d "{\"device_id\":\"${DEVICE_ID}\",\"success\":true,\"new_version\":\"1.2.0\"}"

echo -e "\n\n=== 8. 循环心跳（每 10 秒一次，按 Ctrl+C 停止）==="
echo "Token: ${TOKEN}"
echo ""

COUNTER=0
while true; do
    COUNTER=$((COUNTER + 1))
    RESULT=$(curl -s -X POST "${API}/api/heartbeat" \
      -H "Authorization: Bearer ${TOKEN}")

    if echo "${RESULT}" | grep -q '"success":true'; then
        echo "[${COUNTER}] ✅ $(date +%H:%M:%S)"
    else
        echo "[${COUNTER}] ❌ $(date +%H:%M:%S) - ${RESULT}"
    fi

    sleep 10
done