const fs = require('fs')
const path = require('path')
const os = require('os')
const zlib = require('zlib')
const { performance } = require('perf_hooks')

const REPO = path.resolve(__dirname, '..', '..')
const COTTAGE = path.join(REPO, 'demo', 'cottage.json')

const MC_BLOCK = {
  planks: 'oak_planks',
  thatch: 'hay_block',
  glass: 'glass',
  door: 'oak_door',
  torch: 'torch',
  rubble: 'cobblestone',
  stone: 'stone'
}

const TOWN = path.join(__dirname, 'town.vxy.gz')
const TOWN_GROUND = 38
const TOWN_STAND = [-40, -45]
const TOWN_SWAP = { door: 'planks', ladder: 'planks', water: 'glass', gravel: 'rubble' }
const TOWN_MC = {
  air: 'air',
  soil: 'dirt',
  turf: 'moss_block',
  stone: 'stone',
  rubble: 'cobblestone',
  trunk: 'oak_log',
  planks: 'oak_planks',
  glass: 'glass',
  brick: 'bricks',
  thatch: 'hay_block',
  slate: 'deepslate',
  marble: 'smooth_quartz',
  cloth_white: 'white_wool',
  cloth_red: 'red_wool',
  cloth_blue: 'blue_wool',
  lamp: 'sea_lantern'
}

const LAYOUT = {
  ground: 199,
  start: { x: 0, z: 0 },
  at: { x: 2, z: 2 },
  inside: { x: 6, z: 6 },
  door: { x: 6, z: 9 },
  front: { x: 6, z: 11 },
  pad: { x1: -8, z1: -8, x2: 23, z2: 23 }
}

function parseArgs (argv, defaults) {
  const o = { ...defaults }
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i]
    if (!a.startsWith('--')) continue
    const k = a.slice(2)
    const v = argv[i + 1]
    if (v === undefined || v.startsWith('--')) {
      o[k] = true
    } else {
      o[k] = v !== '' && !isNaN(Number(v)) ? Number(v) : v
      i++
    }
  }
  return o
}

function stat (values) {
  const s = values.filter(Number.isFinite).slice().sort((a, b) => a - b)
  const n = s.length
  if (!n) return { n: 0, median: null, min: null, max: null, p90: null }
  const median = n % 2 ? s[(n - 1) / 2] : (s[n / 2 - 1] + s[n / 2]) / 2
  return { n, median, min: s[0], max: s[n - 1], p90: s[Math.min(n - 1, Math.floor(n * 0.9))] }
}

function now () {
  return performance.now()
}

function sleep (ms) {
  return new Promise(resolve => setTimeout(resolve, ms))
}

function withTimeout (p, ms, what) {
  let t
  return Promise.race([
    p.finally(() => clearTimeout(t)),
    new Promise((resolve, reject) => { t = setTimeout(() => reject(new Error(`${what} timed out after ${ms} ms`)), ms) })
  ])
}

function cottageCells (file, site) {
  const ground = site.ground
  const ox = site.ox || 0
  const oz = site.oz || 0
  const bp = JSON.parse(fs.readFileSync(file || COTTAGE, 'utf8'))
  const cells = []
  const air = []
  bp.layers.forEach((layer, dy) => layer.forEach((row, dz) => [...row].forEach((ch, dx) => {
    if (ch === ' ' || ch === '?') return
    const pos = { x: ox + LAYOUT.at.x + dx, y: ground + 1 + dy, z: oz + LAYOUT.at.z + dz }
    if (ch === '.') {
      air.push(pos)
      return
    }
    const name = bp.palette[ch]
    if (!MC_BLOCK[name]) throw new Error(`no Minecraft block for ${name}`)
    cells.push({ ...pos, block: name, mc: MC_BLOCK[name] })
  })))
  const key = c => `${c.x},${c.y},${c.z}`
  const byKey = new Map(cells.map(c => [key(c), c]))
  for (const c of cells) {
    if (c.block !== 'door') continue
    const below = byKey.get(key({ x: c.x, y: c.y - 1, z: c.z }))
    c.half = below && below.block === 'door' ? 'upper' : 'lower'
  }
  return { name: bp.name, cells, air }
}

