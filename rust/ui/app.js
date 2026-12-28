'use strict'
const $ = (s) => document.querySelector(s),
  $$ = (s) => [...document.querySelectorAll(s)]
const esc = (v) =>
  String(v ?? '').replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
  )
const paths = {
  home: 'M3 10 12 3l9 7v10a1 1 0 0 1-1 1h-5v-8H9v8H4a1 1 0 0 1-1-1Z',
  servers:
    'M5 3h14q2 0 2 2v3q0 2-2 2H5q-2 0-2-2V5q0-2 2-2Zm0 11h14q2 0 2 2v3q0 2-2 2H5q-2 0-2-2v-3q0-2 2-2ZM7 6.5h1M7 17.5h1',
  apps: 'M4 3h5q1 0 1 1v5q0 1-1 1H4q-1 0-1-1V4q0-1 1-1Zm11 0h5q1 0 1 1v5q0 1-1 1h-5q-1 0-1-1V4q0-1 1-1ZM4 14h5q1 0 1 1v5q0 1-1 1H4q-1 0-1-1v-5q0-1 1-1Zm11 0h5q1 0 1 1v5q0 1-1 1h-5q-1 0-1-1v-5q0-1 1-1Z',
  logs: 'M6 3h12q2 0 2 2v14q0 2-2 2H6q-2 0-2-2V5q0-2 2-2Zm2 5h8m-8 4h8m-8 4h5',
  settings:
    'M9.6 3 10 2h4l.6 2.4 2.3 1.3 2.4-.7 2 3.5-1.8 1.8v3.4l1.8 1.8-2 3.5-2.4-.7-2.3 1.3L14 22h-4l-.6-2.4-2.3-1.3-2.4.7-2-3.5 1.8-1.8v-3.4L2.7 8.5l2-3.5 2.4.7 2.3-1.3ZM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0',
  power: 'M12 2.7v9.2M6.45 5.85a8.6 8.6 0 1 0 11.1 0',
  clock: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',
  sync: 'M3 11a9 9 0 0 1 15-6l2 2M20 3v5h-5m6 5a9 9 0 0 1-15 6l-2-2m0 4v-5h5',
  route:
    'M4 5h6m4 0h6M4 12h2m4 0h10M4 19h10m4 0h2M14 5a2 2 0 1 1-4 0 2 2 0 1 1 4 0m-4 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0m8 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  chevron: 'M9 5l7 7-7 7',
  expand: 'M6 9l6 6 6-6',
  down: 'M12 4v16m-6-6 6 6 6-6',
  up: 'M12 20V4m-6 6 6-6 6 6',
  ping: 'M3 13h4l3-9 4 16 3-10 2 3h3',
  globe:
    'M21.5 12a9.5 9.5 0 1 1-19 0 9.5 9.5 0 1 1 19 0M3 12h18M12 2.5c-5.3 5.2-5.3 13.8 0 19 5.3-5.2 5.3-13.8 0-19',
  auto: 'M14 2 4 14h7l-1 8 10-12h-7z',
  check: 'm4 12 5 5L20 6',
  add: 'M12 5v14M5 12h14',
  hide: 'M5 5l14 14M19 5 5 19',
  minimize: 'M4 12h16',
  maximize: 'M5 5h14v14H5Z',
  search: 'M18 10.5A7.5 7.5 0 1 1 3 10.5a7.5 7.5 0 1 1 15 0Zm-2 5.5 5 5',
  link: 'M10 14a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-2 2m3 4a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7l2-2',
  warn: 'M12 8v5m0 3v.3M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0',
  trash: 'M3 6h18M9 6V3h6v3m-9 0 1 15h10l1-15M10 10v7m4-7v7',
  save: 'M12 2v13m-5-5 5 5 5-5M4 15v5h16v-5',
  window: 'M3 5h18v14H3ZM3 9h18',
  core: 'M5 5h14v14H5ZM9 9h6v6H9ZM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3',
}
function ico(key, size = 17, cls = '') {
  return `<svg class="${cls}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[key]}"/></svg>`
}
const modes = {
  perApp: 'По приложениям',
  bypassBlocked: 'Только заблокированные сайты',
  selective: 'Выбранные ресурсы',
  bypassRu: 'Всё, кроме России',
  global: 'Весь трафик',
}
const splits = {
  onlySelected: 'Только выбранные',
  allExceptSelected: 'Кроме выбранных',
  allThroughVpn: 'Все приложения',
}
const resources = {
  youtube: 'YouTube',
  google: 'Google',
  instagram: 'Instagram',
  facebook: 'Facebook',
  twitter: 'X',
  tiktok: 'TikTok',
  telegram: 'Telegram',
  discord: 'Discord',
  openai: 'ChatGPT',
  netflix: 'Netflix',
  spotify: 'Spotify',
  twitch: 'Twitch',
  reddit: 'Reddit',
  github: 'GitHub',
  microsoft: 'Microsoft',
  apple: 'Apple',
  steam: 'Steam',
  'category-games': 'Игры',
}
const pages = {
  home: 'Главная',
  servers: 'Серверы',
  apps: 'Приложения',
  settings: 'Настройки',
  logs: 'Журнал',
}
const nav = (k) => `<button class="nav" data-page="${k}">${ico(k)}${pages[k]}</button>`
$('#nav').innerHTML = ['home', 'servers', 'apps', 'logs'].map(nav).join('')
$('#bottom').innerHTML = nav('settings')
$('#system').innerHTML = ['minimize', 'maximize', 'hide']
  .map(
    (k, i) =>
      `<button data-win="${k}" title="${['Свернуть', 'Развернуть', 'Скрыть в трей'][i]}">${ico(k, 15)}</button>`,
  )
  .join('')
let loadRetry,
  seq = 0,
  pending = new Map(),
  toastTimeout,
  busy = false,
  polling = false,
  dirty = false,
  delayRun = 0
let page = 'home',
  profile,
  st = {},
  chart = 'traffic',
  draft,
  apps = [],
  appFilter = 'all',
  section = 'general',
  logs = [],
  sortDelay = false,
  filter = '',
  lastRevision,
  delays = {},
  checking = false
