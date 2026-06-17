/**
 * DRM3 Model Catalog Viewer
 * Static viewer for the canonical model catalog
 * Data source: ../catalogs/*.json (trusted internal files only)
 */

const CATALOG_PATHS = [
  '../catalogs/mor-gateway.json',
  '../catalogs/mor-consumer-node.json'
];

let allModels = [];
let currentFilter = 'all';

// Safe text escaping for display
function escapeText(str) {
  if (!str) return '';
  const div = document.createElement('div');
  div.textContent = str;
  return div.textContent;
}

// Create element with safe text content
function createTextElement(tag, text, className) {
  const el = document.createElement(tag);
  el.textContent = text;
  if (className) el.className = className;
  return el;
}

async function loadCatalogs() {
  const grid = document.getElementById('grid');
  const stats = document.getElementById('stats');
  const loadError = document.getElementById('loadError');

  try {
    const catalogs = await Promise.all(
      CATALOG_PATHS.map(async path => {
        try {
          const res = await fetch(path);
          if (!res.ok) return null;
          return await res.json();
        } catch {
          return null;
        }
      })
    );

    allModels = catalogs
      .filter(Boolean)
      .flatMap(c => c.models.map(m => ({ ...m, provider: c.provider })));

    if (allModels.length === 0) {
      loadError.textContent = 'No catalog files found. Run from model-catalog/viewer/ directory.';
      loadError.classList.remove('hidden');
      return;
    }

    renderStats();
    renderGrid();
    setupFilters();
  } catch (e) {
    loadError.textContent = 'Error loading catalogs: ' + e.message;
    loadError.classList.remove('hidden');
  }
}

function renderStats() {
  const statsEl = document.getElementById('stats');
  statsEl.replaceChildren(); // Clear safely

  const healthy = allModels.filter(m => m.status === 'healthy').length;
  const degraded = allModels.filter(m => m.status === 'degraded').length;
  const broken = allModels.filter(m => m.status === 'broken').length;
  const totalLanes = allModels.reduce((sum, m) => sum + (m.lanes || 0), 0);

  const statData = [
    { value: allModels.length, label: 'Total Models', cls: '' },
    { value: healthy, label: 'Healthy', cls: 'healthy' },
    { value: degraded, label: 'Degraded', cls: 'degraded' },
    { value: broken, label: 'Broken', cls: 'broken' },
    { value: totalLanes, label: 'Total Lanes', cls: '' }
  ];

  statData.forEach(s => {
    const stat = document.createElement('div');
    stat.className = 'stat';

    const value = document.createElement('div');
    value.className = 'stat-value' + (s.cls ? ' ' + s.cls : '');
    value.textContent = s.value;

    const label = document.createElement('div');
    label.className = 'stat-label';
    label.textContent = s.label;

    stat.appendChild(value);
    stat.appendChild(label);
    statsEl.appendChild(stat);
  });
}

function createModelCard(m) {
  const card = document.createElement('div');
  card.className = 'card ' + m.status;

  // Header
  const header = document.createElement('div');
  header.className = 'card-header';

  const nameWrapper = document.createElement('div');
  nameWrapper.appendChild(createTextElement('div', m.displayName, 'model-name'));
  nameWrapper.appendChild(createTextElement('div', m.id, 'model-id'));

  const badge = createTextElement('span', m.status, 'status-badge ' + m.status);

  header.appendChild(nameWrapper);
  header.appendChild(badge);
  card.appendChild(header);

  // Note
  if (m.note) {
    card.appendChild(createTextElement('div', m.note, 'note'));
  }

  // Meta
  const meta = document.createElement('div');
  meta.className = 'meta';

  if (m.lanes !== undefined) {
    meta.appendChild(createTextElement('span', 'Lanes: ' + m.lanes, 'meta-item'));
  }
  if (m.contextWindow) {
    meta.appendChild(createTextElement('span', 'Context: ' + (m.contextWindow/1000).toFixed(0) + 'K', 'meta-item'));
  }
  if (m.maxOutput) {
    meta.appendChild(createTextElement('span', 'Max Out: ' + m.maxOutput, 'meta-item'));
  }
  if (m.speedTier) {
    meta.appendChild(createTextElement('span', m.speedTier, 'meta-item'));
  }

  if (meta.children.length > 0) {
    card.appendChild(meta);
  }

  // Capabilities
  if (m.capabilities && m.capabilities.length > 0) {
    const caps = document.createElement('div');
    caps.className = 'capabilities';
    m.capabilities.forEach(c => {
      caps.appendChild(createTextElement('span', c, 'cap'));
    });
    card.appendChild(caps);
  }

  // Test Results
  if (m.testResults) {
    const results = document.createElement('div');
    results.className = 'test-results';

    const label = createTextElement('span', 'Last test: ', 'label');
    results.appendChild(label);

    const rateClass = m.testResults.successRate >= 90 ? 'high' :
                      m.testResults.successRate >= 50 ? 'medium' : 'low';
    const rate = createTextElement('span',
      m.testResults.successRate + '% success (' + m.testResults.successes + '/' + m.testResults.requests + ')',
      'success-rate ' + rateClass
    );
    results.appendChild(rate);

    if (m.testResults.avgLatencyMs) {
      results.appendChild(document.createTextNode(' / ' + m.testResults.avgLatencyMs + 'ms avg'));
    }

    card.appendChild(results);
  }

  return card;
}

function renderGrid() {
  const grid = document.getElementById('grid');
  grid.replaceChildren(); // Clear safely

  const filtered = currentFilter === 'all'
    ? allModels
    : allModels.filter(m => m.status === currentFilter);

  const sorted = [...filtered].sort((a, b) => {
    const order = { healthy: 0, degraded: 1, broken: 2, unknown: 3 };
    return (order[a.status] || 3) - (order[b.status] || 3);
  });

  sorted.forEach(m => {
    grid.appendChild(createModelCard(m));
  });
}

function setupFilters() {
  document.querySelectorAll('.filter-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('.filter-btn').forEach(b => b.classList.remove('active'));
      btn.classList.add('active');
      currentFilter = btn.dataset.filter;
      renderGrid();
    });
  });
}

loadCatalogs();
