const mineflayer = require('mineflayer')
const { pathfinder, Movements, goals } = require('mineflayer-pathfinder')
const { Vec3 } = require('vec3')
const { LAYOUT, TOWN_GROUND, TOWN_STAND, finalState, now, sleep, withTimeout, cottageCells, placementOrder, fillRuns } = require('./lib')

async function connect (o, name) {
  const bot = mineflayer.createBot({ host: o.host, port: o.port, username: name, version: o.version || false, auth: 'offline', hideErrors: true, checkTimeoutInterval: 600000 })
  bot.loadPlugin(pathfinder)
  await withTimeout(new Promise((resolve, reject) => {
    bot.once('spawn', resolve)
    bot.once('error', reject)
    bot.once('kicked', r => reject(new Error('kicked: ' + (typeof r === 'string' ? r : JSON.stringify(r)))))
    bot.once('end', r => reject(new Error('connection ended: ' + r)))
  }), 120000, `${name} join`)
  bot.on('error', () => {})
  bot.on('kicked', r => { bot.kickReason = typeof r === 'string' ? r : JSON.stringify(r) })
  return bot
}

function blockName (bot, c) {
  const b = bot.blockAt(new Vec3(c.x, c.y, c.z))
  return b ? b.name : null
}

function waitBlocks (bot, targets, ms) {
  const key = p => `${p.x},${p.y},${p.z}`
  const pending = new Map(targets.filter(c => blockName(bot, c) !== c.mc).map(c => [key(c), c]))
  if (!pending.size) return Promise.resolve()
  let stop
  return withTimeout(new Promise(resolve => {
    const done = () => {
      if (pending.size) return
      stop()
      resolve()
    }
    const one = (before, after) => {
      if (!after) return
      const k = key(after.position)
      const c = pending.get(k)
      if (c && after.name === c.mc) pending.delete(k)
      done()
    }
    const all = () => {
      for (const [k, c] of pending) if (blockName(bot, c) === c.mc) pending.delete(k)
      done()
    }
    const timer = setInterval(all, 250)
    stop = () => {
      clearInterval(timer)
      bot.removeListener('blockUpdate', one)
      bot.removeListener('chunkColumnLoad', all)
    }
    bot.on('blockUpdate', one)
    bot.on('chunkColumnLoad', all)
  }), ms || 60000, 'block confirmation').catch(e => {
    stop()
    const first = pending.values().next().value
    throw new Error(`${e.message}; still wrong: ${pending.size}, first ${first ? `${key(first)} is ${blockName(bot, first)} not ${first.mc}` : 'none'}`)
  })
}

function cell (bot) {
  const p = bot.entity.position
  return { x: Math.floor(p.x), y: Math.floor(p.y + 0.001), z: Math.floor(p.z) }
}

async function settle (bot, ms) {
  const t0 = now()
  while (!bot.entity.onGround && now() - t0 < (ms || 5000)) await sleep(50)
}

async function teleport (bot, x, y, z) {
  bot.chat(`/tp ${bot.username} ${x} ${y} ${z}`)
  await withTimeout(new Promise(resolve => {
    const on = () => {
      const p = bot.entity.position
      if (Math.abs(p.x - x) < 0.6 && Math.abs(p.z - z) < 0.6 && Math.abs(p.y - y) < 2) {
        bot.removeListener('forcedMove', on)
        clearInterval(t)
        resolve()
      }
    }
    const t = setInterval(on, 50)
    bot.on('forcedMove', on)
  }), 20000, 'teleport')
  await settle(bot)
}

function site (bot) {
  const p = bot.spawnPoint || bot.entity.position
  return { ox: Math.floor(p.x), oz: Math.floor(p.z), ground: LAYOUT.ground }
}

function at (s, rel, dy) {
  return { x: s.ox + rel.x, y: s.ground + (dy || 0), z: s.oz + rel.z }
}

async function prepareSite (bot, s) {
  const p = LAYOUT.pad
  const g = s.ground
  const x1 = s.ox + p.x1
  const x2 = s.ox + p.x2
  const z1 = s.oz + p.z1
  const z2 = s.oz + p.z2
  bot.chat(`/fill ${x1} ${g} ${z1} ${x2} ${g} ${z2} stone`)
  bot.chat(`/fill ${x1} ${g + 1} ${z1} ${x2} ${g + 8} ${z2} air`)
  bot.chat(`/fill ${x1} ${g + 9} ${z1} ${x2} ${g + 16} ${z2} air`)
  const st = at(s, LAYOUT.start, 1)
  await teleport(bot, st.x + 0.5, st.y, st.z + 0.5)
  const probe = []
  for (const x of [x1, x2]) for (const z of [z1, z2]) probe.push({ x, y: g, z, mc: 'stone' })
  const { cells, air } = cottageCells(null, s)
  for (const c of cells.concat(air)) probe.push({ x: c.x, y: c.y, z: c.z, mc: 'air' })
  await waitBlocks(bot, probe, 60000)
  await settle(bot)
  const c = cell(bot)
  if (c.x !== st.x || c.z !== st.z || c.y !== st.y) throw new Error(`bot is at ${JSON.stringify(c)}, expected ${JSON.stringify(st)}`)
}

