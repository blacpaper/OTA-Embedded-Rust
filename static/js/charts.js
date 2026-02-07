/**
 * 图表渲染
 */

const charts = {
    trend: null,
    version: null,

    renderTrend(data) {
        const ctx = document.getElementById('trend-chart').getContext('2d');
        if (this.trend) this.trend.destroy();

        this.trend = new Chart(ctx, {
            type: 'line',
            data: {
                labels: data.map(d => d[0].slice(5)),
                datasets: [{
                    label: '升级次数',
                    data: data.map(d => d[1]),
                    borderColor: 'rgb(59, 130, 246)',
                    backgroundColor: 'rgba(59, 130, 246, 0.1)',
                    tension: 0.3,
                    fill: true
                }]
            },
            options: {
                responsive: true,
                plugins: { legend: { display: false } },
                scales: { y: { beginAtZero: true, ticks: { stepSize: 1 } } }
            }
        });
    },

    renderVersion(data) {
        const ctx = document.getElementById('version-chart').getContext('2d');
        if (this.version) this.version.destroy();

        const colors = ['rgb(59, 130, 246)', 'rgb(16, 185, 129)', 'rgb(245, 158, 11)', 'rgb(239, 68, 68)'];

        this.version = new Chart(ctx, {
            type: 'doughnut',
            data: {
                labels: data.map(d => d[0]),
                datasets: [{
                    data: data.map(d => d[1]),
                    backgroundColor: colors
                }]
            },
            options: {
                responsive: true,
                plugins: { legend: { position: 'right' } }
            }
        });
    },

    updateCompression(stats) {
        document.getElementById('original-size').textContent = formatBytes(stats.original_total);
        document.getElementById('compressed-size').textContent = formatBytes(stats.compressed_total);
        document.getElementById('saved-percent').textContent = stats.saved_percent + '%';
        document.getElementById('compression-bar').style.width = (100 - stats.saved_percent) + '%';
    }
};

function formatBytes(bytes) {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
}