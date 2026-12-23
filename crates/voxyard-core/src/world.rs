use crate::agent::Agent;
use crate::block::*;
use crate::terrain::{self, cidx, CS, HEIGHT};
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
pub struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(5) ^ b as u64).wrapping_mul(0x517cc1b727220a95);
        }
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517cc1b727220a95);
    }
}
pub type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;
pub type FxSet<K> = HashSet<K, BuildHasherDefault<Fx>>;

const CVOL: usize = (CS * CS * HEIGHT) as usize;

#[derive(Clone)]
pub struct Chunk {
    pub blocks: Box<[u8]>,
    pub placed: Box<[u64]>,
}

impl Chunk {
    fn new(seed: u64, flat: Option<i32>, cx: i32, cz: i32) -> Chunk {
        let mut blocks = vec![0u8; CVOL].into_boxed_slice();
        match flat {
            Some(g) => terrain::gen_chunk_flat(g, &mut blocks),
            None => terrain::gen_chunk(seed, cx, cz, &mut blocks),
        }
        Chunk { blocks, placed: vec![0u64; CVOL / 64].into_boxed_slice() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Creative,
    Survival,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Creative => "creative",
            Mode::Survival => "survival",
        }
    }
    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "creative" | "c" => Some(Mode::Creative),
            "survival" | "s" => Some(Mode::Survival),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub pos: [i32; 3],
    pub old: Block,
    pub new: Block,
    pub placed: bool,
    pub old_placed: bool,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub tick: u64,
    pub agent: usize,
    pub action: String,
    pub pos: [i32; 3],
    pub changes: Vec<Change>,
}

#[derive(Clone)]
pub struct World {
    pub seed: u64,
    pub flat: Option<i32>,
    pub mode: Mode,
    pub tick: u64,
    chunks: FxMap<u64, Box<Chunk>>,
    pub agents: Vec<Agent>,
    pub log: Vec<Step>,
    recording: Option<Step>,
    pub falling: Vec<[i32; 3]>,
}

#[inline]
fn ckey(cx: i32, cz: i32) -> u64 {
    ((cx as u32 as u64) << 32) | cz as u32 as u64
}

impl World {
    pub fn new(seed: u64, mode: Mode) -> World {
        let mut w = World::empty(seed, mode);
        let sp = terrain::spawn_point(seed);
        w.agents.push(Agent::new("a", sp));
        w.ensure_around(sp[0], sp[2], 2);
        w.agents[0].on_ground = solid(w.get(sp[0], sp[1] - 1, sp[2]));
        w
    }

    pub fn empty(seed: u64, mode: Mode) -> World {
        World { seed, flat: None, mode, tick: 0, chunks: FxMap::default(), agents: Vec::new(), log: Vec::new(), recording: None, falling: Vec::new() }
    }

    pub fn new_flat(ground: i32, mode: Mode) -> World {
        let mut w = World::empty(0, mode);
        w.flat = Some(ground.clamp(2, HEIGHT - 8));
        w.agents.push(Agent::new("a", [0, ground + 1, 0]));
        w.ensure_around(0, 0, 2);
        w.agents[0].on_ground = true;
        w
    }

    pub fn spawn_cell(&self) -> [i32; 3] {
        match self.flat {
            Some(g) => [0, g + 1, 0],
            None => terrain::spawn_point(self.seed),
        }
    }

    pub fn agent_index(&self, name: &str) -> Option<usize> {
        self.agents.iter().position(|a| a.name == name).or_else(|| self.agents.iter().position(|a| a.name.eq_ignore_ascii_case(name)))
    }

    pub fn agent_names(&self) -> String {
        self.agents.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    pub fn no_agent(&self, name: &str) -> String {
        format!("no agent '{}' (agents: {}); acting as '{}' adds it next to the spawn point", name, self.agent_names(), name)
    }

    pub fn join_agent(&mut self, name: &str) -> Result<usize, String> {
        if name.is_empty() || name.len() > 24 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err(format!("agent name '{}' must be 1 to 24 letters, digits, '_' or '-'", name));
        }
        if self.agent_index(name).is_some() {
            return Err(format!("agent '{}' already exists", name));
        }
        let sp = self.spawn_cell();
        self.ensure_around(sp[0], sp[2], 1);
        let order = (0..=288).flat_map(|d2| (-12..=12).flat_map(move |dz| (-12..=12).filter(move |dx: &i32| dx * dx + dz * dz == d2).map(move |dx| (d2, dz, dx))));
        let taken = |w: &World, c: [i32; 3]| {
            w.agents.iter().any(|a| {
                let (mn, mx) = a.aabb();
                crate::agent::box_hits_block(mn, mx, c) || crate::agent::box_hits_block(mn, mx, [c[0], c[1] + 1, c[2]])
            })
        };
        let spot = order
            .into_iter()
            .find_map(|(_, dz, dx)| {
                let c = crate::nav::column_stand(self, sp[0] + dx, sp[2] + dz, sp[1])?;
                ((c[1] - sp[1]).abs() <= 4 && self.getp(c) != WATER && !taken(self, c)).then_some(c)
            })
            .ok_or("no free place to stand within 12 blocks of the spawn point")?;
        let i = self.agents.len();
        self.agents.push(Agent::new(name, spot));
        crate::agent::refresh_contacts(self, i);
        let outer = self.recording.take();
        self.begin_step(i, &format!("join {}", name));
        self.end_step();
        self.recording = outer;
        Ok(i)
    }

