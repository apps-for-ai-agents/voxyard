use crate::block::*;
use crate::world::World;

pub const U: i32 = 1024;
pub const HALF_W: i32 = 300;
pub const TALL: i32 = 1800;
pub const EYE: i32 = 1660;
pub const GRAV: i32 = 80;
pub const JUMP_V: i32 = 430;
pub const WALK: i32 = 220;
pub const SWIM: i32 = 120;
pub const CLIMB_V: i32 = 120;
pub const TERMINAL: i32 = -3900;
pub const INV_SLOTS: usize = 80;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Input {
    pub dx: i32,
    pub dz: i32,
    pub jump: bool,
    pub climb: i32,
}

#[derive(Clone, Debug)]
pub struct Agent {
    pub name: String,
    pub pos: [i32; 3],
    pub vel: [i32; 3],
    pub on_ground: bool,
    pub in_water: bool,
    pub on_ladder: bool,
    pub blocked: bool,
    pub auto_jump: bool,
    pub fall_top: i32,
    pub last_fall: i32,
    pub input: Input,
    pub inv: Vec<u32>,
}

impl Agent {
    pub fn new(name: &str, block: [i32; 3]) -> Agent {
        Agent {
            name: name.to_string(),
            pos: [block[0] * U + U / 2, block[1] * U, block[2] * U + U / 2],
            vel: [0; 3],
            on_ground: false,
            in_water: false,
            on_ladder: false,
            blocked: false,
            auto_jump: false,
            fall_top: block[1] * U,
            last_fall: 0,
            input: Input::default(),
            inv: vec![0; INV_SLOTS],
        }
    }
    pub fn block(&self) -> [i32; 3] {
        [self.pos[0].div_euclid(U), (self.pos[1] + 8).div_euclid(U), self.pos[2].div_euclid(U)]
    }
    pub fn posf(&self) -> [f64; 3] {
        [self.pos[0] as f64 / U as f64, self.pos[1] as f64 / U as f64, self.pos[2] as f64 / U as f64]
    }
    pub fn count(&self, it: Item) -> u32 {
        self.inv.get(it as usize).copied().unwrap_or(0)
    }
    pub fn add(&mut self, it: Item, n: u32) {
        if (it as usize) < INV_SLOTS && it != AIR {
            self.inv[it as usize] += n;
        }
    }
    pub fn take(&mut self, it: Item, n: u32) -> bool {
        if self.count(it) >= n {
            self.inv[it as usize] -= n;
            true
        } else {
            false
        }
    }
    pub fn aabb(&self) -> ([i32; 3], [i32; 3]) {
        aabb_at(self.pos)
    }
    pub fn teleport(&mut self, block: [i32; 3]) {
        self.pos = [block[0] * U + U / 2, block[1] * U, block[2] * U + U / 2];
        self.vel = [0; 3];
        self.fall_top = self.pos[1];
    }
}

pub fn aabb_at(p: [i32; 3]) -> ([i32; 3], [i32; 3]) {
    ([p[0] - HALF_W, p[1], p[2] - HALF_W], [p[0] + HALF_W, p[1] + TALL, p[2] + HALF_W])
}

pub fn box_hits_block(mn: [i32; 3], mx: [i32; 3], b: [i32; 3]) -> bool {
    (0..3).all(|k| mn[k] < (b[k] + 1) * U && mx[k] > b[k] * U)
}

#[inline]
fn collides(b: Block) -> bool {
    solid(b)
}

pub fn sweep(w: &World, mn: [i32; 3], mx: [i32; 3], axis: usize, d: i32) -> i32 {
    if d == 0 {
        return 0;
    }
    let (a, b) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let ra = (mn[a].div_euclid(U), (mx[a] - 1).div_euclid(U));
    let rb = (mn[b].div_euclid(U), (mx[b] - 1).div_euclid(U));
    let hit = |k: i32| -> bool {
        for i in ra.0..=ra.1 {
            for j in rb.0..=rb.1 {
                let mut p = [0; 3];
                p[axis] = k;
                p[a] = i;
                p[b] = j;
                if collides(w.getp(p)) {
                    return true;
                }
            }
        }
        false
    };
    if d > 0 {
        let mut k = (mx[axis] - 1).div_euclid(U) + 1;
        while k * U < mx[axis] + d {
            if hit(k) {
                return (k * U - mx[axis]).clamp(0, d);
            }
            k += 1;
        }
        d
    } else {
        let mut k = mn[axis].div_euclid(U) - 1;
        while (k + 1) * U > mn[axis] + d {
            if hit(k) {
                return ((k + 1) * U - mn[axis]).clamp(d, 0);
            }
            k -= 1;
        }
        d
    }
}