const native = (cmd, obj = {}) => window.ipc.postMessage(JSON.stringify({ cmd, ...obj }))
function rpc(cmd, obj = {}) {
  return new Promise((ok, no) => {
    const id = ++seq
    const timeout = setTimeout(
      () => {
        pending.delete(id)
        no(Error('Истекло время ожидания. Проверьте журнал.'))
      },
      cmd === 'core' ? 1200000 : ['refresh', 'legacy'].includes(cmd) ? 320000 : 150000,
    )
    pending.set(id, { ok, no, timeout })
    native(cmd, { ...obj, id })
  })
}
window.reply = (v) => {
  const x = pending.get(v.id)
  if (!x) return
  clearTimeout(x.timeout)
  pending.delete(v.id)
  v.error ? x.no(Error(v.error)) : x.ok(v.result)
}
function toast(text, err = false, wait = false) {
  clearTimeout(toastTimeout)
  const box = $('#toast')
  box.className = 'on' + (err ? ' bad' : '')
  box.innerHTML =
    ico(err ? 'warn' : wait ? 'sync' : 'check', 17, wait ? 'spin' : '') + `<span>${esc(text)}</span>`
  if (!wait) toastTimeout = setTimeout(() => (box.className = ''), err ? 6500 : 3000)
}
const main = $('#main'),
  dialog = $('#dialog')
const btn = (a, t, i = '', cls = 'btn') =>
  `<button class="${cls}" data-act="${a}">${i ? ico(i) : ''}${t}</button>`
const iconBtn = (a, k, title) =>
  `<button class="icon" data-act="${a}" title="${title}" aria-label="${title}">${ico(k, 18)}</button>`
const title = (t, tools = '') =>
  `<div class="page-title"><h1>${t}</h1><div class="actions">${tools}</div></div>`
const select = (key, values, val, extra = '') =>
  `<label class="select"><select data-key="${key}" ${extra}>${Object.entries(values)
    .map(([v, n]) => `<option value="${v}" ${v === val ? 'selected' : ''}>${esc(n)}</option>`)
    .join('')}</select>${ico('expand', 16)}</label>`
const search = (hint) =>
  `<label class="input-icon">${ico('search', 18)}<input id="filter" type="search" placeholder="${hint}" value="${esc(filter)}" autocomplete="off"></label>`
const seg = (obj, k, attr) =>
  `<div class="segment">${Object.entries(obj)
    .map(([id, t]) => `<button data-${attr}="${id}" class="${id === k ? 'active' : ''}">${t}</button>`)
    .join('')}</div>`
const date = (t) =>
  t
    ? new Date(t * 1000).toLocaleString('ru-RU', {
        day: 'numeric',
        month: 'short',
        hour: '2-digit',
        minute: '2-digit',
      })
    : 'Ещё не обновлялась'
function bytes(n, rate = false) {
  let i = 0
  n = n || 0
  while (n >= 1024 && i < 4) {
    i++
    n /= 1024
  }
  return `${n.toLocaleString('ru-RU', { maximumFractionDigits: n >= 100 || !i ? 0 : 1 })} <span>${['Б', 'КБ', 'МБ', 'ГБ', 'ТБ'][i]}${rate ? '/с' : ''}</span>`
}
const duration = (n) =>
  [Math.floor(n / 3600), Math.floor(n / 60) % 60, n % 60].map((i) => String(i).padStart(2, '0')).join(':')
const ping = (v) => (v == null ? '—' : `${v} <span>мс</span>`)
const clean = (n) => n.replace(/[\u{1F1E6}-\u{1F1FF}]/gu, '').trim() || n
function flag(n) {
  const name = n?.name || ''
  const f = name.match(/([\u{1F1E6}-\u{1F1FF}])([\u{1F1E6}-\u{1F1FF}])/u)
  let code = f ? [...f[0]].map((c) => String.fromCharCode(c.codePointAt(0) - 127397)).join('') : ''
  const names = {
    NL: /амстердам|нидерланд|netherland|amsterdam/i,
    DE: /германи|франкфурт|frankfurt|germany|berlin/i,
    FI: /финлянд|хельсинки|helsinki|finland/i,
    FR: /франци|париж|paris|france/i,
    US: /сша|united states|new york|usa\b/i,
    GB: /лондон|london|британи|england/i,
    PL: /варшав|польша|warsaw|poland/i,
    SE: /швеци|sweden|стокгольм|stockholm/i,
    RU: /москв|росси|moscow|russia/i,
    JP: /япони|токио|tokyo|japan/i,
    EE: /эстони|estonia|tallinn/i,
    IT: /италия|italy|milan/i,
    AT: /австрия|austria|vienna/i,
  }
  if (!code)
    code = Object.keys(names).find(
      (c) => names[c].test(name) || new RegExp('(^|[^a-z])' + c + '([^a-z]|$)', 'i').test(name),
    )
  const h = (a, b, c) => `linear-gradient(${a} 33%,${b} 33% 66%,${c} 66%)`
  const cross = (a, b) =>
    `linear-gradient(90deg,transparent 29%,${a} 29% 42%,transparent 42%),linear-gradient(transparent 40%,${a} 40% 60%,transparent 60%),${b}`
  const bg = {
    NL: h('#dd434b', '#fff', '#325bb2'),
    DE: h('#141414', '#ed3839', '#ffcf42'),
    RU: h('#fff', '#315dd8', '#e34341'),
    EE: h('#5796df', '#111', '#fff'),
    AT: h('#df303b', '#fff', '#df303b'),
    FI: cross('#244e9f', 'white'),
    SE: cross('#ffd34b', '#1268a7'),
    PL: 'linear-gradient(white 50%,#ed3558 50%)',
    FR: 'linear-gradient(90deg,#2949a8 33%,white 33% 66%,#e34545 66%)',
    IT: 'linear-gradient(90deg,#1d9a69 33%,white 33% 66%,#e34545 66%)',
    JP: 'radial-gradient(circle,#cd2747 33%,white 34%)',
    US: 'linear-gradient(#27417e,#27417e) no-repeat left top / 46% 54%,repeating-linear-gradient(#d94c53 0 1.55px,white 1.55px 3.1px)',
    GB: 'linear-gradient(90deg,transparent 44%,#ec3346 44% 56%,transparent 56%),linear-gradient(transparent 42%,#ec3346 42% 58%,transparent 58%),linear-gradient(35deg,transparent 43%,white 43% 56%,transparent 56%),linear-gradient(-35deg,transparent 43%,white 43% 56%,transparent 56%),#294581',
  }
  return bg[code]
    ? `<i class="flag" style="background:${bg[code]}"></i>`
    : `<span class="flag auto">${ico(n ? (n.tag === 'auto' ? 'auto' : 'globe') : 'add', 19)}</span>`
}
const selected = () =>
  profile.nodes.find((n) => n.tag === profile.settings.selectedNode) ||
  (profile.nodes.length ? { name: 'Автовыбор', tag: 'auto' } : null)
const routeName = () =>
  st.proxyOnly
    ? '127.0.0.1:' + profile.settings.localProxyPort
    : profile.settings.mode === 'perApp'
      ? splits[profile.settings.appSplit] + ' · ' + profile.settings.selectedApps.length
      : modes[profile.settings.mode]