function placementOrder (cells, ground) {
  const key = (x, y, z) => `${x},${y},${z}`
  const solid = new Set()
  const todo = cells.filter(c => !(c.block === 'door' && c.half === 'upper'))
  const placed = []
  const faces = [[0, -1, 0], [0, 1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]]
  const supported = c => faces.find(([fx, fy, fz]) => {
    const y = c.y + fy
    return y <= ground || solid.has(key(c.x + fx, y, c.z + fz))
  })
  let rest = todo.slice().sort((a, b) => a.y - b.y || a.z - b.z || a.x - b.x)
  while (rest.length) {
    const minY = Math.min(...rest.map(c => c.y))
    const layer = rest.filter(c => c.y === minY)
    let progressed = false
    for (const c of layer) {
      if (c.block === 'torch' || c.block === 'door') {
        if (!(c.y - 1 <= ground || solid.has(key(c.x, c.y - 1, c.z)))) continue
        placed.push({ ...c, face: [0, 1, 0] })
      } else {
        const f = supported(c)
        if (!f) continue
        placed.push({ ...c, face: [-f[0], -f[1], -f[2]], ref: [c.x + f[0], c.y + f[1], c.z + f[2]] })
        solid.add(key(c.x, c.y, c.z))
      }
      if (c.block === 'door') solid.add(key(c.x, c.y, c.z))
      rest = rest.filter(r => r !== c)
      progressed = true
    }
    if (!progressed) throw new Error(`cannot order placements: ${rest.length} blocks have no neighbour`)
  }
  for (const p of placed) {
    if (!p.ref) p.ref = [p.x, p.y - 1, p.z]
  }
  return placed
}

function fillRuns (cells) {
  const rows = new Map()
  for (const c of cells) {
    if (c.block === 'door') continue
    const k = `${c.y},${c.z}`
    if (!rows.has(k)) rows.set(k, [])
    rows.get(k).push(c)
  }
  const runs = []
  for (const list of rows.values()) {
    list.sort((a, b) => a.x - b.x)
    let start = list[0]
    let prev = list[0]
    for (let i = 1; i <= list.length; i++) {
      const c = list[i]
      if (c && c.x === prev.x + 1 && c.mc === prev.mc) {
        prev = c
        continue
      }
      runs.push({ x1: start.x, x2: prev.x, y: start.y, z: start.z, mc: start.mc })
      start = c
      prev = c
    }
  }
  return runs
}

function townOps (limit) {
  const raw = fs.readFileSync(TOWN)
  const world = JSON.parse(zlib.gunzipSync(raw))
  const ops = world.steps.flatMap(s => s.set).map(([x, y, z, name]) => {
    const block = TOWN_SWAP[name] || name
    if (!TOWN_MC[block]) throw new Error(`no Minecraft block for ${block}`)
    return { x, y, z, block, mc: TOWN_MC[block] }
  })
  return limit ? ops.slice(0, limit) : ops
}

function finalState (ops) {
  const m = new Map()
  for (const c of ops) m.set(`${c.x},${c.y},${c.z}`, c)
  return [...m.values()]
}

function machine () {
  const cpus = os.cpus()
  return {
    host: os.hostname(),
    cpu: cpus.length ? cpus[0].model : 'unknown',
    logical_cpus: cpus.length,
    load: os.loadavg().map(v => Math.round(v * 100) / 100),
    node: process.version,
    platform: `${os.type()} ${os.release()}`
  }
}

function logTo (file) {
  fs.mkdirSync(path.dirname(file), { recursive: true })
  return rec => fs.appendFileSync(file, JSON.stringify({ t: new Date().toISOString(), ...rec }) + '\n')
}

module.exports = { REPO, COTTAGE, TOWN_GROUND, TOWN_STAND, townOps, finalState, MC_BLOCK, LAYOUT, parseArgs, stat, now, sleep, withTimeout, cottageCells, placementOrder, fillRuns, machine, logTo }