function movements (bot, doors) {
  const m = new Movements(bot)
  m.canDig = false
  m.allow1by1towers = false
  m.allowParkour = false
  m.scafoldingBlocks = []
  m.canOpenDoors = !!doors
  bot.pathfinder.setMovements(m)
  return m
}

async function stock (bot, names) {
  const Item = require('prismarine-item')(bot.registry)
  for (let i = 0; i < names.length; i++) {
    const id = bot.registry.itemsByName[names[i]].id
    await bot.creative.setInventorySlot(36 + i, new Item(id, 64))
  }
  await sleep(300)
}

async function walkStraight (bot, x, y, z, ms) {
  const target = new Vec3(x + 0.5, y, z + 0.5)
  const t0 = now()
  try {
    for (;;) {
      const p = bot.entity.position
      const d = Math.hypot(target.x - p.x, target.z - p.z)
      if (d < 0.35 && Math.floor(p.y + 0.001) === y) break
      if (now() - t0 > (ms || 15000)) throw new Error(`walk to ${x},${y},${z} timed out at ${p}`)
      await bot.look(Math.atan2(-(target.x - p.x), -(target.z - p.z)), 0, true)
      bot.setControlState('forward', true)
      const ahead = bot.blockAt(p.offset(-Math.sin(bot.entity.yaw) * 0.8, 0, -Math.cos(bot.entity.yaw) * 0.8))
      bot.setControlState('jump', !!(ahead && ahead.boundingBox === 'block' && bot.entity.onGround))
      await new Promise(resolve => bot.once('physicsTick', resolve))
    }
  } finally {
    bot.clearControlStates()
  }
  await settle(bot)
}

async function walkIn (bot, s) {
  const inside = at(s, LAYOUT.inside, 2)
  const door = at(s, LAYOUT.door, 2)
  const front = at(s, LAYOUT.front, 1)
  movements(bot, false)
  await bot.pathfinder.goto(new goals.GoalBlock(front.x, front.y, front.z))
  const d = bot.blockAt(new Vec3(door.x, door.y, door.z))
  if (d && d.name.endsWith('_door') && !d.getProperties().open) {
    await bot.activateBlock(d)
    await withTimeout((async () => {
      while (!bot.blockAt(new Vec3(door.x, door.y, door.z)).getProperties().open) await sleep(5)
    })(), 5000, 'door open')
  }
  await walkStraight(bot, front.x, front.y, front.z - 1)
  await walkStraight(bot, door.x, door.y, door.z)
  await walkStraight(bot, inside.x, inside.y, inside.z)
  const c = cell(bot)
  if (c.x !== inside.x || c.y !== inside.y || c.z !== inside.z) throw new Error(`bot ended at ${JSON.stringify(c)}, not inside at ${JSON.stringify(inside)}`)
}