function home() {
  return (
    title(
      'Главная',
      profile.settings.subscriptionUrl
        ? `<button class="ghost" id="sync" data-act="refresh" title="${date(profile.updated)}">${ico('sync', 16)}Обновить подписку</button>`
        : '',
    ) +
    `<div id="alert" class="notice" hidden></div>
 <section class="hero card off" id="hero">
 <canvas id="waves"></canvas>
 <div class="status">
 <div class="heading" style="gap:15px"><i class="dot"></i><h2 id="stateLabel"></h2></div>
 <div id="duration" class="row"></div>
 <button id="current" data-act="choose"></button>
 </div>
 <button id="power" data-act="toggle">${ico('power', 56)}</button>
 </section>
 <button class="card route" data-page="${st.proxyOnly ? 'settings' : 'apps'}"><span class="square">${ico('route', 20)}</span><b>${st.proxyOnly ? 'Локальный прокси' : 'Маршрутизация'}</b><span class="value">${esc(routeName())}</span>${ico('chevron', 17, 'muted')}</button>
 <section class="card analytics"><div class="line"><h2>Статистика</h2>${seg({ traffic: 'Трафик', ping: 'Пинг', session: 'Сессия' }, chart, 'chart')}</div>
 <div class="metrics" id="metrics"></div>
 <div class="chart" id="chart"></div></section>`
  )
}
function drawWaves() {
  const canvas = $('#waves')
  if (!canvas || !canvas.offsetWidth) return
  const dpr = window.devicePixelRatio || 1,
    w = (canvas.width = canvas.offsetWidth * dpr),
    h = (canvas.height = canvas.offsetHeight * dpr)
  const ctx = canvas.getContext('2d')
  ctx.scale(w / 800, h / 224)
  for (let i = 0; i < 55; i++) {
    const a = i / 54
    ctx.beginPath()
    ctx.moveTo(-20, 156 + a * 160)
    ctx.bezierCurveTo(180, 120 + a * 185, 228, 2 + a * 315, 408, 80 + a * 125)
    ctx.bezierCurveTo(500, 120 + a * 65, 552, 232 - a * 198, 662, 147 - a * 77)
    ctx.bezierCurveTo(731, 98 - a * 60, 755, -48 + a * 304, 849, 4 + a * 225)
    ctx.strokeStyle = `rgba(${st.running ? '113,241,192' : '117,211,197'},${(st.running ? 0.21 : 0.145) * (0.55 + 0.45 * Math.sin(Math.PI * a))})`
    ctx.lineWidth = 0.85
    ctx.stroke()
  }
}
function updateHome() {
  if (page !== 'home' || !$('#hero')) return
  const n = selected(),
    data = st.stats || {},
    on = st.running,
    label = st.retry
      ? 'Повтор запуска'
      : on
        ? st.proxyOnly
          ? 'Прокси включён'
          : 'Подключено'
        : 'Отключено'
  const change = $('#hero').classList.contains('off') === on
  $('#hero').classList.toggle('off', !on)
  $('#stateLabel').textContent = label
  $('#duration').innerHTML = on
    ? ico('clock', 16) + duration(data.seconds || 0) + (st.proxyOnly ? ' · Локальный прокси' : '')
    : !n
      ? 'Добавьте сервер для подключения'
      : st.retry
        ? 'Ожидание запуска ядра'
        : st.proxyOnly
          ? 'Режим локального прокси'
          : 'VPN не подключён'
  const power = $('#power')
  power.title = on || st.retry ? 'Отключить' : n ? 'Подключить' : 'Добавить подписку'
  power.setAttribute('aria-label', power.title)
  power.disabled = busy
  $('#current').innerHTML =
    flag(n) +
    `<span class="ellipsis"><strong>${n ? esc(clean(n.name)) : 'Добавить подписку'}</strong>${n ? `<small>${n.tag === 'auto' ? 'Быстрейший сервер' : esc(n.type.toUpperCase())}</small>` : ''}</span>${ico('chevron', 16)}`
  const message =
    st.error ||
    (st.proxyOnly
      ? 'Только локальный прокси. Настройте в приложениях адрес 127.0.0.1:' +
        profile.settings.localProxyPort +
        '. Для системного VPN установите VpnUs.'
      : !st.canTun
        ? 'Для системного VPN закройте клиент через трей и запустите VpnUs-Setup. Для локального прокси используйте Proxy.cmd.'
        : on && st.missing?.length
          ? 'Недоступны правила: ' + st.missing.join(', ')
          : '')
  $('#alert').classList.toggle('info', !st.error && (st.proxyOnly || !st.canTun))
  $('#alert').hidden = !message
  $('#alert').textContent = message
  if (change) drawWaves()
  updateChart()
}
function updateChart() {
  const tag = profile.settings.selectedNode
  const d = st.running ? st.stats || {} : delays[tag] > 0 ? { ping: delays[tag] } : {},
    t = chart === 'traffic',
    pts = t ? d.traffic || [] : d.delays || []
  const metric = (i, label, val, c) =>
    `<div class="metric"><label>${ico(i, 15, c)}${label}</label><b>${val}</b></div>`
  $('#chart').classList.toggle('details', chart === 'session')
  if (chart === 'session') {
    const rows = d.traffic || []
    const high = (i) => bytes(Math.max(0, ...rows.map((v) => v[i])), true)
    $('#metrics').innerHTML =
      metric('down', 'Загружено', bytes(d.download), 'ok') +
      metric('up', 'Отправлено', bytes(d.upload), 'blue') +
      metric('route', 'Соединений', d.active || 0, 'muted')
    $('#chart').innerHTML =
      '<div class="line"><span>Пик загрузки за 90 с</span><b>' +
      high(0) +
      '</b></div><div class="line"><span>Пик отдачи за 90 с</span><b>' +
      high(1) +
      '</b></div>'
    return
  }
  $('#metrics').innerHTML = t
    ? metric('down', 'Загрузка', bytes(d.rx, true), 'ok') +
      metric('up', 'Отдача', bytes(d.tx, true), 'blue') +
      metric('ping', 'Пинг', ping(d.ping), 'muted')
    : metric('ping', 'Сейчас', ping(d.ping), 'ok') +
      metric('clock', 'Средний', ping(d.avg), 'blue') +
      metric('warn', 'Потери', d.loss == null ? '—' : d.loss + ' <span>%</span>', 'muted')
  if (!st.running && !t) {
    const manual = profile.nodes.length && tag !== 'auto'
    const message = manual
      ? delays[tag] === null
        ? 'Нет ответа'
        : delays[tag] === -1
          ? 'Проверяю…'
          : 'Проверка сервера без VPN'
      : 'Выберите сервер или подключите VPN'
    $('#chart').innerHTML =
      '<div class="line muted" style="height:100%">' +
      message +
      (manual ? btn('offline', 'Проверить', 'ping') : btn('choose', 'Серверы', 'servers')) +
      '</div>'
    return
  }
  const N = t ? 90 : 30,
    max = Math.max(1, ...pts.flat().filter(Number.isFinite)) * 1.13
  const x = (i) => (1000 * (N - pts.length + i)) / (N - 1)
  const svgLine = (k, color) => {
    let path = '',
      fill = '',
      segment = '',
      start = 0,
      end = 0
    function flush() {
      if (!segment) return
      path += segment
      fill += segment + `L${end} 100 H${start}Z`
      segment = ''
    }
    pts.forEach((v, i) => {
      const number = t ? v[k] : v
      if (number == null) {
        flush()
        return
      }
      const xx = x(i),
        yy = 98 - (number / max) * 96
      if (!segment) {
        segment = `M${xx} ${yy}l.1 0`
        start = xx
      } else segment += `L${xx} ${yy}`
      end = xx
    })
    flush()
    return `<defs><linearGradient id="g${k}" x2="0" y2="1"><stop stop-color="${color}" stop-opacity=".24"/><stop offset="1" stop-color="${color}" stop-opacity=".01"/></linearGradient></defs><path d="${fill}" fill="url(#g${k})"/><path d="${path}" fill="none" stroke="${color}" stroke-width="1.85" vector-effect="non-scaling-stroke" stroke-linejoin="round" stroke-linecap="round"/>`
  }
  $('#chart').innerHTML =
    `<svg viewBox="0 0 1000 100" preserveAspectRatio="none" aria-label="График"><path d="M0 1H1000M0 34H1000M0 67H1000" stroke="#313741" stroke-dasharray="3 5" vector-effect="non-scaling-stroke"/><path d="M0 99H1000" stroke="#333b44" vector-effect="non-scaling-stroke"/>${svgLine(0, '#72e8be')}${t ? svgLine(1, '#89aaff') : ''}</svg>
 <div class="axis">${(t ? ['90 с', '60 с', '30 с', 'Сейчас'] : ['30 проверок', '20', '10', 'Сейчас']).map((x) => `<span>${x}</span>`).join('')}</div>`
}
function servers() {
  const has = profile.nodes.length > 0
  return (
    title(
      'Серверы',
      has
        ? btn('subscribe', 'Подписка', 'link') +
            btn('allPing', checking ? 'Проверяю…' : 'Проверить все', 'ping', 'primary')
        : '',
    ) +
    (has
      ? `<div class="toolbar">${search('Поиск по названию или адресу')}${seg({ name: 'По имени', time: 'По пингу' }, sortDelay ? 'time' : 'name', 'sort')}</div>
 <div class="line small"><span id="serverCount"></span><span>${st.running ? 'Задержка через туннель' : 'Проверка без VPN · TCP / ICMP'}</span></div>
 <div class="list card" id="list"></div>`
      : `<div class="card empty stack"><span class="square">${ico('globe', 30)}</span><h2>Добавьте первый сервер</h2><p class="muted">Укажите ссылку на подписку, вставьте список серверов или импортируйте настройки VpnUs 1.x.</p><div class="actions">${btn('subscribe', 'Добавить подписку', 'add', 'primary')}${btn('legacy', 'Импорт из 1.x', 'save')}</div></div>`)
  )
}
function renderServers() {
  if (!$('#list') || page !== 'servers') return
  const q = filter.toLowerCase(),
    items = profile.nodes.filter((n) => [n.name, n.server, n.type].join(' ').toLowerCase().includes(q))
  const delay = (n) => delays[n.tag] ?? Infinity
  items.sort((a, b) => (sortDelay ? delay(a) - delay(b) : a.name.localeCompare(b.name, 'ru')))
  $('#serverCount').textContent = `Серверы · ${items.length} из ${profile.nodes.length}`
  if (!q) items.unshift({ tag: 'auto', name: 'Автовыбор' })
  $('#list').innerHTML =
    items
      .map((n) => {
        const auto = n.tag === 'auto',
          d = delays[n.tag]
        return `<div class="server ${n.tag === profile.settings.selectedNode ? 'selected' : ''}" data-server="${esc(n.tag)}" tabindex="0" role="button">${flag(n)}<div class="server-info"><b class="server-name">${esc(clean(n.name))}</b><small class="ellipsis">${auto ? 'Самый быстрый доступный сервер' : esc(n.server) + ':' + n.serverPort}</small></div>
    ${auto ? '' : `<span class="badge">${esc(n.type)}</span><button class="ping" data-ping="${esc(n.tag)}" title="Проверить задержку">${d === undefined ? ico('ping') : d === null ? 'Таймаут' : d === -1 ? ico('sync', 15, 'spin') : `<span class="${d < 140 ? 'ok' : 'muted'}">${d} мс</span>`}</button>`}
    <span class="radio"></span></div>`
      })
      .join('') || '<div class="empty muted">Серверов с таким названием нет</div>'
}
async function runTests(tags) {
  if (checking) return
  checking = true
  const id = ++delayRun
  const button = $('[data-act=allPing]')
  if (button) {
    button.disabled = true
    button.textContent = 'Проверяю…'
  }
  const worker = async () => {
    while (tags.length && delayRun === id) {
      const tag = tags.shift()
      delays[tag] = -1
      renderServers()
      try {
        const ms = await rpc('ping', { tag })
        if (id === delayRun) delays[tag] = ms
      } catch (e) {
        if (id === delayRun) delays[tag] = null
      }
      renderServers()
    }
  }
  try {
    await Promise.all(Array.from({ length: Math.min(tags.length, 5) }, worker))
  } finally {
    if (delayRun === id) {
      checking = false
      if (page === 'servers') render(true)
    }
  }
}
const keys = () => new Map(draft.selectedApps.map((a) => [a.path.toLowerCase(), a]))
function applications() {
  const app = draft.mode === 'perApp',
    resourcesMode = draft.mode === 'selective'
  if (st.proxyOnly)
    return (
      title('Приложения') +
      '<section class="card block stack"><h2>Работает режим локального прокси</h2><p class="muted">Укажите в нужном приложении HTTP или SOCKS5 по адресу 127.0.0.1:' +
      profile.settings.localProxyPort +
      '. Для выбора программ на уровне Windows запустите Install.cmd и откройте VpnUs Rust из меню «Пуск».</p></section>'
    )
  return (
    title('Приложения', app ? btn('pick', 'Добавить .exe', 'add') : '') +
    `<div class="card list"><div class="setting"><div class="copy"><b>${st.proxyOnly ? 'Локальный прокси' : 'Маршрутизация'}</b><small>Какой трафик идёт через VPN</small></div>${select('mode', modes, draft.mode)}</div>
 ${app ? `<div class="setting"><b>Через VPN</b>${seg(splits, draft.appSplit, 'split')}</div>` : ''}</div>` +
    (app && draft.appSplit !== 'allThroughVpn'
      ? `<div class="toolbar">${search('Найти приложение')}${seg({ all: 'Все', running: 'Запущены', chosen: 'Выбраны' }, appFilter, 'scope')}</div>
 <div class="line small"><span id="count"></span><span>Перетащите .exe или ярлык в окно</span></div><div class="card list" id="appList"></div>`
      : resourcesMode
        ? `<div class="card block stack"><h2>Ресурсы через VPN</h2><div class="group">${Object.entries(
            resources,
          )
            .map(
              ([v, n]) =>
                `<button data-resource="${v}" class="chip ${draft.selectiveRuleSets.includes(v) ? 'active' : ''}">${n}</button>`,
            )
            .join('')}</div>
 <small>Выбранные игры будут идти через VPN даже при включённом обходе игровых портов.</small></div>`
        : `<div class="card block stack"><h2>${esc(app ? splits[draft.appSplit] : modes[draft.mode])}</h2><p class="muted">${{ global: 'Все приложения используют VPN, кроме заданных исключений и локальной сети.', perApp: 'Список приложений не ограничивает трафик.', bypassBlocked: 'VPN используется для адресов из списков Re-filter. Остальной трафик идёт напрямую.', bypassRu: 'Российские домены и IP-адреса идут напрямую. Остальной трафик идёт через VPN.' }[draft.mode]}</p><small>Для отдельного списка программ выберите режим «По приложениям».</small></div>`) +
    saveBar()
  )
}
function renderApps() {
  if (page !== 'apps' || !$('#appList')) return
  const selected = keys(),
    all = new Map(selected)
  apps.forEach((a) => all.set(a.path.toLowerCase(), a))
  const rows = [...all]
    .filter(
      ([p, a]) =>
        (appFilter === 'all' || (appFilter === 'running' ? a.running : selected.has(p))) &&
        (a.name + ' ' + p).toLowerCase().includes(filter.toLowerCase()),
    )
    .sort((a, b) => a[1].name.localeCompare(b[1].name, 'ru'))
  $('#count').textContent = `Выбрано ${selected.size} · Показано ${rows.length}`
  $('#appList').innerHTML =
    rows
      .map(
        ([p, a]) =>
          `<label class="app"><span class="square">${ico('window')}</span><span class="server-info"><b>${esc(a.name)}</b><small title="${esc(a.path)}">${esc(a.path)}</small></span>${a.running ? '<small class="ok">Запущено</small>' : ''}<input type="checkbox" data-app="${esc(p)}" ${selected.has(p) ? 'checked' : ''}></label>`,
      )
      .join('') || '<div class="empty muted">Список пуст. Измените фильтр или добавьте .exe.</div>'
}
async function scan() {
  if (apps.length || page !== 'apps' || draft.mode !== 'perApp') return
  try {
    apps = await rpc('apps')
    renderApps()
  } catch (e) {
    toast(e.message, true)
  }
}
function includeApps(list) {
  if (busy || dialog.open) return
  if (dirty && page !== 'apps') {
    toast('Сохраните изменения перед добавлением', true)
    return
  }
  if (!list.length) {
    toast('Выберите файл .exe', true)
    return
  }
  const a = keys()
  list.forEach((item) => a.set(item.path.toLowerCase(), item))
  draft.selectedApps = [...a.values()]
  draft.mode = 'perApp'
  if (draft.appSplit === 'allThroughVpn') draft.appSplit = 'onlySelected'
  appFilter = 'chosen'
  filter = ''
  page = 'apps'
  dirty = true
  render()
}
window.receiveFiles = includeApps
function saveBar() {
  return `<div class="footer" ${dirty ? '' : 'hidden'}><span class="muted small spacer">Есть несохранённые изменения</span>${btn('cancel', 'Отменить', '', 'ghost')}${btn('save', 'Применить', 'check', 'primary')}</div>`
}
function changed() {
  dirty = true
  const el = $('.footer')
  if (el) el.hidden = false
}
const field = (key, l, type = 'text', extra = '') =>
  `<label class="field">${l}<input data-key="${key}" type="${type}" value="${esc(draft[key])}" ${extra}></label>`
