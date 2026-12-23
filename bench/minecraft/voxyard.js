const fs = require('fs')
const os = require('os')
const path = require('path')
const zlib = require('zlib')
const { spawn, spawnSync } = require('child_process')
const { COTTAGE, LAYOUT, TOWN_GROUND, TOWN_STAND, finalState, cottageCells, placementOrder, now } = require('./lib')

const GROUND = 50
const AT = [LAYOUT.at.x, GROUND + 1, LAYOUT.at.z]
const INSIDE = [LAYOUT.inside.x, GROUND + 2, LAYOUT.inside.z]

function tmp (tag) {
  return path.join(os.tmpdir(), `voxyard-mc-bench-${process.pid}-${Date.now()}-${tag}`)
}

function run (bin, args) {
  const r = spawnSync(bin, args, { encoding: 'utf8', maxBuffer: 1 << 28 })
  if (r.error) throw r.error
  if (r.status !== 0) throw new Error(`voxyard ${args[0]} failed: ${(r.stdout + r.stderr).slice(-600)}`)
  return r.stdout
}

function timedAct (bin, ground, actions) {
  const w = tmp('cli.vxy')
  try {
    run(bin, ['new', w, '--flat', String(ground)])
    const t0 = now()
    run(bin, ['act', w, ...actions])
    const ms = now() - t0
    return { ms, world: JSON.parse(fs.readFileSync(w, 'utf8')) }
  } finally {
    fs.rmSync(w, { force: true })
  }
}

function cottageCli (bin, walk) {
  const actions = [`build ${COTTAGE} at ${AT.join(' ')}`]
  if (walk) actions.push(`goto ${INSIDE.join(' ')}`)
  const r = timedAct(bin, GROUND, actions)
  const blocks = r.world.steps.reduce((n, s) => n + s.set.length, 0)
  return walk ? { total_ms: r.ms, blocks } : { build_ms: r.ms, total_ms: r.ms, blocks }
}

function townCli (bin, ops) {
  const actions = [`tp ${TOWN_STAND[0]} ${TOWN_GROUND + 1} ${TOWN_STAND[1]}`]
  for (const c of ops) actions.push(`fill ${c.x} ${c.y} ${c.z} ${c.x} ${c.y} ${c.z} ${c.block}`)
  const r = timedAct(bin, TOWN_GROUND, actions)
  const got = new Map()
  for (const s of r.world.steps) for (const [x, y, z, b] of s.set) got.set(`${x},${y},${z}`, b)
  const wrong = finalState(ops).filter(c => (got.get(`${c.x},${c.y},${c.z}`) || 'air') !== c.block)
  if (wrong.length) throw new Error(`voxyard replay differs in ${wrong.length} positions`)
  return { build_ms: r.ms, total_ms: r.ms, changes: ops.length, positions: finalState(ops).length }
}

function cottagePlace (bin, perCall) {
  const { cells } = cottageCells(null, { ground: GROUND })
  const actions = placementOrder(cells, GROUND).map(c => `place ${c.block} ${c.x} ${c.y} ${c.z}`)
  const w = tmp('place.vxy')
  try {
    run(bin, ['new', w, '--flat', String(GROUND)])
    const t0 = now()
    if (perCall) {
      for (const a of actions) run(bin, ['act', w, a])
    } else {
      run(bin, ['act', w, ...actions])
    }
    const ms = now() - t0
    const got = new Map()
    for (const s of JSON.parse(fs.readFileSync(w, 'utf8')).steps) for (const [x, y, z, b] of s.set) got.set(`${x},${y},${z}`, b)
    const wrong = cells.filter(c => got.get(`${c.x},${c.y},${c.z}`) !== c.block)
    if (wrong.length) throw new Error(`voxyard place differs in ${wrong.length} positions`)
    return { build_ms: ms, total_ms: ms, blocks: cells.length, placements: actions.length }
  } finally {
    fs.rmSync(w, { force: true })
  }
}

function startup (bin) {
  const w = tmp('start.vxy')
  try {
    const t0 = now()
    run(bin, ['new', w])
    run(bin, ['observe', w])
    return { total_ms: now() - t0 }
  } finally {
    fs.rmSync(w, { force: true })
  }
}

class Mcp {
  constructor (bin, world) {
    this.proc = spawn(bin, ['mcp', world], { stdio: ['pipe', 'pipe', 'inherit'] })
    this.buf = ''
    this.pending = new Map()
    this.next = 0
    this.proc.stdout.on('data', d => {
      this.buf += d.toString()
      let i
      while ((i = this.buf.indexOf('\n')) >= 0) {
        const line = this.buf.slice(0, i)
        this.buf = this.buf.slice(i + 1)
        if (!line.trim()) continue
        const m = JSON.parse(line)
        const p = this.pending.get(m.id)
        if (p) {
          this.pending.delete(m.id)
          p(m)
        }
      }
    })
  }

  rpc (method, params) {
    const id = ++this.next
    return new Promise(resolve => {
      this.pending.set(id, resolve)
      this.proc.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n')
    })
  }

  async init () {
    await this.rpc('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'mc-bench', version: '0' } })
    this.proc.stdin.write(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' }) + '\n')
  }

  async call (name, args) {
    const t = now()
    const m = await this.rpc('tools/call', { name, arguments: args })
    const ms = now() - t
    const text = ((m.result || {}).content || []).filter(c => c.type === 'text').map(c => c.text).join('')
    if (m.error || (m.result && m.result.isError)) throw new Error(`${name} failed: ${text || JSON.stringify(m.error)}`)
    return { ms, text }
  }

  close () {
    this.proc.stdin.end()
    return new Promise(resolve => this.proc.on('exit', resolve))
  }
}

async function cottageMcp (bin) {
  const w = tmp('mcp.vxy')
  const m = new Mcp(bin, w)
  try {
    await m.init()
    await m.call('new_world', { flat: GROUND, path: w })
    const t0 = now()
    const b = await m.call('build', { blueprint: COTTAGE, at: AT })
    const g = await m.call('act', { actions: `goto ${INSIDE.join(' ')}` })
    const total = now() - t0
    if (!g.text.includes(`agent at (${INSIDE.join(',')})`)) throw new Error(`not inside: ${g.text}`)
    return { total_ms: total, build_ms: b.ms, walk_ms: g.ms }
  } finally {
    await m.close()
    fs.rmSync(w, { force: true })
  }
}

function version (bin) {
  return run(bin, ['version']).trim()
}

module.exports = { cottageCli, cottageMcp, cottagePlace, townCli, startup, version }
