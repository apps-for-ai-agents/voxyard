const fs = require('fs')
const path = require('path')
const { parseArgs, stat, sleep, now, machine, logTo, townOps } = require('./lib')
const server = require('./server')
const mc = require('./mc')
const vx = require('./voxyard')

const o = parseArgs(process.argv.slice(2), {
  host: '127.0.0.1',
  port: 25588,
  version: '26.1',
  runs: 5,
  warmup: 1,
  jobs: 'cottage,town,startup',
  modes: '20,sprint',
  variants: 'place,setblock,fill',
  'town-limit': 0,
  out: path.join(__dirname, 'out'),
  voxyard: 'voxyard',
  java: 'java',
  jar: '',
  'server-dir': '',
  seed: 1
})

const jobs = String(o.jobs).split(',')
const modes = String(o.modes).split(',')
const variants = String(o.variants).split(',')
fs.mkdirSync(o.out, { recursive: true })
const log = logTo(path.join(o.out, 'runs.jsonl'))
const results = []

async function measure (tag, warmup, fn) {
  for (let r = -warmup; r < o.runs; r++) {
    let rec
    try {
      rec = { ...tag, run: r, ok: true, ...await fn() }
    } catch (e) {
      rec = { ...tag, run: r, ok: false, error: e.message }
    }
    if (r >= 0) results.push(rec)
    else rec.warmup = true
    log(rec)
    console.log(JSON.stringify(rec))
  }
}

async function setMode (op, mode) {
  if (mode === 'sprint') {
    op.chat('/tick sprint 1000000000')
  } else {
    op.chat('/tick sprint stop')
    await sleep(300)
    op.chat(`/tick rate ${mode}`)
  }
  await sleep(1500)
}

async function main () {
  const meta = { machine: machine(), args: o, versions: {} }
  meta.versions.mineflayer = require('mineflayer/package.json').version
  meta.versions.pathfinder = require('mineflayer-pathfinder/package.json').version
  meta.versions.voxyard = vx.version(o.voxyard)
  const ops = townOps(o['town-limit'])
  const useServer = !!o.jar
  let srv = null
  let bot = null
  process.on('uncaughtException', e => {
    console.error(e)
    if (srv && srv.proc && srv.proc.exitCode === null) srv.proc.kill('SIGKILL')
    process.exit(1)
  })
  const save = () => fs.writeFileSync(path.join(o.out, 'meta.json'), JSON.stringify(meta, null, 2))
  try {
    if (useServer) {
      const dir = o['server-dir'] || path.join(o.out, 'server')
      if (jobs.includes('startup')) {
        for (const world of ['fresh world', 'existing world']) {
          await measure({ side: 'server', job: 'startup', variant: world }, o.warmup, async () => {
            if (world === 'fresh world') fs.rmSync(path.join(dir, 'world'), { recursive: true, force: true })
            srv = server.vanilla(o.jar, dir, o)
            const t0 = now()
            await srv.start(600000)
            const ms = now() - t0
            await srv.stop()
            return { total_ms: ms }
          })
        }
      }
      srv = server.vanilla(o.jar, dir, o)
      meta.server = { name: 'Minecraft Java Edition server', jar: path.basename(o.jar), started: await srv.start(600000) }
      save()
      for (const rule of ['send_command_feedback false', 'log_admin_commands false', 'spawn_mobs false']) srv.console(`gamerule ${rule}`)
      if (!jobs.includes('cottage') && !jobs.includes('town')) return
      bot = await mc.connect(o, 'bench0')
      srv.console('op bench0')
      await sleep(1500)
      meta.server.protocol = bot.protocolVersion
      save()
      const s = mc.site(bot)
      for (const mode of modes) {
        await setMode(bot, mode)
        if (jobs.includes('cottage')) {
          for (const variant of variants) {
            await measure({ side: 'mineflayer', job: 'cottage', variant, mode }, o.warmup, async () => {
              await mc.prepareSite(bot, s)
              return mc.cottage(bot, s, variant)
            })
          }
        }
      }
      if (jobs.includes('town')) {
        const t = mc.townSite(s, ops)
        for (const mode of modes) {
          await setMode(bot, mode)
          await measure({ side: 'mineflayer', job: 'town', variant: 'setblock', mode }, o.warmup, async () => {
            await mc.prepareTown(bot, t)
            return mc.town(bot, t)
          })
        }
      }
    } else {
      save()
      if (jobs.includes('cottage')) {
        await measure({ side: 'voxyard', job: 'cottage', variant: 'cli build' }, o.warmup, async () => vx.cottageCli(o.voxyard, false))
        await measure({ side: 'voxyard', job: 'cottage', variant: 'cli build and walk in' }, o.warmup, async () => vx.cottageCli(o.voxyard, true))
        await measure({ side: 'voxyard', job: 'cottage', variant: 'mcp build and walk in' }, o.warmup, () => vx.cottageMcp(o.voxyard))
        await measure({ side: 'voxyard', job: 'cottage', variant: 'place actions, one script' }, o.warmup, async () => vx.cottagePlace(o.voxyard, false))
        await measure({ side: 'voxyard', job: 'cottage', variant: 'place actions, one call each' }, o.warmup, async () => vx.cottagePlace(o.voxyard, true))
      }
      if (jobs.includes('startup')) {
        await measure({ side: 'voxyard', job: 'startup', variant: 'new and observe' }, o.warmup, async () => vx.startup(o.voxyard))
      }
      if (jobs.includes('town')) {
        await measure({ side: 'voxyard', job: 'town', variant: 'cli' }, o.warmup, async () => vx.townCli(o.voxyard, ops))
      }
    }
  } finally {
    if (bot) bot.quit()
    await sleep(500)
    if (srv) await srv.stop()
    report(meta)
  }
}

function report (meta) {
  const summary = summarize(results)
  fs.writeFileSync(path.join(o.out, 'summary.json'), JSON.stringify({ meta, summary }, null, 2))
  console.log(JSON.stringify(summary, null, 2))
}

function summarize (rs) {
  const groups = new Map()
  for (const r of rs) {
    const key = [r.side, r.job, r.variant, r.mode || ''].filter(Boolean).join(' | ')
    if (!groups.has(key)) groups.set(key, [])
    groups.get(key).push(r)
  }
  const out = {}
  for (const [key, list] of groups) {
    const good = list.filter(r => r.ok)
    const g = { runs: list.length, ok: good.length }
    for (const f of ['total_ms', 'build_ms', 'walk_ms', 'send_ms']) {
      const v = good.map(r => r[f]).filter(x => typeof x === 'number')
      if (v.length) g[f] = stat(v)
    }
    for (const f of ['blocks', 'changes', 'positions']) if (good.length && good[0][f] !== undefined) g[f] = good[0][f]
    const errs = list.filter(r => !r.ok).map(r => r.error)
    if (errs.length) g.errors = errs.slice(0, 3)
    out[key] = g
  }
  return out
}

main().catch(e => {
  console.error(e)
  process.exit(1)
})
