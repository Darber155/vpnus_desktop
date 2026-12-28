const { chromium } = require('playwright-core')
const fs = require('node:fs'),
  path = require('node:path'),
  assert = require('node:assert')
const read = (name) => fs.readFileSync(path.join(__dirname, '../ui', name), 'utf8')
const html = read('index.html')
  .replace('/*CSS*/', () => read('style.css'))
  .replace('/*JS*/', () => read('app.js'))
const shots = process.env.VPNUS_SHOTS
async function scenario(browser) {
  const errors = []
  const page = await browser.newPage({ viewport: { width: 1080, height: 732 }, locale: 'ru-RU' })
  page.setDefaultTimeout(4500)
  page.on('pageerror', (e) => {
    errors.push(e.message)
    console.log(e.message)
  })
  await page.evaluate(() => {
    const settings = {
      mode: 'perApp',
      appSplit: 'onlySelected',
      subscriptionUrl: 'https://demo.invalid/',
      selectedNode: 'n-1',
      bypassGames: true,
      blockAds: false,
      selectiveRuleSets: ['youtube', 'openai'],
      clashApiPort: 9090,
      localProxyPort: 2081,
      logLevel: 'warn',
      tunMtu: 1500,
      tunStack: 'mixed',
      dnsDirect: '77.88.8.8',
      dnsProxy: '1.1.1.1',
      dnsStrategy: 'ipv4_only',
      subscriptionUpdateHours: 24,
      subscriptionAutoUpdate: true,
      urlTestInterval: '3m',
      urlTestUrl: 'https://example.org/',
    }
    const apps = [
      'Firefox',
      'Telegram',
      'Discord',
      'Steam',
      'Brave',
      'Vivaldi',
      'Signal',
      'OBS Studio',
      'Spotify',
      'Figma',
    ].map((name, i) => ({ name, path: 'C:\\Apps\\' + name + '\\' + name + '.exe', running: i % 2 === 0 }))
    settings.selectedApps = apps.slice(0, 3)
    const nodes = [
      'Франкфурт',
      'Амстердам',
      'Лондон',
      'Париж',
      'Варшава',
      'Хельсинки',
      'Стокгольм',
      'Токио',
    ].map((name, i) => ({
      tag: 'n-' + i,
      name,
      type: i % 2 ? 'vless' : 'trojan',
      server: 'server-' + i + '.example.org',
      serverPort: 443,
    }))
    const profile = { settings, nodes, updated: Date.now() / 1000 - 1800 }
    let seed = 105
    const rand = () => {
      seed = (seed * 16807) % 2147483647
      return seed / 2147483647
    }
    const traffic = Array.from({ length: 90 }, (_, i) => [
      Math.round(
        (1.3 +
          1.6 * rand() +
          3 * Math.pow(Math.sin(i * 0.122), 4) +
          7 * Math.pow(Math.sin(0.075 * i + 0.2), 6) +
          2 * Math.pow(Math.sin(i * 0.35), 4)) *
          1048576,
      ),
      Math.round(
        (0.25 + rand() * 0.65 + 1.9 * Math.pow(Math.sin((i + 4) * 0.16), 6) + 0.45 * Math.sin(i * 0.1)) *
          1048576,
      ),
    ])
    traffic[89] = [13002342, 1920032]
    const status = {
      revision: 1,
      running: true,
      core: true,
      service: true,
      canTun: true,
      version: '1.14.2',
      missing: [],
      stats: {
        seconds: 4722,
        traffic,
        delays: Array.from({ length: 30 }, (_, i) => (i === 8 ? null : 35 + Math.round(rand() * 20))),
        rx: 13002342,
        tx: 1920032,
        ping: 42,
        avg: 45,
        loss: 3,
        active: 16,
      },
    }
    window.sample = { profile, status }
    window.ipc = {
      postMessage: (s) => {
        const v = JSON.parse(s)
        let result = window.sample
        if (v.cmd === 'core') {
          window.downloadId = v.id
          return
        }
        if (v.cmd === 'coreProgress') result = 37
        if (v.cmd === 'cancelCore') {
          window.reply({ id: window.downloadId, error: 'Загрузка отменена' })
          result = null
        }
        if (v.cmd === 'ping') result = 19
        if (v.cmd === 'updates') result = { available: '2.1.0', portable: false, current: '2.0.0' }
        if (v.cmd === 'status') result = status
        if (v.cmd === 'save') profile.settings = v.settings
        if (v.cmd === 'select') profile.settings.selectedNode = v.tag
        if (v.cmd === 'apps') result = apps
        if (v.cmd === 'connect' || v.cmd === 'disconnect') status.running = v.cmd === 'connect'
        if (v.cmd === 'logs') result = [{ time: 1000000, level: 'info', text: 'Профиль сохранён' }]
        if (v.cmd === 'autostart') result = false
        queueMicrotask(() => window.reply({ id: v.id, result: structuredClone(result) }))
      },
    }
  })
  await page.setContent(html)
  await page.waitForSelector('#power')
  const shot = async (n) => {
    if (shots) await page.screenshot({ animations: 'disabled', path: path.join(shots, n + '.png') })
  }
  await shot('home')
  const click = async (selector) => page.locator(selector).first().click()
  await click('[data-chart=ping]')
  await shot('ping')
  await click('[data-chart=session]')
  await page.waitForSelector('text=Пик загрузки за 90 с')
  await click('[data-page=servers]')
  await shot('servers')
  await click('[data-act=allPing]')
  await page.waitForSelector('text=19 мс')
  await click('[data-server=n-0]')
  await page.waitForSelector('#power')
  assert.match(await page.locator('#current').textContent(), /Франкфурт/)
  await click('[data-page=apps]')
  await page.waitForSelector('[data-app]')
  await shot('apps')
  await click('[data-app]')
  await click('[data-act=save]')
  await click('[data-page=settings]')
  await click('[data-section=network]')
  await shot('settings')
  await page.locator('[data-key=clashApiPort]').fill('9172')
  await click('[data-act=save]')
  assert.equal(await page.evaluate(() => sample.profile.settings.clashApiPort), 9172)
  await click('[data-section=core]')
  await click('[data-act=core]')
  await click('[data-act=confirm]')
  await page.waitForSelector('text=Загрузка архива · 37%')
  await shot('download')
  await click('[data-act=cancelCore]')
  await page.waitForSelector('text=Загрузка отменена')
  await click('[data-section=about]')
  await click('[data-act=updates]')
  await page.waitForSelector('text=Скачать и установить')
  await click('dialog [data-act=close]')
  await click('[data-page=logs]')
  await page.waitForSelector('.log')
  await click('[data-page=home]')
  await page.setViewportSize({ width: 780, height: 570 })
  await click('[data-chart=traffic]')
  await page.evaluate(() => (document.querySelector('#toast').className = ''))
  await shot('small')
  for (const name of ['home', 'servers', 'apps', 'settings', 'logs']) {
    await click('.nav[data-page=' + name + ']')
    const bounds = await page.evaluate(() => [
      document.querySelector('main').scrollWidth,
      document.querySelector('main').clientWidth,
    ])
    assert(bounds[0] <= bounds[1] + 1, name + ' overflows: ' + bounds)
  }
  await click('.nav[data-page=home]')
  await click('#power')
  await page.waitForSelector('text=Отключено')
  await click('[data-chart=ping]')
  await click('[data-act=offline]')
  await page.waitForSelector('text=19 мс')
  await click('#power')
  await page.waitForSelector('text=Подключено')
  await click('[data-chart=traffic]')
  await page.evaluate(() => {
    sample.profile.nodes = []
    sample.profile.settings.subscriptionUrl = ''
    sample.status.running = false
    sample.status.stats = null
    sample.status.revision++
  })
  await click('.nav[data-page=home]')
  await page.waitForSelector('text=Добавить подписку')
  await shot('empty')
  await click('#current')
  await page.waitForSelector('#url')
  await click('[data-act=import]')
  await page.waitForSelector('#modalError:not([hidden])')
  await click('[data-act=close]')
  await click('.nav[data-page=apps]')
  await page.locator('[data-key=mode]').selectOption('selective')
  await click('[data-resource=category-games]')
  await click('[data-act=save]')
  assert(
    (await page.evaluate(() => sample.profile.settings.selectiveRuleSets)).includes('category-games'),
  )
  assert.deepStrictEqual(errors, [])
  console.log('UI OK')
}
;(async () => {
  const browser = await chromium.launch({
    executablePath:
      process.env.EDGE_PATH || 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
    headless: true,
  })
  try {
    await scenario(browser)
  } finally {
    await browser.close()
  }
})().catch((e) => {
  console.error(e)
  process.exitCode = 1
})