const item = (t, n, widget) =>
  `<div class="setting"><div class="copy"><b>${t}</b>${n ? `<small>${n}</small>` : ''}</div>${widget}</div>`
const toggle = (key, l, h = '') =>
  item(l, h, `<input type="checkbox" data-key="${key}" aria-label="${l}" ${draft[key] ? 'checked' : ''}>`)
const group = (...rows) => `<div class="list card">${rows.join('')}</div>`
let login = false
function settings() {
  const sections = { general: 'Основные', network: 'Сеть', core: 'Ядро', about: 'О клиенте' }
  let content = ''
  if (section === 'general')
    content =
      group(
        item(
          'Подписка',
          profile.nodes.length
            ? `Серверов: ${profile.nodes.length} · ${date(profile.updated)}`
            : 'Не добавлена',
          btn('subscribe', 'Изменить', 'link'),
        ),
        toggle('subscriptionAutoUpdate', 'Обновлять автоматически'),
        item(
          'Интервал обновления',
          'В часах',
          `<input type="number" min="1" max="720" data-key="subscriptionUpdateHours" value="${draft.subscriptionUpdateHours}">`,
        ),
      ) +
      group(
        item(
          'Запускать при входе в Windows',
          'Открывать в трее',
          `<input id="login" type="checkbox" aria-label="Автозапуск" ${login ? 'checked' : ''}>`,
        ),
        toggle(
          'autoConnect',
          'Автоподключение',
          st.service ? 'При запуске службы Windows' : 'При открытии клиента',
        ),
      ) +
      group(
        item(
          'Настройки VpnUs 1.x',
          'Перенести настройки и заново загрузить подписку',
          btn('legacy', 'Импортировать'),
        ),
      )
  if (section === 'network')
    content =
      group(
        toggle('bypassGames', 'Игры напрямую', 'Явный выбор игр для VPN имеет приоритет'),
        toggle('blockAds', 'Блокировать рекламу', 'По локальному списку geosite-ads'),
        item(
          'Списки маршрутизации',
          st.missing?.length ? `Отсутствуют: ${esc(st.missing.join(', '))}` : 'Списки загружены',
          btn('rules', 'Обновить', 'sync'),
        ),
      ) +
      `<div class="card block stack"><h2>DNS</h2><div class="two">${field('dnsDirect', 'Прямое соединение')}${field('dnsProxy', 'Через VPN')}</div>${select('dnsStrategy', { ipv4_only: 'Только IPv4', ipv6_only: 'Только IPv6', prefer_ipv4: 'Приоритет IPv4', prefer_ipv6: 'Приоритет IPv6' }, draft.dnsStrategy)}</div>
 <div class="card block stack"><h2>Туннель и порты</h2><div class="two">${field('clashApiPort', 'Порт Clash API', 'number')}${field('localProxyPort', 'Локальный прокси · 0 отключает', 'number')}${field('tunMtu', 'MTU', 'number')}<label class="field">Стек TUN${select('tunStack', { mixed: 'Mixed', system: 'System', gvisor: 'gVisor' }, draft.tunStack)}</label>${field('urlTestUrl', 'URL проверки задержки')}${field('urlTestInterval', 'Интервал автовыбора')}</div></div>`
  if (section === 'core')
    content =
      group(
        item(
          'sing-box',
          st.core
            ? st.version
              ? 'Версия ' + esc(st.version)
              : 'Найден локальный файл'
            : 'Не установлен',
          btn('core', st.core ? 'Обновить' : 'Загрузить', 'save'),
        ),
        item(
          'Уровень журнала',
          '',
          select(
            'logLevel',
            {
              trace: 'Trace',
              debug: 'Debug',
              info: 'Info',
              warn: 'Warn',
              error: 'Error',
              fatal: 'Fatal',
            },
            draft.logLevel,
          ),
        ),
        item(
          'Конфигурация',
          'Проверка через sing-box check',
          `<div class="actions">${btn('preview', 'Просмотр')}${btn('validate', 'Проверить', 'check')}</div>`,
        ),
        item('Соединение', st.running ? 'Активно' : 'Отключено', btn('restart', 'Перезапустить', 'sync')),
      ) +
      group(
        item(
          'Служба Windows',
          st.service
            ? 'VpnUsRust · подключена'
            : st.proxyOnly
              ? 'Без службы · режим локального прокси'
              : st.canTun
                ? 'Клиент запущен с правами администратора'
                : 'Не установлена. Для TUN запустите Install.cmd из комплекта.',
          btn('help', 'Подробнее'),
        ),
      )
  if (section === 'about')
    content = `<div class="card block stack"><h2>VpnUs 2.0.0</h2><p class="muted">Клиент для Windows на Rust и WebView2. Ядро sing-box устанавливается отдельно.</p><p class="small">Ctrl + 1…5 — разделы · Ctrl + Shift + C — подключение · Ctrl + Shift + R — обновление подписки</p><div class="actions">${btn('updates', 'Проверить обновления', 'sync')}${btn('releases', 'Релизы', 'link')}${btn('folder', 'Папка клиента')}</div></div>`
  return title('Настройки') + `<div>${seg(sections, section, 'section')}</div>` + content + saveBar()
}
function journal() {
  return (
    title('Журнал', btn('export', 'Экспорт', 'save') + iconBtn('clear', 'trash', 'Очистить журнал')) +
    `<div class="toolbar">${search('Поиск по журналу')}${iconBtn('reloadLogs', 'sync', 'Обновить')}</div><div class="card list" id="lines"></div>`
  )
}
function showLogs() {
  if (!$('#lines')) return
  $('#lines').innerHTML =
    logs
      .filter((l) => l.text.toLowerCase().includes(filter.toLowerCase()))
      .map(
        (l) =>
          `<div class="log"><span class="weak">${new Date(l.time * 1000).toLocaleTimeString('ru-RU')}</span><span class="${l.level === 'error' ? 'bad' : 'ok'}">${esc(l.level)}</span>${esc(l.text)}</div>`,
      )
      .join('') || '<p class="empty muted">Записей нет</p>'
}
async function reloadLogs() {
  logs = (await rpc('logs')).reverse()
  showLogs()
}
let resizeObserver = new ResizeObserver(drawWaves)
function render(preserve = false) {
  if (!preserve && !busy) $('#toast').className = ''
  if (!profile) return
  const top = main.scrollTop
  $$('button.nav').forEach((el) => el.classList.toggle('active', el.dataset.page === page))
  resizeObserver.disconnect()
  main.innerHTML = `<div class="page">${{ home, servers, apps: applications, settings, logs: journal }[page]()}</div>`
  if (page === 'home') {
    updateHome()
    drawWaves()
    resizeObserver.observe($('#hero'))
  }
  if (page === 'servers') renderServers()
  if (page === 'apps') {
    renderApps()
    scan()
  }
  if (page === 'logs') {
    showLogs()
    reloadLogs().catch((e) => toast(e.message, true))
  }
  if (page === 'settings' && !window.__smoke)
    rpc('autostart')
      .then((v) => {
        login = v
        if ($('#login')) $('#login').checked = v
      })
      .catch(() => {})
  main.scrollTop = preserve ? top : 0
}
let confirmed
function modal(name, body, actions = '') {
  dialog.innerHTML = `<div class="modal stack"><div class="line"><h2>${name}</h2>${iconBtn('close', 'hide', 'Закрыть')}</div>${body}<div class="note error" id="modalError" hidden></div>${actions ? `<div class="actions">${actions}</div>` : ''}</div>`
  if (!dialog.open) dialog.showModal()
}
function ask(t, msg, label, fn) {
  confirmed = fn
  modal(
    t,
    `<p class="note">${esc(msg)}</p>`,
    btn('close', 'Отмена', '', 'ghost') + btn('confirm', label, '', 'primary'),
  )
}
function safeNav(to, callback) {
  const go = () => {
    if (to === 'apps') {
      apps = []
      appFilter = 'all'
    }
    draft = structuredClone(profile.settings)
    dirty = false
    page = to
    filter = ''
    if (callback) callback()
    render()
  }
  if (to === page && dirty) return
  if (dirty)
    ask(
      'Несохранённые изменения',
      'Если уйти сейчас, изменения будут потеряны.',
      'Перейти без сохранения',
      go,
    )
  else go()
}
function subscribe() {
  modal(
    'Добавить подписку',
    `<label class="field">Ссылка на подписку<input id="url" type="password" autocomplete="off" placeholder="https://…" value="${esc(profile.settings.subscriptionUrl)}"></label><label class="field">Или список серверов<textarea id="body" placeholder="vless://…&#10;trojan://…" spellcheck="false"></textarea></label><p class="note">Новый список заменит текущий после успешной проверки. Для обновления по расписанию нужна ссылка.</p>`,
    btn('close', 'Отмена', '', 'ghost') + btn('import', 'Загрузить', 'down', 'primary'),
  )
}
function updateState(v) {
  if (
    st.running !== v.status.running ||
    v.profile.settings.selectedNode !== profile?.settings.selectedNode ||
    v.profile.updated !== profile?.updated
  ) {
    delays = {}
    delayRun++
    checking = false
  }
  profile = v.profile
  st = v.status
  lastRevision = st.revision
  if (!dirty) draft = structuredClone(profile.settings)
}
function fail(e) {
  const el = $('#modalError')
  if (dialog.open && el) {
    el.hidden = false
    el.textContent = e.message
    $('#toast').className = ''
  } else toast(e.message, true)
}
function watchCore() {
  const label = $('#coreLabel'),
    bar = $('#coreBar'),
    cancel = $('[data-act=cancelCore]')
  let stopped = false,
    timer
  async function check() {
    try {
      const progress = await rpc('coreProgress')
      if (stopped || cancel.disabled) return
      if (Number.isFinite(progress) && progress > 0) {
        bar.value = progress
        label.textContent =
          progress < 100 ? 'Загрузка архива · ' + progress + '%' : 'Проверка и установка…'
        if (progress === 100) cancel.disabled = true
      }
    } catch {
      /* The download reports its own error. */
    }
    if (!stopped && !cancel.disabled) timer = setTimeout(check, 650)
  }
  timer = setTimeout(check, 400)
  return () => {
    stopped = true
    clearTimeout(timer)
  }
}
dialog.addEventListener('cancel', (event) => {
  if (busy && $('#coreBar')) event.preventDefault()
})
async function change(cmd, args = {}, success = '', wait = 'Выполняю…', next) {
  if (busy) return
  busy = true
  updateHome()
  let stopWatching
  if (cmd === 'core') {
    modal(
      'Установка sing-box',
      '<div id="coreLabel" class="note">Проверка версии на GitHub…</div><progress id="coreBar" max="100"></progress>',
      btn('cancelCore', 'Отменить', '', 'ghost'),
    )
    dialog.querySelector('[data-act=close]').hidden = true
    stopWatching = watchCore()
  } else if (dialog.open) {
    for (const el of $$('dialog .primary')) {
      el.disabled = true
      el.textContent = wait
    }
  } else toast(wait, false, true)
  try {
    const v = await rpc(cmd, args)
    if (cmd === 'save') dirty = false
    updateState(v)
    dialog.close()
    if (next) {
      page = next
      filter = ''
    }
    render(true)
    if (success) toast(success)
    else $('#toast').className = ''
  } catch (e) {
    if (cmd === 'core') dialog.close()
    if ($('#modalError') && dialog.open)
      for (const el of $$('dialog .primary')) {
        el.disabled = false
        el.textContent = 'Повторить'
      }
    fail(e)
  } finally {
    stopWatching?.()
    busy = false
    updateHome()
  }
}
async function toggleVpn() {
  if (!profile || busy) return
  if (st.running || st.retry) return change('disconnect', {}, '', 'Отключение…')
  if (!profile.nodes.length) {
    subscribe()
    return
  }
  if (!st.canTun && !st.proxyOnly) {
    help()
    return
  }
  if (!st.core) {
    ask(
      'Нужно ядро sing-box',
      'Загрузить официальный архив sing-box с GitHub и проверить контрольную сумму?',
      'Загрузить',
      () => change('core', {}, 'Ядро установлено', 'Загрузка ядра…'),
    )
    return
  }
  return change('connect', {}, '', 'Подключение…')
}
window.toggleVpn = toggleVpn
function help() {
  modal(
    'Подключение в Windows',
    `<p class="note">Для TUN запустите установщик VpnUs-Setup для Windows. После установки откройте VpnUs из меню «Пуск».</p>
 <p class="note">Существующий VPN оставьте отключённым на время соединения. Чтобы перенести настройки и обновить подписку, используйте «Импорт из 1.x».</p><p class="note">Для работы без прав администратора запустите Proxy.cmd. В этом режиме приложения подключаются вручную к прокси 127.0.0.1:${profile.settings.localProxyPort}.</p>`,
    btn('close', 'Понятно', '', 'primary'),
  )
}
const actions = {
  toggle: toggleVpn,
  close: () => dialog.close(),
  confirm: () => {
    dialog.close()
    return confirmed()
  },
  subscribe,
  legacy: () =>
    ask(
      'Импорт из VpnUs 1.x',
      'Перенести настройки VpnUs 1.x и заново загрузить подписку? Старый профиль останется без изменений.',
      'Импортировать',
      () => change('legacy', {}, 'Настройки импортированы', 'Импорт…', 'servers'),
    ),
  import: () => {
    const body = $('#body').value.trim(),
      url = $('#url').value.trim()
    if (!body && !url) throw Error('Введите URL или список серверов')
    return change('refresh', body ? { body } : { url }, 'Серверы добавлены', 'Загрузка…', 'servers')
  },
  refresh: () =>
    profile.settings.subscriptionUrl
      ? change('refresh', {}, 'Подписка обновлена', 'Обновление подписки…')
      : subscribe(),
  choose: () => (selected() ? safeNav('servers') : subscribe()),
  offline: async () => {
    await runTests([profile.settings.selectedNode])
    updateHome()
  },
  allPing: () => runTests(profile.nodes.map((n) => n.tag)),
  pick: async () => {
    const a = await rpc('pick')
    if (a) includeApps([a])
  },
  save: () => change('save', { settings: draft }, 'Настройки сохранены', 'Применение настроек…'),
  cancel: () => {
    draft = structuredClone(profile.settings)
    dirty = false
    render(true)
  },
  rules: () => change('rules', {}, 'Списки правил обновлены', 'Обновление правил…'),
  cancelCore: async () => {
    const button = $('[data-act=cancelCore]')
    button.disabled = true
    $('#coreLabel').textContent = 'Отмена загрузки…'
    await rpc('cancelCore')
  },
  core: () =>
    ask(
      'Обновить sing-box',
      'Архив будет загружен из официального репозитория и проверен. Активный туннель перезапустится.',
      'Загрузить',
      () => change('core', {}, 'Ядро готово', 'Загрузка sing-box…'),
    ),
  validate: () => change('validate', {}, 'Конфигурация прошла проверку', 'Проверка…'),
  preview: async () =>
    modal('Конфигурация sing-box', `<pre>${esc(JSON.stringify(await rpc('preview'), null, 2))}</pre>`),
  restart: () => (st.running ? change('restart', {}, 'Туннель перезапущен', 'Перезапуск…') : toggleVpn()),
  updates: async () => {
    toast('Проверка GitHub…', false, true)
    try {
      const u = await rpc('updates')
      if (!u.available) return toast('Установлена последняя стабильная версия')
      $('#toast').className = ''
      if (u.portable)
        return ask(
          'Доступна версия ' + u.available,
          'Скачайте архив для своей архитектуры, закройте клиент и распакуйте его в текущую папку. Сохраните каталог data.',
          'Открыть релиз',
          () => rpc('releases'),
        )
      ask(
        'Доступна версия ' + u.available,
        'Клиент проверит контрольную сумму установщика. Во время обновления VPN отключится. После подтверждения Windows приложение перезапустится.',
        'Скачать и установить',
        async () => {
          busy = true
          toast('Загрузка и проверка установщика…', false, true)
          try {
            await rpc('installUpdate', { version: u.available })
          } catch (e) {
            fail(e)
          } finally {
            busy = false
          }
        },
      )
    } catch (e) {
      fail(e)
    }
  },
  help,
  folder: () => rpc('folder'),
  releases: () => rpc('releases'),
  reloadLogs,
  clear: () =>
    ask('Очистить журнал', 'Удалить записи текущего сеанса?', 'Очистить', async () => {
      await rpc('clear')
      await reloadLogs()
    }),
  export: async () => {
    await rpc('export')
    toast('Журнал сохранён')
  },
  retry: () => init(),
}
document.addEventListener('click', async (e) => {
  const target = e.target.closest('button,[data-server]')
  if (!target) return
  const d = target.dataset
  try {
    if (d.win) return native(d.win)
    if (busy && d.act !== 'close' && d.act !== 'cancelCore') return
    if (d.act) {
      if (
        dirty &&
        ['subscribe', 'legacy', 'refresh', 'core', 'rules', 'restart', 'preview', 'validate'].includes(
          d.act,
        )
      )
        throw Error('Сначала примените или отмените изменения')
      return await actions[d.act]()
    }
    if (d.page)
      return safeNav(d.page, () => {
        if (target.classList.contains('route') && st.proxyOnly) section = 'network'
      })
    if (d.chart) {
      chart = d.chart
      $$('[data-chart]').forEach((x) => x.classList.toggle('active', x.dataset.chart === chart))
      updateChart()
    }
    if (d.sort) {
      sortDelay = d.sort === 'time'
      render(true)
    }
    if (d.ping) return await runTests([d.ping])
    if (d.server)
      return await change('select', { tag: d.server }, 'Сервер выбран', 'Смена сервера…', 'home')
    if (d.split) {
      draft.appSplit = d.split
      dirty = true
      render(true)
    }
    if (d.scope) {
      appFilter = d.scope
      render(true)
    }
    if (d.resource) {
      const set = new Set(draft.selectiveRuleSets)
      if (set.has(d.resource)) set.delete(d.resource)
      else set.add(d.resource)
      draft.selectiveRuleSets = [...set]
      target.classList.toggle('active', set.has(d.resource))
      changed()
    }
    if (d.section) {
      section = d.section
      render()
    }
  } catch (e) {
    fail(e)
  }
})
document.addEventListener('input', (e) => {
  const t = e.target,
    d = t.dataset
  if (t.id === 'filter') {
    filter = t.value
    renderServers()
    renderApps()
    showLogs()
    return
  }
  if (d.key) {
    draft[d.key] = t.type === 'checkbox' ? t.checked : t.type === 'number' ? Number(t.value) : t.value
    changed()
    if (d.key === 'mode') {
      filter = ''
      render(true)
    }
  }
})
document.addEventListener('change', async (e) => {
  const t = e.target,
    p = t.dataset.app
  if (p) {
    const map = keys(),
      a = apps.find((x) => x.path.toLowerCase() === p)
    if (t.checked && a) map.set(p, { path: a.path, name: a.name })
    else map.delete(p)
    draft.selectedApps = [...map.values()]
    changed()
    renderApps()
  }
  if (t.id === 'login') {
    try {
      login = await rpc('autostart', { enabled: t.checked })
      t.checked = login
    } catch (e) {
      t.checked = login
      fail(e)
    }
  }
})
document.addEventListener('keydown', (e) => {
  if (dialog.open || busy || !profile) return
  if (e.key === 'Enter' && e.target.matches('[data-server]')) e.target.click()
  if (!e.ctrlKey) return
  if (/^[1-5]$/.test(e.key)) {
    e.preventDefault()
    safeNav(Object.keys(pages)[+e.key - 1])
  } else if (e.shiftKey && ['KeyC', 'KeyR'].includes(e.code)) {
    e.preventDefault()
    if (!dirty) actions[e.code === 'KeyC' ? 'toggle' : 'refresh']()
  }
})
document.addEventListener('mousedown', (e) => {
  if (e.button !== 0 || e.target.closest('button')) return
  if (e.target.dataset.edge) native('resize', { edge: e.target.dataset.edge })
  else if (e.target.closest('.drag')) native(e.detail === 2 ? 'maximize' : 'drag')
})
$('#edges').innerHTML = ['n', 's', 'e', 'w', 'ne', 'nw', 'se', 'sw']
  .map((k) => {
    const width = k.length === 2 ? 7 : 4
    const styles = ['n', 'e', 's', 'w']
      .map((key, i) => (k.includes(key) ? '0' : k.includes('senw'[i]) ? 'auto' : width + 'px'))
      .join(' ')
    return `<i data-edge="${k}" style="cursor:${k}-resize;inset:${styles};width:${/[ew]/.test(k) ? width + 'px' : 'auto'};height:${/[ns]/.test(k) ? width + 'px' : 'auto'}"></i>`
  })
  .join('')
