/* Browser-only stand-in for the Tauri bridge (window.agentMeter) with demo data.
 * Used by the live preview server (cargo run -p agentmeter-devserver) and
 * scripts/preview.js (screenshots). Never active inside the real app. */
(function () {
  'use strict';
  if (window.__TAURI_INTERNALS__) return;
  const MIN = 60 * 1000;
  const HOUR = 60 * MIN;
  const DAY = 24 * HOUR;
  const now = Date.now();
  const listeners = {};
  const emit = (ch, data) => (listeners[ch] || []).forEach((cb) => cb(data));
  const bc = typeof BroadcastChannel !== 'undefined' ? new BroadcastChannel('agentmeter-mock') : null;

  // deterministic pseudo-random
  let seed = 7;
  const rnd = () => ((seed = (seed * 16807) % 2147483647) - 1) / 2147483646;

  function history(base, costPerM) {
    const out = [];
    for (let i = 29; i >= 0; i--) {
      const d = new Date(now - i * DAY);
      const k = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
      const weekend = d.getDay() === 0 || d.getDay() === 6;
      const w = Math.round(base * (weekend ? 0.25 : 0.6 + rnd() * 0.8));
      out.push({ day: k, w, cost: (w / 1e6) * costPerM });
    }
    return out;
  }

  function heatmap(scale) {
    const rows = [];
    for (let d = 0; d < 7; d++) {
      const row = [];
      for (let h = 0; h < 24; h++) {
        const work = h >= 10 && h <= 19 ? 1 : h >= 21 || h <= 1 ? 0.45 : 0.05;
        row.push(Math.round(scale * work * (0.4 + rnd())));
      }
      rows.push(row);
    }
    return rows;
  }

  function win(id, label, used, resetsIn, minutes, extra = {}) {
    const resetsAt = resetsIn == null ? null : now + resetsIn;
    const elapsed = resetsAt && minutes ? 1 - resetsIn / (minutes * MIN) : undefined;
    return { id, label, usedPercent: used, resetsAt, source: extra.source || 'api', windowMinutes: minutes, elapsed, ...extra };
  }

  const usage = {
    at: now - 12 * 1000,
    providers: [
      {
        capacity: { weekTokens: 71_000_000, weekCost: 300, costPartial: false, percent: 61, at: now - 60 * 1000, plan: 'Max' },
        id: 'claude', name: 'Claude', enabled: true, plan: 'Max', source: 'api', authExpiresAt: now + 5 * HOUR, detected: true, logFiles: 42, limitsAt: now - 60 * 1000,
        windows: [
          win('5h', '5H', 63, 2 * HOUR + 13 * MIN, 300, { ratePerHour: 21.4, eta: now + 1 * HOUR + 44 * MIN, exhaustBeforeReset: true }),
          win('7d', 'WK', 22, 4 * DAY + 2 * HOUR, 10080, { ratePerHour: 0.4 }),
          win('7d_opus', 'Opus', 12, 4 * DAY + 2 * HOUR, 10080, { minor: true }),
          win('7d_fable', 'Fable', 35, 4 * DAY + 2 * HOUR, 10080, { ratePerHour: 0.6 }),
        ],
        tokens: {
          today: 4_820_000, last5h: 2_310_000, week: 31_400_000, costToday: 38.42, cost5h: 17.9, costWeek: 241.6, cost30d: 902.3, allTime: 31_400_000 * 9, costAll: 6316.1, since: '2026-04-30', unpricedWeek: 0,
          lastEventAt: now - 20 * 1000,
          models: [{ name: 'claude-opus-5-5', w: 21_000_000, cost: 190.2 }, { name: 'claude-sonnet-5-5', w: 9_100_000, cost: 48.1 }, { name: 'claude-haiku-5-5', w: 1_300_000, cost: 3.3 }],
          projects: [{ name: 'customer-onboarding-service-v2', w: 24_780_000, cost: 1126.21 }, { name: 'agentmeter', w: 14_200_000, cost: 112.5 }, { name: 'payments-api', w: 9_800_000, cost: 76.0 }, { name: 'design-system', w: 4_900_000, cost: 33.4 }, { name: 'dotfiles', w: 2_500_000, cost: 19.7 }],
          heatmap: heatmap(420_000),
        },
        history: history(5_200_000, 7.8),
      },
      {
        capacity: { weekTokens: 40_000_000, weekCost: 90, costPartial: true, percent: 29, at: now - 90 * 1000, plan: 'plus' },
        id: 'codex', name: 'Codex', enabled: true, plan: 'plus', source: 'api', authExpiresAt: now + 6 * DAY + 3 * HOUR, detected: true, logFiles: 17, limitsAt: now - 90 * 1000,
        windows: [
          win('5h', '5H', 41, 3 * HOUR + 40 * MIN, 300, { ratePerHour: 9.5 }),
          win('7d', 'WK', 37, 6 * DAY + 5 * HOUR, 10080, { ratePerHour: 1.1 }),
        ],
        tokens: {
          today: 1_930_000, last5h: 1_200_000, week: 9_800_000, costToday: 4.1, cost5h: 2.6, costWeek: 21.9, cost30d: 80.4, allTime: 9_800_000 * 9, costAll: 562.8, since: '2026-04-30', unpricedWeek: 0,
          lastEventAt: now - 40 * MIN,
          models: [{ name: 'gpt-5.3-codex', w: 9_800_000, cost: 21.9 }],
          projects: [{ name: 'payments-api', w: 6_100_000, cost: 13.2 }, { name: 'infra', w: 3_700_000, cost: 8.7 }],
          heatmap: heatmap(150_000),
        },
        history: history(1_700_000, 2.2),
      },
      {
        id: 'gemini', name: 'Gemini', enabled: true, plan: 'Gemini Code Assist', source: 'api', detected: true, logFiles: 6, limitsAt: now - 2 * MIN,
        windows: [
          win('pro', 'Pro', 84, 7 * HOUR + 5 * MIN, 1440, { ratePerHour: 4.2, eta: now + 3 * HOUR + 50 * MIN, exhaustBeforeReset: true, detail: 'gemini-3-pro: 84%' }),
          win('flash', 'Flash', 4, 7 * HOUR + 5 * MIN, 1440, { minor: true }),
        ],
        tokens: {
          today: 620_000, last5h: 410_000, week: 2_900_000, costToday: 1.9, cost5h: 1.2, costWeek: 8.4, cost30d: 31.2, allTime: 2_900_000 * 9, costAll: 218.4, since: '2026-04-30', unpricedWeek: 0,
          lastEventAt: now - 3 * HOUR,
          models: [{ name: 'gemini-3-pro', w: 2_400_000, cost: 7.6 }, { name: 'gemini-3-flash', w: 500_000, cost: 0.8 }],
          projects: [],
          heatmap: heatmap(60_000),
        },
        history: history(480_000, 3.1),
      },
      {
        id: 'grok', name: 'Grok', enabled: true, plan: null, source: 'estimate', detected: true, logFiles: 2, limitsAt: null,
        windows: [win('5h', '5H', 13, null, 300, { source: 'estimate' })],
        tokens: {
          today: 132_000, last5h: 132_000, week: 760_000, costToday: 0.06, cost5h: 0.06, costWeek: 0.4, cost30d: 1.6, allTime: 760_000 * 9, costAll: 11.2, since: '2026-04-30', unpricedWeek: 0,
          lastEventAt: now - 26 * HOUR,
          models: [{ name: 'grok-code-fast-1', w: 760_000, cost: 0.4 }],
          projects: [],
          heatmap: heatmap(12_000),
        },
        history: history(110_000, 0.5),
      },
      {
        id: 'minimax', name: 'MiniMax', enabled: true, plan: 'Plus', source: 'api', detected: true, logFiles: 0, limitsAt: now - 3 * MIN,
        windows: [
          win('5h', '5H', 38, 2 * HOUR + 20 * MIN, 300, { ratePerHour: 7.2 }),
          win('7d', 'WK', 21, 3 * DAY + 9 * HOUR, 10080, { ratePerHour: 0.3 }),
        ],
        tokens: { today: 0, last5h: 0, week: 0, costToday: 0, cost5h: 0, costWeek: 0, cost30d: 0, allTime: 0, costAll: 0, since: null, unpricedWeek: 0, lastEventAt: null, models: [], projects: [], heatmap: heatmap(0) },
        history: history(0, 0),
      },
      {
        id: 'zai', name: 'Z.AI', enabled: true, plan: 'pro', source: 'api', detected: true, logFiles: 0, limitsAt: now - 4 * MIN,
        windows: [
          win('5h', '5H', 57, 1 * HOUR + 35 * MIN, 300, { ratePerHour: 12.1 }),
          win('7d', 'WK', 33, 4 * DAY + 2 * HOUR, 10080, { ratePerHour: 0.6 }),
          win('mcp', 'MCP', 12, 20 * DAY, 43200, { minor: true }),
        ],
        tokens: { today: 0, last5h: 0, week: 0, costToday: 0, cost5h: 0, costWeek: 0, cost30d: 0, allTime: 0, costAll: 0, since: null, unpricedWeek: 0, lastEventAt: null, models: [], projects: [], heatmap: heatmap(0) },
        history: history(0, 0),
      },
      {
        id: 'qwen', name: 'Qwen', enabled: true, plan: null, source: 'none', detected: true, logFiles: 5, limitsAt: null,
        windows: [],
        tokens: {
          today: 910_000, last5h: 540_000, week: 4_300_000, costToday: 1.42, cost5h: 0.88, costWeek: 6.9, cost30d: 21.7, allTime: 4_300_000 * 9, costAll: 151.9, since: '2026-04-30', unpricedWeek: 0,
          lastEventAt: now - 6 * MIN,
          models: [{ name: 'qwen3-coder-plus', w: 3_600_000, cost: 6.1 }, { name: 'qwen3-coder-flash', w: 700_000, cost: 0.8 }],
          projects: [{ name: 'shop-api', w: 4_300_000, cost: 6.9 }],
          heatmap: heatmap(90_000),
        },
        history: history(600_000, 1.0),
      },
      {
        // a prepaid balance (CNY and USD) plus DeepSeek Harness logs
        id: 'deepseek', name: 'DeepSeek', enabled: true, plan: null, source: 'none', detected: true, logFiles: 3, limitsAt: null,
        windows: [],
        balance: {
          at: now - 2 * MIN, available: true,
          infos: [
            { currency: 'CNY', total: 86.4, granted: 10, toppedUp: 76.4 },
            { currency: 'USD', total: 3.5, granted: 0, toppedUp: 3.5 },
          ],
          spend: [
            { currency: 'CNY', period: 'day', amount: 4.82, observedMs: 23 * HOUR },
            { currency: 'CNY', period: 'month', amount: 23.6, observedMs: 12 * DAY },
          ],
        },
        tokens: {
          today: 1_240_000, last5h: 610_000, week: 5_100_000, costToday: 0.42, cost5h: 0.2, costWeek: 1.9, cost30d: 6.3, allTime: 5_100_000 * 9, costAll: 44.1, since: '2026-04-30', unpricedWeek: 0,
          lastEventAt: now - 14 * MIN,
          models: [{ name: 'deepseek-v4.1-flash', w: 4_300_000, cost: 1.2 }, { name: 'deepseek-v4-pro', w: 800_000, cost: 0.7 }],
          projects: [{ name: 'shop-api', w: 5_100_000, cost: 1.9 }],
          heatmap: heatmap(60_000),
        },
        history: history(700_000, 0.3),
      },
    ],
  };

  const display = (o) => Object.assign({ logo: true, name: false, label: true, bar: true, percent: true, reset: true, pace: false, forecast: true, tokens: false, cost: false, system: true, minorWindows: false, gear: true }, o);
  const provider = (o) => Object.assign({ enabled: true, visible: true, hiddenWindows: [], useApi: true, extraPaths: '', budget5h: 0, budgetWeek: 0, command: '' }, o);
  let settings = {
    v: 3, mode: 'floating', docked: true, widgetVisible: true, hotkeyMode: 'PageUp', hotkeyVisible: 'Shift+PageUp', hotkeyDashboard: '',
    valueMode: 'remaining', statsPeriod: 'today', resetFormat: 'relative', currency: 'auto', cadRate: 0,
    taskbar: display({}),
    floating: display({ name: true, pace: true, tokens: true, cost: true, system: false, minorWindows: false }),
    opacity: 0.92, scale: 1,
    theme: { mode: 'dark', preset: 'agentmeter', accent: '', bg: '', fg: '', font: 'system', uiScale: 1 },
    barWidth: 58, stripHeight: 40, cardWidth: 312, cornerRadius: 10, alwaysOnTop: true, lockPosition: false, taskbarOffset: null, floatingPos: null,
    notifications: true, alertThresholds: [80, 95], notifyReset: true, notifyForecast: true, summary: 'off', summaryHour: 18,
    taskNotes: [
      { task: 'Quick edits, renames, boilerplate', model: 'Haiku' },
      { task: 'Everyday features and bug fixes', model: 'Sonnet' },
      { task: 'Big refactors, hard debugging, design', model: 'Opus' },
    ],
    moods: true, planFees: {}, trayGauge: true, trayText: true, serviceStatus: true,
    launchAtLogin: false, autoUpdate: false, pollLogsSec: 15, pollApiSec: 180,
    providers: {
      claude: provider({}),
      codex: provider({}),
      gemini: provider({}),
      grok: provider({ useApi: false, budget5h: 1_000_000 }),
      // newer agents stay out of the README screenshots unless asked for (?agents=…)
      // the app never sends keys to its windows, only their masked form
      minimax: provider({ visible: false, apiKey: '', apiKeyMask: 'mm…demo', region: 'global' }),
      zai: provider({ visible: false, apiKey: '', apiKeyMask: 'za…demo', region: 'global' }),
      qwen: provider({ visible: false, logPath: '' }),
      deepseek: provider({ visible: false, apiKey: '', apiKeyMask: 'sk-…f3a9', balanceAlert: true, balanceAlertBelow: 20, balanceAlertCurrency: '' }),
    },
  };
  // sessions, kinds of token and weekly peaks for the agents that keep logs
  const kind = (tokens, cost) => ({ tokens, cost });
  const session = (id, title, project, model, w, cost, requests, ago, peakContext) => ({ id, title, project, model, w, cost, costPartial: false, requests, last: now - ago, peakContext });
  const weeks = (...peaks) => peaks.map((peak, i) => ({ resetsAt: now + 4 * DAY - (peaks.length - 1 - i) * 7 * DAY, peak, plan: null }));
  const extras = {
    claude: {
      weeks: weeks(64, 97, 71, 100, 58, 22),
      sessions: [session('a', 'Rework the onboarding flow', 'customer-onboarding-service-v2', 'claude-opus-5-5', 14_800_000, 118.4, 402, 20 * 1000, 412_000), session('b', 'Fix flaky payment tests', 'payments-api', 'claude-sonnet-5-5', 6_100_000, 41.7, 188, 9 * HOUR, 164_000), session('c', null, 'dotfiles', 'claude-haiku-5-5', 900_000, 2.1, 36, 2 * DAY, 48_000)],
      spend: { requests: 822, input: kind(410_000, 1.6), output: kind(1_900_000, 38), cacheRead: kind(224_000_000, 82), cacheWrite: kind(15_000_000, 120), long: kind(18_000_000, 131), longRequests: 510, rebuilt: kind(5_200_000, 41.6), rebuilds: 19, rebuiltIdle: kind(1_900_000, 15.2), rebuiltSwitch: kind(600_000, 4.8) },
    },
    codex: {
      weeks: weeks(34, 30, 9, 29),
      sessions: [session('d', 'Add retry to the webhook worker', 'payments-api', 'gpt-5.3-codex', 6_100_000, 13.2, 97, 5 * HOUR, 96_000)],
      spend: { requests: 240, input: kind(4_100_000, 5.1), output: kind(1_100_000, 11), cacheRead: kind(46_000_000, 5.8), cacheWrite: kind(0, 0), long: kind(0, 0), longRequests: 0, rebuilt: kind(0, 0), rebuilds: 0, rebuiltIdle: kind(0, 0), rebuiltSwitch: kind(0, 0) },
    },
  };
  for (const p of usage.providers) {
    const x = extras[p.id];
    if (x) Object.assign(p, { weeks: x.weeks, tokens: { ...p.tokens, sessions: x.sessions, spend: x.spend } });
  }
  const qs = new URLSearchParams(location.search);
  // ?outage=1 shows how a reported outage looks
  if (qs.get('outage')) usage.providers[0].service = { text: 'Claude Code: partial outage', url: 'https://status.claude.com' };
  // the preview page pins each widget frame to one mode
  const pinnedMode = qs.get('mode');
  if (pinnedMode) settings.mode = pinnedMode;
  // screenshots: ?preset=nordic&scheme=light&value=used
  if (qs.get('preset')) settings.theme.preset = qs.get('preset');
  if (qs.get('scheme')) settings.theme.mode = qs.get('scheme');
  if (qs.get('value')) settings.valueMode = qs.get('value');
  if (qs.get('period')) settings.statsPeriod = qs.get('period');
  if (qs.get('agents')) {
    const shown = qs.get('agents').split(',');
    for (const [id, c] of Object.entries(settings.providers)) c.visible = shown.includes(id);
  }

  function merge(base, patch) {
    for (const [k, v] of Object.entries(patch || {})) {
      if (v && typeof v === 'object' && !Array.isArray(v) && base[k] && typeof base[k] === 'object') merge(base[k], v);
      else base[k] = v;
    }
    return base;
  }

  // a found update (?update=available), as the updater reports it
  const NEW_UPDATE = {
    state: 'available', version: '0.2.25', current: '0.2.24', auto: true, at: now,
    notes: '- A window now asks "Update now / Later" when a new version is out\n- Patch notes are under Settings → General → Updates\n- Fixed the widget right-click menu opening behind the widget',
  };
  let update = qs.get('update') === 'available' ? { ...NEW_UPDATE } : { state: 'latest', at: now - 40 * MIN };

  window.agentMeter = {
    init: async () => ({
      window: location.pathname.includes('dashboard') ? 'dashboard' : location.pathname.includes('update') ? 'update' : 'widget',
      settings,
      usage,
      system: { cpu: 3, ram: 45 },
      // ?platform=macos previews the Mac build (no taskbar to dock into)
      platform: qs.get('platform') || 'windows',
      canDock: qs.get('platform') !== 'macos',
      version: '0.2.24',
      page: qs.get('page'),
      taskbarHeight: Number(qs.get('tb')) || 48,
      hotkeyErrors: [],
      dataDir: 'C:\\Users\\me\\AppData\\Roaming\\dev.agentmeter.app',
      update,
      fx: { cad: 1.3912, at: now - 3 * HOUR },
      rates: [
        { provider: 'claude', model: 'Claude Haiku 5.5', input: 0.1, output: 0.5, cacheRead: 0.01 },
        { provider: 'claude', model: 'Claude Sonnet 5.5', input: 2, output: 10, cacheRead: 0.1 },
        { provider: 'claude', model: 'Claude Opus 5.5', input: 4, output: 20, cacheRead: 0.2 },
        { provider: 'claude', model: 'Claude Opus 5.6', input: 4, output: 20, cacheRead: 0.2 },
        { provider: 'claude', model: 'Claude Fable 5.2', input: 8, output: 40, cacheRead: 0.2 },
        { provider: 'codex', model: 'GPT-6 Luna', input: 0.1, output: 0.5, cacheRead: 0.01 },
        { provider: 'codex', model: 'GPT-6.1 Terra', input: 1, output: 5, cacheRead: 0.05 },
        { provider: 'codex', model: 'GPT-6 Sol', input: 2, output: 10, cacheRead: 0.2 },
        { provider: 'codex', model: 'GPT-6.1 Sol', input: 2, output: 10, cacheRead: 0.1 },
        { provider: 'codex', model: 'GPT-6.2 Sol', input: 2, output: 10, cacheRead: 0.1 },
        { provider: 'codex', model: 'GPT-6.2 Astra', input: 8, output: 40, cacheRead: 0.4 },
        { provider: 'codex', model: 'GPT-6.3 Astra', input: 8, output: 40, cacheRead: 0.4 },
        { provider: 'codex', model: 'GPT-6 Astra', input: 10, output: 50, cacheRead: 1 },
      ],
    }),
    setSettings: async (patch) => {
      settings = merge(JSON.parse(JSON.stringify(settings)), patch);
      // like the app: a key typed in is kept out of what the windows see, only its mask stays
      for (const [id, c] of Object.entries(settings.providers)) {
        const sent = ((patch.providers || {})[id] || {}).apiKey;
        if (sent === undefined) continue;
        const k = String(sent).trim();
        c.apiKeyMask = !k ? '' : k.length < 12 ? '••••' : `${k.startsWith('sk-') ? 'sk-' : k.slice(0, 2)}…${k.slice(-4)}`;
        c.apiKey = '';
      }
      emit('settings', settings);
      if (bc) bc.postMessage({ type: 'settings', data: settings });
      return settings;
    },
    updateCheck: () => {
      emit('event', { type: 'update', update: { state: 'checking' } });
      setTimeout(() => emit('event', { type: 'update', update: (update = { ...NEW_UPDATE }) }), 800);
    },
    updateLater: () => {},
    changelog: async () => {
      try {
        return await (await fetch('/CHANGELOG.md')).text();
      } catch (_) {
        return '';
      }
    },
    setupStatus: async () => ({
      claude: { supported: true, cli: true, login: true },
      codex: { supported: true, cli: true, login: true },
      gemini: { supported: true, cli: false, login: false },
      grok: { supported: false },
    }),
    setupConnect: async (agent) => {
      setTimeout(() => emit('event', { type: 'setup', agent, status: { claude: { supported: true, cli: true, login: true }, codex: { supported: true, cli: true, login: true }, gemini: { supported: true, cli: true, login: true }, grok: { supported: false } } }), 1500);
    },
    updateInstall: () => emit('event', { type: 'update', update: (update = { ...NEW_UPDATE, state: 'downloading', progress: 30 }) }),
    refresh: async () => {
      usage.at = Date.now();
      emit('usage', usage);
    },
    openDashboard: (page) => {
      if (window.top !== window) window.top.postMessage({ amOpenDashboard: page || 'overview' }, location.origin);
    },
    closeWindow: () => {},
    minimizeWindow: () => {},
    toggleMaximize: () => {},
    widgetResize: (w, h) => {
      window.__widgetSize = [w, h];
      if (window.top !== window) window.top.postMessage({ amWidgetSize: [w, h], mode: settings.mode }, location.origin);
    },
    widgetMenu: () => {},
    dragStart: () => {},
    dragMove: () => {},
    dragEnd: () => {},
    hotkeysSuspend: (s) => (window.__hk = window.__hk || []).push(s),
    exportCsv: async () => 'C:\\Users\\me\\AppData\\Roaming\\dev.agentmeter.app\\exports\\agentmeter-usage.csv',
    openDataDir: () => {},
    openUrl: () => {},
    memeSound: async () => {},
    receiptCopyPng: async () => {},
    receiptSavePng: async () => 'C:\\Users\\me\\Downloads\\AgentMeter-receipt.png',
    qwenPick: async () => null,
    quit: () => {},
    on: (ch, cb) => {
      (listeners[ch] = listeners[ch] || []).push(cb);
      return () => {};
    },
    __emit: emit,
    /** Preview helper: mutate a provider of the demo snapshot and re-render. */
    __patchProvider: (id, fn) => {
      const p = usage.providers.find((x) => x.id === id);
      if (p) fn(p);
      usage.at = Date.now();
      emit('usage', usage);
    },
  };

  if (bc) {
    bc.onmessage = ({ data: msg }) => {
      if (msg && msg.type === 'settings') {
        settings = msg.data;
        if (pinnedMode) settings.mode = pinnedMode;
  // screenshots: ?preset=nordic&scheme=light&value=used
  if (qs.get('preset')) settings.theme.preset = qs.get('preset');
  if (qs.get('scheme')) settings.theme.mode = qs.get('scheme');
  if (qs.get('value')) settings.valueMode = qs.get('value');
  if (qs.get('period')) settings.statsPeriod = qs.get('period');
  if (qs.get('agents')) {
    const shown = qs.get('agents').split(',');
    for (const [id, c] of Object.entries(settings.providers)) c.visible = shown.includes(id);
  }
        emit('settings', settings);
      }
    };
  }
})();
