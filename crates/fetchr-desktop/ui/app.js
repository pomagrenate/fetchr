// Fetchr Desktop Dashboard App Logic
document.addEventListener('DOMContentLoaded', () => {
  const modalAdd = document.getElementById('modal-add');
  const btnAddDownload = document.getElementById('btn-add-download');
  const modalClose = document.getElementById('modal-close');
  const btnCancelModal = document.getElementById('btn-cancel-modal');
  const formAddTask = document.getElementById('form-add-task');
  const taskTableBody = document.getElementById('task-table-body');

  const statTotalSpeed = document.getElementById('stat-total-speed');
  const statActiveConn = document.getElementById('stat-active-conn');
  const statActiveJobs = document.getElementById('stat-active-jobs');
  const statDownloadedTotal = document.getElementById('stat-downloaded-total');

  // Modal Listeners
  btnAddDownload.addEventListener('click', () => modalAdd.classList.remove('hidden'));
  modalClose.addEventListener('click', () => modalAdd.classList.add('hidden'));
  btnCancelModal.addEventListener('click', () => modalAdd.classList.add('hidden'));

  // Form Submit listener
  formAddTask.addEventListener('submit', async (e) => {
    e.preventDefault();
    const url = document.getElementById('input-url').value.trim();
    const filename = document.getElementById('input-filename').value.trim();
    const destination = document.getElementById('input-destination').value.trim();
    const connections = parseInt(document.getElementById('input-connections').value, 10);

    if (!url) return;

    let output = filename || null;
    if (destination) {
      const sep = destination.includes('/') ? '/' : '\\';
      const cleanDest = destination.replace(/[/\\]+$/, '');
      if (filename) {
        output = `${cleanDest}${sep}${filename}`;
      } else {
        output = cleanDest;
      }
    }

    try {
      await fetch('/api/tasks', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url, output, connections })
      });
      formAddTask.reset();
      modalAdd.classList.add('hidden');
      fetchTasks();
    } catch (err) {
      console.error('Failed to submit task:', err);
    }
  });

  // Canvas Speed Graph setup
  const canvas = document.getElementById('speedCanvas');
  const ctx = canvas.getContext('2d');
  const speedHistory = new Array(60).fill(0);

  function drawGraph() {
    const width = canvas.width = canvas.parentElement.clientWidth;
    const height = canvas.height = 140;

    ctx.clearRect(0, 0, width, height);

    const maxSpeed = Math.max(...speedHistory, 5);
    const step = width / (speedHistory.length - 1);

    ctx.beginPath();
    ctx.moveTo(0, height);

    for (let i = 0; i < speedHistory.length; i++) {
      const x = i * step;
      const y = height - (speedHistory[i] / maxSpeed) * (height - 20);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }

    ctx.strokeStyle = '#06b6d4';
    ctx.lineWidth = 2;
    ctx.stroke();

    // Gradient fill under line graph
    ctx.lineTo(width, height);
    ctx.lineTo(0, height);
    const gradient = ctx.createLinearGradient(0, 0, 0, height);
    gradient.addColorStop(0, 'rgba(6, 182, 212, 0.25)');
    gradient.addColorStop(1, 'rgba(6, 182, 212, 0.0)');
    ctx.fillStyle = gradient;
    ctx.fill();
  }

  window.addEventListener('resize', drawGraph);
  drawGraph();

  // Polling Tasks from API / Daemon Bridge
  async function fetchTasks() {
    try {
      const res = await fetch('/api/tasks');
      if (!res.ok) return;
      const tasks = await res.json();
      renderTasks(tasks);
    } catch (e) {
      // Mock / Offline simulation mode if API server is initializing
      renderMockTasks();
    }
  }

  function renderTasks(tasks) {
    if (!tasks || tasks.length === 0) {
      taskTableBody.innerHTML = `
        <tr class="empty-row">
          <td colspan="5">No active download tasks. Click <strong>+ New Download</strong> to add a task.</td>
        </tr>`;
      statTotalSpeed.textContent = '0.00 MB/s';
      statActiveJobs.textContent = '0 / 3';
      return;
    }

    let activeCount = 0;
    let totalDownloaded = 0;

    taskTableBody.innerHTML = tasks.map(t => {
      if (t.status === 'Downloading') activeCount++;
      totalDownloaded += t.downloaded_bytes || 0;

      const totalMb = t.total_bytes ? (t.total_bytes / (1024 * 1024)).toFixed(2) + ' MB' : 'Unknown';
      const dlMb = ((t.downloaded_bytes || 0) / (1024 * 1024)).toFixed(2);
      const pct = t.total_bytes ? Math.min(100, Math.round(((t.downloaded_bytes || 0) / t.total_bytes) * 100)) : 0;
      const badgeClass = `badge-${t.status.toLowerCase()}`;

      return `
        <tr>
          <td><span class="badge ${badgeClass}">${t.status}</span></td>
          <td>
            <strong>${t.target_path || 'file.bin'}</strong><br>
            <small style="color: var(--text-muted); font-size: 11px;">${t.url}</small>
          </td>
          <td>
            <div>${pct}% downloaded</div>
            <div class="progress-bar-wrap">
              <div class="progress-bar-fill" style="width: ${pct}%"></div>
            </div>
          </td>
          <td>${dlMb} MB / ${totalMb}</td>
          <td>
            <button class="btn btn-secondary" onclick="pauseTask('${t.id}')">Pause</button>
          </td>
        </tr>
      `;
    }).join('');

    statActiveJobs.textContent = `${activeCount} / 3`;
    statDownloadedTotal.textContent = `${(totalDownloaded / (1024 * 1024)).toFixed(2)} MB`;
  }

  function renderMockTasks() {
    renderTasks([
      {
        id: 'demo-1',
        url: 'https://releases.ubuntu.com/22.04.4/ubuntu-22.04.4-live-server-amd64.iso',
        target_path: 'ubuntu-22.04.4-live-server-amd64.iso',
        total_bytes: 2000000000,
        downloaded_bytes: 1450000000,
        status: 'Downloading'
      }
    ]);

    // Push simulated speed point to graph
    const simSpeed = Math.floor(Math.random() * 8) + 12;
    speedHistory.shift();
    speedHistory.push(simSpeed);
    statTotalSpeed.textContent = `${simSpeed.toFixed(2)} MB/s`;
    statActiveConn.textContent = '8';
    drawGraph();
  }

  setInterval(fetchTasks, 1000);
  fetchTasks();
});
