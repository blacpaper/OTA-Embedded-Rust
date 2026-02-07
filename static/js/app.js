/**
 * OTA 管理应用主逻辑
 */

const app = {
    // 数据缓存
    data: {
        devices: [],
        logs: [],
        firmwares: [],
        refreshInterval: null,
        countdown: 5,
        selectedDevices: new Set()
    },

    // 初始化
    init() {
        this.refreshAll();
        this.startAutoRefresh();
        this.startCountdown();
        this.initUpload();
    },

    // 刷新所有数据
    async refreshAll() {
        try {
            const [devices, logs, firmwares, stats] = await Promise.all([
                API.devices.list(),
                API.logs.recent(),
                API.firmwares.list(),
                API.stats()  // 这里解构出来
            ]);

            this.data.devices = devices;
            this.data.logs = logs;
            this.data.firmwares = firmwares;

            // 更新统计卡片
            if (stats) {
                document.getElementById('total-devices').textContent = stats.total_devices || 0;
                document.getElementById('online-devices').textContent = stats.online_count || 0;
                document.getElementById('updating-devices').textContent = (stats.today_success || 0) + (stats.today_failed || 0);
                document.getElementById('failed-devices').textContent = stats.today_failed || 0;

                // 图表
                if (stats.daily_trend && typeof charts !== 'undefined') {
                    charts.renderTrend(stats.daily_trend);
                }
                if (stats.version_distribution && typeof charts !== 'undefined') {
                    charts.renderVersion(stats.version_distribution);
                }
                if (stats.compression && typeof charts !== 'undefined') {
                    charts.updateCompression(stats.compression);
                }
            }

            this.renderDevices();
            this.renderFirmwares();

        } catch (e) {
            console.error('刷新失败:', e);
            // 即使 stats 失败，也尝试渲染设备和固件
            this.renderDevices();
            this.renderFirmwares();
        }
    },

    // 更新统计卡片
    updateStatCards(stats) {
        document.getElementById('total-devices').textContent = stats.total_devices;
        document.getElementById('online-devices').textContent = stats.online_count;
        document.getElementById('updating-devices').textContent = stats.today_total;
        document.getElementById('failed-devices').textContent = stats.today_failed;
    },

    // 渲染设备列表
    renderDevices() {
        const tbody = document.getElementById('device-list');
        tbody.innerHTML = '';

        // 先确保表头有复选框
        const theadRow = document.querySelector('#device-list').closest('table').querySelector('thead tr');
        if (!theadRow.querySelector('th:first-child input[type="checkbox"]')) {
            // 清空表头重新构建
            theadRow.innerHTML = `
            <th class="px-6 py-3 text-left">
                <input type="checkbox" id="select-all" 
                       class="rounded border-gray-300 text-blue-600 focus:ring-blue-500">
            </th>
            <th class="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase">设备ID</th>
            <th class="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase">当前版本</th>
            <th class="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase">状态</th>
            <th class="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase">升级状态</th>
            <th class="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase">最后活动</th>
            <th class="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase">操作</th>
        `;

            document.getElementById('select-all').addEventListener('change', (e) => {
                this.toggleSelectAll(e.target.checked);
            });
        }

        this.data.devices.forEach(dev => {
            const online = this.isOnline(dev.last_update_time);
            const devLogs = this.data.logs.filter(l => l.device_id === dev.device_id);
            const finalLog = devLogs.find(l => ['completed', 'failed'].includes(l.status))
                || devLogs[0]
                || null;
            const upgradeStatus = this.getUpgradeStatus(finalLog);
            const isSelected = this.data.selectedDevices.has(dev.device_id);

            const row = document.createElement('tr');
            row.className = 'hover:bg-gray-50';
            row.innerHTML = `
            <td class="px-6 py-4">
                <input type="checkbox" value="${dev.device_id}" 
                       class="device-checkbox rounded border-gray-300 text-blue-600 focus:ring-blue-500"
                       ${isSelected ? 'checked' : ''}>
            </td>
            <td class="px-6 py-4 font-mono text-sm">${dev.device_id}</td>
            <td class="px-6 py-4">${dev.current_version || '-'}</td>
            <td class="px-6 py-4">
                <span class="px-2 py-1 rounded text-xs font-medium ${online ? 'bg-green-100 text-green-800' : 'bg-red-100 text-red-800'}">
                    ${online ? '🟢 在线' : '🔴 离线'}
                </span>
            </td>
            <td class="px-6 py-4">
                <span class="px-2 py-1 rounded text-xs font-medium ${upgradeStatus.class}">
                    ${upgradeStatus.text}
                </span>
            </td>
            <td class="px-6 py-4 text-sm text-gray-500">${this.formatTime(dev.last_update_time)}</td>
            <td class="px-6 py-4">
                <button onclick="app.forceUpdate('${dev.device_id}')" 
                        class="text-blue-600 hover:text-blue-800 text-sm mr-3 font-medium">
                    升级
                </button>
                <button onclick="app.showHistory('${dev.device_id}')" 
                        class="text-gray-600 hover:text-gray-800 text-sm font-medium">
                    历史
                </button>
            </td>
        `;

            // 绑定复选框事件
            const checkbox = row.querySelector('.device-checkbox');
            checkbox.addEventListener('change', (e) => {
                this.toggleDevice(dev.device_id, e.target.checked);
            });

            tbody.appendChild(row);
        });

        this.renderBatchToolbar();
    },

    // 渲染固件列表
    renderFirmwares() {
        const tbody = document.getElementById('firmware-list');
        tbody.innerHTML = '';

        console.log('Firmwares:', this.data.firmwares); // 调试

        if (!this.data.firmwares || this.data.firmwares.length === 0) {
            tbody.innerHTML = '<tr><td colspan="5" class="px-6 py-4 text-center text-gray-500">暂无固件数据</td></tr>';
            return;
        }

        this.data.firmwares.forEach(fw => {
            const ratio = fw.is_compressed && fw.original_size && fw.compressed_size
                ? ((1 - fw.compressed_size/fw.original_size) * 100).toFixed(1) + '%'
                : '-';

            const row = document.createElement('tr');
            row.className = 'hover:bg-gray-50';
            row.innerHTML = `
            <td class="px-6 py-4 font-medium">${fw.version || '-'}</td>
            <td class="px-6 py-4">${this.formatSize(fw.original_size)}</td>
            <td class="px-6 py-4">${fw.is_compressed ? this.formatSize(fw.compressed_size) : '-'}</td>
            <td class="px-6 py-4 text-green-600 font-medium">${ratio}</td>
            <td class="px-6 py-4 text-sm text-gray-500">${fw.created_at ? new Date(fw.created_at).toLocaleString() : '-'}</td>
        `;
            tbody.appendChild(row);
        });
    },

    // 强制升级
    forceUpdate(deviceId) {
        const version = prompt(`为设备 ${deviceId} 设置目标版本：`);
        if (!version) return;

        API.devices.setTarget(deviceId, version)
            .then(data => {
                alert(data.message || '设置成功');
                this.refreshAll();
            })
            .catch(e => alert('失败: ' + e.message));
    },

    // 显示历史
    async showHistory(deviceId) {
        try {
            const history = await API.devices.history(deviceId);

            let html = '<div class="max-h-64 overflow-y-auto"><table class="w-full text-sm">';
            html += '<thead><tr class="border-b bg-gray-50">';
            html += '<th class="text-left py-2 px-2">时间</th>';
            html += '<th class="text-left py-2 px-2">从版本</th>';
            html += '<th class="text-left py-2 px-2">到版本</th>';
            html += '<th class="text-left py-2 px-2">状态</th></tr></thead><tbody>';

            history.forEach(h => {
                const statusClass = h.status === 'completed' ? 'text-green-600' :
                    h.status === 'failed' ? 'text-red-600' : 'text-yellow-600';
                html += `<tr class="border-b hover:bg-gray-50">
                    <td class="py-2 px-2">${new Date(h.created_at).toLocaleString()}</td>
                    <td class="py-2 px-2">${h.from_version || '-'}</td>
                    <td class="py-2 px-2">${h.to_version || '-'}</td>
                    <td class="py-2 px-2 ${statusClass} font-medium">${h.status}</td>
                </tr>`;
            });

            html += '</tbody></table></div>';

            this.showModal(`设备 ${deviceId} 升级历史`, html, () => this.closeModal());
        } catch (e) {
            alert('加载历史失败: ' + e.message);
        }
    },

    // 工具函数
    isOnline(lastTime) {
        if (!lastTime) return false;
        const last = new Date(lastTime);
        const now = new Date();
        return (now - last) < 2 * 60 * 1000;
    },

    getUpgradeStatus(log) {
        if (!log) return { text: '-', class: '' };
        const map = {
            'completed': { text: '✅ 成功', class: 'bg-green-100 text-green-800' },
            'failed': { text: '❌ 失败', class: 'bg-red-100 text-red-800' },
            'downloading': { text: '📥 下载中', class: 'bg-yellow-100 text-yellow-800' },
            'installing': { text: '🔧 安装中', class: 'bg-yellow-100 text-yellow-800' }
        };
        return map[log.status] || { text: log.status, class: '' };
    },

    formatTime(timeStr) {
        if (!timeStr) return '-';
        const date = new Date(timeStr);
        const now = new Date();
        const diff = Math.floor((now - date) / 1000);

        if (diff < 60) return '刚刚';
        if (diff < 3600) return Math.floor(diff/60) + '分钟前';
        if (diff < 86400) return Math.floor(diff/3600) + '小时前';
        return date.toLocaleString();
    },

    formatSize(bytes) {
        if (!bytes) return '-';
        if (bytes < 1024) return bytes + ' B';
        if (bytes < 1024*1024) return (bytes/1024).toFixed(1) + ' KB';
        return (bytes/1024/1024).toFixed(2) + ' MB';
    },

    // 弹窗
    showModal(title, content, onConfirm) {
        document.getElementById('modal-title').textContent = title;
        document.getElementById('modal-content').innerHTML = content;
        document.getElementById('modal-confirm').onclick = onConfirm;
        document.getElementById('modal').classList.remove('hidden');
    },

    closeModal() {
        document.getElementById('modal').classList.add('hidden');
    },

    // 全选/取消全选
    toggleSelectAll(checked) {
        if (checked) {
            this.data.devices.forEach(d => this.data.selectedDevices.add(d.device_id));
        } else {
            this.data.selectedDevices.clear();
        }
        this.renderDevices();
    },

    // 单个选择
    toggleDevice(deviceId, checked) {
        if (checked) {
            this.data.selectedDevices.add(deviceId);
        } else {
            this.data.selectedDevices.delete(deviceId);
        }
        this.renderBatchToolbar();
    },

    // 渲染批量操作工具栏
    renderBatchToolbar() {
        const count = this.data.selectedDevices.size;
        let toolbar = document.getElementById('batch-toolbar');

        if (count === 0) {
            if (toolbar) toolbar.remove();
            return;
        }

        if (!toolbar) {
            toolbar = document.createElement('div');
            toolbar.id = 'batch-toolbar';
            toolbar.className = 'fixed bottom-6 left-1/2 transform -translate-x-1/2 bg-white shadow-lg rounded-full px-6 py-3 flex items-center gap-4 z-40 fade-in';
            document.body.appendChild(toolbar);
        }

        toolbar.innerHTML = `
            <span class="font-medium text-gray-700">已选择 ${count} 个设备</span>
            <div class="h-4 w-px bg-gray-300"></div>
            <button onclick="app.batchUpdate()" class="bg-blue-500 hover:bg-blue-600 text-white px-4 py-2 rounded-full text-sm font-medium">
                批量升级
            </button>
            <button onclick="app.batchRollback()" class="bg-orange-500 hover:bg-orange-600 text-white px-4 py-2 rounded-full text-sm font-medium">
                批量回滚
            </button>
            <button onclick="app.clearSelection()" class="text-gray-500 hover:text-gray-700 text-sm">
                取消
            </button>
        `;
    },

    // 批量升级
    batchUpdate() {
        const ids = Array.from(this.data.selectedDevices);
        const version = prompt(`为选中的 ${ids.length} 个设备设置目标版本：`);
        if (!version) return;

        API.batch.setTarget(ids, version)
            .then(data => {
                alert(data.message);
                this.clearSelection();
                this.refreshAll();
            })
            .catch(e => alert('失败: ' + e.message));
    },

    // 批量回滚
    batchRollback() {
        const ids = Array.from(this.data.selectedDevices);
        if (!confirm(`确定要回滚选中的 ${ids.length} 个设备到上一版本？`)) return;

        API.batch.rollback(ids)
            .then(data => {
                alert(data.message);
                this.clearSelection();
                this.refreshAll();
            })
            .catch(e => alert('失败: ' + e.message));
    },

    // 清空选择
    clearSelection() {
        this.data.selectedDevices.clear();
        this.renderDevices();
    },

    // 自动刷新
    startAutoRefresh() {
        this.data.refreshInterval = setInterval(() => this.refreshAll(), 5000);
    },

    startCountdown() {
        setInterval(() => {
            this.data.countdown--;
            if (this.data.countdown <= 0) this.data.countdown = 5;
            const el = document.getElementById('countdown');
            if (el) el.textContent = this.data.countdown;
        }, 1000);
    },

    // 初始化上传功能
    initUpload() {
        const uploadArea = document.getElementById('upload-area');
        const fileInput = document.getElementById('file-input');

        // 点击上传
        uploadArea.addEventListener('click', () => fileInput.click());

        // 选择文件
        fileInput.addEventListener('change', (e) => {
            if (e.target.files.length > 0) {
                this.handleUpload(e.target.files[0]);
            }
        });

        // 拖拽上传
        uploadArea.addEventListener('dragover', (e) => {
            e.preventDefault();
            uploadArea.classList.add('border-blue-500', 'bg-blue-50');
        });

        uploadArea.addEventListener('dragleave', () => {
            uploadArea.classList.remove('border-blue-500', 'bg-blue-50');
        });

        uploadArea.addEventListener('drop', (e) => {
            e.preventDefault();
            uploadArea.classList.remove('border-blue-500', 'bg-blue-50');

            const files = e.dataTransfer.files;
            if (files.length > 0) {
                this.handleUpload(files[0]);
            }
        });
    },

// 处理上传
    handleUpload(file) {
        // 验证文件名
        if (!file.name.endsWith('.bin')) {
            alert('只支持 .bin 文件');
            return;
        }

        // 提取版本号（从文件名，如 v1.0.1.bin -> 1.0.1）
        const versionMatch = file.name.match(/v?(\d+\.\d+\.\d+)/);
        const version = versionMatch ? versionMatch[1] : '';

        const inputVersion = prompt('请输入固件版本号：', version);
        if (!inputVersion) return;

        // 显示进度
        document.getElementById('upload-filename').textContent = file.name;
        document.getElementById('upload-progress').classList.remove('hidden');

        // 创建 FormData
        const formData = new FormData();
        formData.append('version', inputVersion);
        formData.append('file', file);

        // 上传
        API.firmwares.upload(formData, (percent) => {
            document.getElementById('upload-percent').textContent = percent + '%';
            document.getElementById('progress-bar').style.width = percent + '%';
        })
            .then(data => {
                alert(`上传成功！\n版本: ${data.version}\n压缩率: ${data.compression_ratio}`);
                document.getElementById('upload-progress').classList.add('hidden');
                document.getElementById('progress-bar').style.width = '0%';
                document.getElementById('file-input').value = '';
                this.refreshAll();
            })
            .catch(e => {
                alert('上传失败: ' + e.message);
                document.getElementById('upload-progress').classList.add('hidden');
            });
    },
};

// 启动
document.addEventListener('DOMContentLoaded', () => app.init());