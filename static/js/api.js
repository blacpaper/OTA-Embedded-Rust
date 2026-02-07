/**
 * OTA Server API 封装
 */

const API = {
    baseUrl: '',

    // GET 请求
    async get(endpoint) {
        const response = await fetch(`${this.baseUrl}${endpoint}`);
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        return response.json();
    },

    // POST 请求
    async post(endpoint, data) {
        const response = await fetch(`${this.baseUrl}${endpoint}`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(data)
        });
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        return response.json();
    },

    // 设备相关
    devices: {
        list: () => API.get('/admin/devices'),
        history: (id) => API.get(`/admin/device/${id}/history`),
        setTarget: (deviceId, version) => API.post('/admin/device/target', {
            device_id: deviceId,
            target_version: version
        })
    },

    // 日志相关
    logs: {
        recent: () => API.get('/admin/logs/recent')
    },

    // 固件相关
    firmwares: {
        list: () => API.get('/admin/firmwares'),
        add: (data) => API.post('/admin/firmwares', data),
        scan: () => API.post('/admin/scan', {}),
        upload: (formData, onProgress) => {
            return new Promise((resolve, reject) => {
                const xhr = new XMLHttpRequest();

                xhr.upload.addEventListener('progress', (e) => {
                    if (e.lengthComputable) {
                        const percent = Math.round((e.loaded / e.total) * 100);
                        onProgress?.(percent);
                    }
                });

                xhr.addEventListener('load', () => {
                    if (xhr.status === 200) {
                        resolve(JSON.parse(xhr.response));
                    } else {
                        reject(new Error(xhr.responseText));
                    }
                });

                xhr.addEventListener('error', () => reject(new Error('Upload failed')));

                xhr.open('POST', '/admin/firmwares/upload');
                xhr.send(formData);
            });
        }
    },

    // 批量操作
    batch: {
        setTarget: (deviceIds, version) => API.post('/admin/devices/batch', {
            device_ids: deviceIds,
            target_version: version
        }),
        rollback: (deviceIds) => API.post('/admin/devices/batch-rollback', deviceIds)
    },

    // 统计
    stats: () => API.get('/admin/stats')
};