async function poll() {
  if (!profile || busy || polling) return
  polling = true
  try {
    const v = await rpc('status')
    if (busy) return
    if (v.revision !== lastRevision && !dirty) {
      updateState(await rpc('state'))
      render(true)
    } else {
      const changed = v.running !== st.running
      st = v
      if (changed) {
        delayRun++
        checking = false
        delays = {}
        if (page === 'servers' || (page === 'settings' && !dirty)) render(true)
      }
      updateHome()
    }
    if (page === 'logs' && !window.__smoke) await reloadLogs()
  } catch (e) {
    st = { ...st, running: false, stats: null, error: 'Связь со службой потеряна. Состояние неизвестно.' }
    updateHome()
    if ($('#stateLabel')) $('#stateLabel').textContent = 'Нет связи'
  } finally {
    polling = false
  }
}
async function init() {
  clearTimeout(loadRetry)
  try {
    updateState(await rpc('state'))
    render()
    if (window.__smoke) {
      native('smoke', { ok: !!$('#power') && !!$('#chart') && profile.nodes.length === 0 })
      return
    }
    setInterval(poll, 1200)
    if (!profile.nodes.length && !profile.updated && profile.settings.subscriptionUrl) {
      await change('refresh', {}, 'Подписка перенесена', 'Перенос подписки из VpnUs 1.x…')
      if (profile.nodes.length && !st.core) await change('core', {}, 'Ядро готово', 'Установка sing-box…')
    }
  } catch (e) {
    if (window.__smoke) {
      native('smoke', { ok: false })
      return
    }
    loadRetry = setTimeout(init, 4000)
    main.innerHTML = `<div class="empty stack"><h2>Не удалось открыть профиль</h2><p class="muted">${esc(e.message)}</p>${btn('retry', 'Повторить', 'sync')}</div>`
  }
}
init()