pub fn box_free(w: &World, mn: [i32; 3], mx: [i32; 3]) -> bool {
    for y in mn[1].div_euclid(U)..=(mx[1] - 1).div_euclid(U) {
        for z in mn[2].div_euclid(U)..=(mx[2] - 1).div_euclid(U) {
            for x in mn[0].div_euclid(U)..=(mx[0] - 1).div_euclid(U) {
                if collides(w.get(x, y, z)) {
                    return false;
                }
            }
        }
    }
    true
}

pub fn physics_tick(w: &mut World, i: usize) {
    let a = &w.agents[i];
    let mut pos = a.pos;
    let mut vel = a.vel;
    let input = a.input;
    let was_ground = a.on_ground;
    let mut fall_top = a.fall_top;
    let mut last_fall = a.last_fall;
    let auto_jump = a.auto_jump;

    let cx = pos[0].div_euclid(U);
    let cz = pos[2].div_euclid(U);
    let in_water = w.get(cx, (pos[1] + 400).div_euclid(U), cz) == WATER;
    let on_ladder = w.get(cx, (pos[1] + 8).div_euclid(U), cz) == LADDER || w.get(cx, (pos[1] + U).div_euclid(U), cz) == LADDER;

    let speed = if in_water { SWIM } else { WALK };
    vel[0] = input.dx * speed / U;
    vel[2] = input.dz * speed / U;

    if on_ladder {
        vel[1] = if input.jump || input.climb > 0 || (a.blocked && (input.dx != 0 || input.dz != 0)) {
            CLIMB_V
        } else if input.climb < 0 {
            -CLIMB_V
        } else {
            (vel[1] - GRAV).max(-60)
        };
    } else if in_water {
        if input.jump || input.climb > 0 || (a.blocked && (input.dx != 0 || input.dz != 0)) {
            vel[1] = (vel[1] + 70).min(150);
        }
    } else if (input.jump || auto_jump) && was_ground {
        vel[1] = JUMP_V;
    }

    let (mn, mx) = aabb_at(pos);
    let dy = sweep(w, mn, mx, 1, vel[1]);
    pos[1] += dy;
    let on_ground = vel[1] < 0 && dy != vel[1];
    if dy != vel[1] {
        vel[1] = 0;
    }
    let (mn, mx) = aabb_at(pos);
    let dx = sweep(w, mn, mx, 0, vel[0]);
    pos[0] += dx;
    let (mn, mx) = aabb_at(pos);
    let dz = sweep(w, mn, mx, 2, vel[2]);
    pos[2] += dz;
    let blocked = dx != vel[0] || dz != vel[2];

    if on_ladder {
    } else if in_water {
        vel[1] = (vel[1] * 80 / 100 - 16).max(-320);
    } else {
        vel[1] = ((vel[1] - GRAV) * 98 / 100).max(TERMINAL);
    }

    if on_ground || in_water || on_ladder {
        if on_ground && !was_ground {
            last_fall = (fall_top - pos[1]).max(0) / U;
        }
        fall_top = pos[1];
    } else {
        fall_top = fall_top.max(pos[1]);
    }

    let a = &mut w.agents[i];
    a.pos = pos;
    a.vel = vel;
    a.on_ground = on_ground;
    a.in_water = in_water;
    a.on_ladder = on_ladder;
    a.blocked = blocked;
    a.auto_jump = blocked && on_ground && !in_water && !on_ladder;
    a.fall_top = fall_top;
    a.last_fall = last_fall;
}

pub fn refresh_contacts(w: &mut World, i: usize) {
    let a = &w.agents[i];
    let p = a.pos;
    let cx = p[0].div_euclid(U);
    let cz = p[2].div_euclid(U);
    let in_water = w.get(cx, (p[1] + 400).div_euclid(U), cz) == WATER;
    let on_ladder = w.get(cx, (p[1] + 8).div_euclid(U), cz) == LADDER || w.get(cx, (p[1] + U).div_euclid(U), cz) == LADDER;
    let (mn, mx) = aabb_at(p);
    let on_ground = a.vel[1] <= 0 && sweep(w, mn, mx, 1, -1) == 0;
    let a = &mut w.agents[i];
    a.in_water = in_water;
    a.on_ladder = on_ladder;
    a.on_ground = on_ground;
}

pub fn isqrt(v: i64) -> i64 {
    if v <= 0 {
        return 0;
    }
    let mut x = (v as f64).sqrt() as i64;
    while x * x > v {
        x -= 1;
    }
    while (x + 1) * (x + 1) <= v {
        x += 1;
    }
    x
}

pub fn unit_dir(dx: i64, dz: i64) -> (i32, i32) {
    let l = isqrt(dx * dx + dz * dz);
    if l == 0 {
        return (0, 0);
    }
    ((dx * U as i64 / l) as i32, (dz * U as i64 / l) as i32)
}