    pub fn act_as(&mut self, name: Option<&str>) -> Result<(usize, Option<String>), String> {
        let name = match name {
            None => return Ok((0, None)),
            Some(n) => n.trim(),
        };
        if let Some(i) = self.agent_index(name) {
            return Ok((i, None));
        }
        let i = self.join_agent(name)?;
        let b = self.agents[i].block();
        Ok((i, Some(format!("new agent {} joined at ({},{},{}) next to the spawn point; agents: {}", self.agents[i].name, b[0], b[1], b[2], self.agent_names()))))
    }

    pub fn base_block(&self, x: i32, y: i32, z: i32) -> Block {
        match self.flat {
            Some(g) => terrain::flat_block(y, g),
            None => terrain::block_at(self.seed, x, y, z),
        }
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn ensure_chunk(&mut self, cx: i32, cz: i32) {
        let (seed, flat) = (self.seed, self.flat);
        self.chunks.entry(ckey(cx, cz)).or_insert_with(|| Box::new(Chunk::new(seed, flat, cx, cz)));
    }

    pub fn ensure_area(&mut self, x0: i32, z0: i32, x1: i32, z1: i32) {
        let (cx0, cx1) = (x0.min(x1).div_euclid(CS), x0.max(x1).div_euclid(CS));
        let (cz0, cz1) = (z0.min(z1).div_euclid(CS), z0.max(z1).div_euclid(CS));
        for cz in cz0..=cz1 {
            for cx in cx0..=cx1 {
                self.ensure_chunk(cx, cz);
            }
        }
    }

    pub fn ensure_around(&mut self, x: i32, z: i32, radius_chunks: i32) {
        let r = radius_chunks * CS;
        self.ensure_area(x - r, z - r, x + r, z + r);
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32, z: i32) -> Block {
        if y < 0 {
            return BEDROCK;
        }
        if y >= HEIGHT {
            return AIR;
        }
        match self.chunks.get(&ckey(x.div_euclid(CS), z.div_euclid(CS))) {
            Some(c) => c.blocks[cidx(x.rem_euclid(CS), y, z.rem_euclid(CS))],
            None => self.base_block(x, y, z),
        }
    }

    #[inline]
    pub fn getp(&self, p: [i32; 3]) -> Block {
        self.get(p[0], p[1], p[2])
    }

    #[inline]
    pub fn is_placed(&self, x: i32, y: i32, z: i32) -> bool {
        if !(0..HEIGHT).contains(&y) {
            return false;
        }
        match self.chunks.get(&ckey(x.div_euclid(CS), z.div_euclid(CS))) {
            Some(c) => {
                let i = cidx(x.rem_euclid(CS), y, z.rem_euclid(CS));
                c.placed[i >> 6] >> (i & 63) & 1 == 1
            }
            None => false,
        }
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, b: Block, placed: bool) -> bool {
        if !(0..HEIGHT).contains(&y) {
            return false;
        }
        let (cx, cz) = (x.div_euclid(CS), z.div_euclid(CS));
        self.ensure_chunk(cx, cz);
        let c = self.chunks.get_mut(&ckey(cx, cz)).unwrap();
        let i = cidx(x.rem_euclid(CS), y, z.rem_euclid(CS));
        let old = c.blocks[i];
        let was = c.placed[i >> 6] >> (i & 63) & 1 == 1;
        let placed = placed && b != AIR;
        if old == b && was == placed {
            return false;
        }
        c.blocks[i] = b;
        if placed {
            c.placed[i >> 6] |= 1 << (i & 63);
        } else {
            c.placed[i >> 6] &= !(1u64 << (i & 63));
        }
        if let Some(r) = self.recording.as_mut() {
            r.changes.push(Change { pos: [x, y, z], old, new: b, placed, old_placed: was });
        }
        if !solid(b) && y + 1 < HEIGHT && has(self.get(x, y + 1, z), FALLS) {
            self.falling.push([x, y + 1, z]);
        }
        if has(b, FALLS) && !solid(self.get(x, y - 1, z)) {
            self.falling.push([x, y, z]);
        }
        true
    }

    pub fn setp(&mut self, p: [i32; 3], b: Block, placed: bool) -> bool {
        self.set(p[0], p[1], p[2], b, placed)
    }

    pub fn begin_step(&mut self, agent: usize, action: &str) {
        let pos = self.agents.get(agent).map(|a| a.pos).unwrap_or([0; 3]);
        self.recording = Some(Step { tick: self.tick, agent, action: action.to_string(), pos, changes: Vec::new() });
    }

    pub fn end_step(&mut self) -> usize {
        if let Some(mut s) = self.recording.take() {
            s.pos = self.agents.get(s.agent).map(|a| a.pos).unwrap_or(s.pos);
            let n = s.changes.len();
            self.log.push(s);
            n
        } else {
            0
        }
    }

    pub fn rewind_to(&mut self, steps: usize) {
        while self.log.len() > steps {
            let st = self.log.pop().unwrap();
            for c in st.changes.iter().rev() {
                self.setp(c.pos, c.old, c.old_placed);
            }
        }
        self.falling.clear();
        let sp = match self.flat {
            Some(g) => [0, g + 1, 0],
            None => terrain::spawn_point(self.seed),
        };
        for i in 0..self.agents.len() {
            let pos = match self.log.iter().rev().find(|s| s.agent == i) {
                Some(s) => s.pos,
                None => Agent::new("a", sp).pos,
            };
            let a = &mut self.agents[i];
            a.pos = pos;
            a.vel = [0; 3];
        }
    }

    pub fn recording(&self) -> bool {
        self.recording.is_some()
    }

    pub fn tick(&mut self) {
        for i in 0..self.agents.len() {
            crate::agent::physics_tick(self, i);
        }
        if !self.falling.is_empty() {
            self.step_falling();
        }
        self.tick += 1;
    }

    fn step_falling(&mut self) {
        let list = std::mem::take(&mut self.falling);
        let mut moved: Vec<[i32; 3]> = Vec::new();
        for p in list {
            let b = self.getp(p);
            if !has(b, FALLS) || p[1] <= 0 {
                continue;
            }
            let below = self.get(p[0], p[1] - 1, p[2]);
            if solid(below) {
                continue;
            }
            let placed = self.is_placed(p[0], p[1], p[2]);
            let fill = if p[1] <= terrain::SEA && below == WATER { WATER } else { AIR };
            self.set(p[0], p[1], p[2], fill, false);
            self.set(p[0], p[1] - 1, p[2], b, placed);
            moved.push([p[0], p[1] - 1, p[2]]);
        }
        for p in moved {
            if !solid(self.get(p[0], p[1] - 1, p[2])) && !self.falling.contains(&p) {
                self.falling.push(p);
            }
        }
    }

    pub fn settle(&mut self, max_ticks: u32) -> u32 {
        let mut n = 0;
        while !self.falling.is_empty() && n < max_ticks {
            self.step_falling();
            self.tick += 1;
            n += 1;
        }
        n
    }

    pub fn surface_y(&self, x: i32, z: i32) -> i32 {
        let mut y = HEIGHT - 1;
        while y > 0 && !solid(self.get(x, y, z)) {
            y -= 1;
        }
        y
    }

    pub fn edit_bounds(&self) -> Option<([i32; 3], [i32; 3])> {
        let mut lo = [i32::MAX; 3];
        let mut hi = [i32::MIN; 3];
        let mut any = false;
        for s in &self.log {
            for c in &s.changes {
                any = true;
                for k in 0..3 {
                    lo[k] = lo[k].min(c.pos[k]);
                    hi[k] = hi[k].max(c.pos[k]);
                }
            }
        }
        if any {
            Some((lo, hi))
        } else {
            None
        }
    }

    pub fn placed_in(&self, lo: [i32; 3], hi: [i32; 3]) -> Vec<[i32; 3]> {
        let mut v = Vec::new();
        for y in lo[1].max(0)..=hi[1].min(HEIGHT - 1) {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    if self.is_placed(x, y, z) {
                        v.push([x, y, z]);
                    }
                }
            }
        }
        v
    }

    pub fn placed_bounds(&self) -> Option<([i32; 3], [i32; 3])> {
        let (lo, hi) = self.edit_bounds()?;
        let pts = self.placed_in(lo, hi);
        if pts.is_empty() {
            return None;
        }
        let mut a = [i32::MAX; 3];
        let mut b = [i32::MIN; 3];
        for p in pts {
            for k in 0..3 {
                a[k] = a[k].min(p[k]);
                b[k] = b[k].max(p[k]);
            }
        }
        Some((a, b))
    }

    pub fn region_hash(&self, lo: [i32; 3], hi: [i32; 3]) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    let v = self.get(x, y, z) as u64 | ((self.is_placed(x, y, z) as u64) << 8);
                    h = (h ^ v).wrapping_mul(0x100000001b3);
                }
            }
        }
        h
    }

    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut eat = |v: u64| h = (h ^ v).wrapping_mul(0x100000001b3);
        eat(self.seed);
        eat(self.flat.map(|g| g as u64 + 1).unwrap_or(0));
        eat(self.tick);
        for a in &self.agents {
            for k in 0..3 {
                eat(a.pos[k] as u32 as u64);
                eat(a.vel[k] as u32 as u64);
            }
            for (i, &c) in a.inv.iter().enumerate() {
                if c > 0 {
                    eat(((i as u64) << 32) | c as u64);
                }
            }
        }
        if let Some((lo, hi)) = self.edit_bounds() {
            eat(self.region_hash([lo[0] - 1, (lo[1] - 1).max(0), lo[2] - 1], [hi[0] + 1, (hi[1] + 1).min(HEIGHT - 1), hi[2] + 1]));
        }
        h
    }
}