async function cottage (bot, s, variant) {
  const { cells } = cottageCells(null, s)
  const doorState = half => `oak_door[half=${half},facing=north,hinge=left,open=false]`
  let commands = 0
  let placements = 0
  if (variant === 'place') {
    const order = placementOrder(cells, s.ground)
    await stock(bot, [...new Set(order.map(c => c.mc))])
    const home = bot.entity.position.clone()
    const t0 = now()
    bot.creative.startFlying()
    for (const c of order) {
      const eye = bot.entity.position.offset(0, 1.62, 0)
      const far = eye.distanceTo(new Vec3(c.x + 0.5, c.y + 0.5, c.z + 0.5)) > 4.2
      if (c.block === 'door') await bot.creative.flyTo(new Vec3(c.x + 0.5, c.y + 2, c.z + 2.5))
      else if (far || bot.entity.position.y < c.y + 1.9) await bot.creative.flyTo(new Vec3(c.x + 0.5, c.y + 2, c.z + 0.5))
      const item = bot.inventory.items().find(it => it.name === c.mc)
      await bot.equip(item, 'hand')
      await bot.placeBlock(bot.blockAt(new Vec3(...c.ref)), new Vec3(...c.face))
      placements++
    }
    await waitBlocks(bot, cells, 10000)
    const t1 = now()
    bot.creative.stopFlying()
    await teleport(bot, home.x, home.y, home.z)
    const t2 = now()
    await walkIn(bot, s, 'walk')
    const t3 = now()
    return { build_ms: t1 - t0, walk_ms: t3 - t2, total_ms: t1 - t0 + t3 - t2, blocks: cells.length, placements }
  }
  const t0 = now()
  if (variant === 'fill') {
    for (const r of fillRuns(cells)) {
      bot.chat(r.x1 === r.x2 ? `/setblock ${r.x1} ${r.y} ${r.z} ${r.mc}` : `/fill ${r.x1} ${r.y} ${r.z} ${r.x2} ${r.y} ${r.z} ${r.mc}`)
      commands++
    }
    for (const c of cells.filter(c => c.block === 'door')) {
      bot.chat(`/setblock ${c.x} ${c.y} ${c.z} ${doorState(c.half)}`)
      commands++
    }
  } else {
    for (const c of cells) {
      bot.chat(`/setblock ${c.x} ${c.y} ${c.z} ${c.block === 'door' ? doorState(c.half) : c.mc}`)
      commands++
    }
  }
  await waitBlocks(bot, cells, 60000)
  const t1 = now()
  await walkIn(bot, s)
  const t2 = now()
  return { build_ms: t1 - t0, walk_ms: t2 - t1, total_ms: t2 - t0, blocks: cells.length, commands }
}

const TOWN_Y = 200
const TOWN_DX = 160

function townSite (s, ops) {
  const range = k => [Math.min(...ops.map(c => c[k])), Math.max(...ops.map(c => c[k]))]
  const [x1, x2] = range('x')
  const [y1, y2] = range('y')
  const [z1, z2] = range('z')
  const dx = s.ox + TOWN_DX
  const dz = s.oz
  const dy = TOWN_Y - (TOWN_GROUND + 1)
  return {
    cells: ops.map(c => ({ ...c, x: c.x + dx, y: c.y + dy, z: c.z + dz })),
    lo: [x1 + dx, y1 + dy, z1 + dz],
    hi: [x2 + dx, y2 + dy, z2 + dz],
    stand: [TOWN_STAND[0] + dx, TOWN_Y, TOWN_STAND[1] + dz]
  }
}

async function prepareTown (bot, t) {
  const [x, y, z] = t.stand
  bot.chat(`/tp ${bot.username} ${x + 0.5} ${y + 40} ${z + 0.5}`)
  const corners = []
  for (const cx of [t.lo[0], t.hi[0]]) for (const cz of [t.lo[2], t.hi[2]]) corners.push({ x: cx, z: cz })
  await withTimeout((async () => {
    while (!corners.every(c => bot.blockAt(new Vec3(c.x, TOWN_Y, c.z)))) await sleep(100)
  })(), 120000, 'town chunks')
  bot.chat(`/fill ${x - 1} ${y - 1} ${z - 1} ${x + 1} ${y - 1} ${z + 1} stone`)
  await teleport(bot, x + 0.5, y, z + 0.5)
  for (let ax = t.lo[0]; ax <= t.hi[0]; ax += 32) {
    for (let ay = t.lo[1]; ay <= t.hi[1]; ay += 32) {
      for (let az = t.lo[2]; az <= t.hi[2]; az += 32) {
        bot.chat(`/fill ${ax} ${ay} ${az} ${Math.min(ax + 31, t.hi[0])} ${Math.min(ay + 31, t.hi[1])} ${Math.min(az + 31, t.hi[2])} air`)
      }
    }
  }
  bot.chat(`/setblock ${x} ${y + 3} ${z} air`)
  await waitBlocks(bot, finalState(t.cells).map(c => ({ ...c, mc: 'air' })), 120000)
  await sleep(1000)
}

async function town (bot, t) {
  const final = finalState(t.cells)
  const [x, y, z] = t.stand
  const mark = { x, y: y + 3, z, mc: 'diamond_block' }
  const t0 = now()
  for (const c of t.cells) bot.chat(`/setblock ${c.x} ${c.y} ${c.z} ${c.mc}`)
  bot.chat(`/setblock ${mark.x} ${mark.y} ${mark.z} ${mark.mc}`)
  const sent = now()
  await waitBlocks(bot, [mark], 1200000)
  await waitBlocks(bot, final, 60000)
  const t1 = now()
  return { build_ms: t1 - t0, total_ms: t1 - t0, send_ms: sent - t0, changes: t.cells.length, positions: final.length }
}

module.exports = { connect, waitBlocks, prepareSite, site, cottage, townSite, prepareTown, town }
