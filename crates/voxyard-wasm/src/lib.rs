use std::cell::RefCell;
use voxyard_core::agent::U;
use voxyard_core::mesh::{self, Mesh};
use voxyard_core::texture::{self, ATLAS_H, ATLAS_W};
use voxyard_core::{save, World};

pub struct Viewer {
    pub world: World,
    pub cur: usize,
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub opaque: Mesh,
    pub trans: Mesh,
    pub bounds: [f32; 6],
}

impl Viewer {
    pub fn from_json(src: &str) -> Result<Viewer, String> {
        let mut world = save::load(src)?;
        let (lo, hi) = mesh::auto_region(&world, 10);
        world.ensure_area(lo[0] - 1, lo[2] - 1, hi[0] + 1, hi[2] + 1);
        let cur = world.log.len();
        let mut v = Viewer { world, cur, lo, hi, opaque: Mesh::new(), trans: Mesh::new(), bounds: [0.0; 6] };
        v.remesh(true);
        Ok(v)
    }

    pub fn seek(&mut self, n: usize) {
        let n = n.min(self.world.log.len());
        while self.cur > n {
            let i = self.cur - 1;
            for j in (0..self.world.log[i].changes.len()).rev() {
                let c = self.world.log[i].changes[j];
                self.world.set(c.pos[0], c.pos[1], c.pos[2], c.old, c.old_placed);
            }
            self.cur -= 1;
        }
        while self.cur < n {
            let i = self.cur;
            for j in 0..self.world.log[i].changes.len() {
                let c = self.world.log[i].changes[j];
                self.world.set(c.pos[0], c.pos[1], c.pos[2], c.new, c.placed);
            }
            self.cur += 1;
        }
        self.world.falling.clear();
    }

    pub fn agent_feet(&self, a: usize) -> [f32; 3] {
        let fixed = if self.cur >= self.world.log.len() {
            self.world.agents[a].pos
        } else {
            let mut p = None;
            for s in self.world.log[..self.cur].iter().rev() {
                if s.agent == a {
                    p = Some(s.pos);
                    break;
                }
            }
            if p.is_none() {
                p = self.world.log.iter().find(|s| s.agent == a).map(|s| s.pos);
            }
            p.unwrap_or(self.world.agents[a].pos)
        };
        let u = U as f32;
        [fixed[0] as f32 / u, fixed[1] as f32 / u, fixed[2] as f32 / u]
    }

    pub fn remesh(&mut self, agents: bool) {
        let rm = mesh::build(&self.world, self.lo, self.hi);
        let (bl, bh) = rm.bounds();
        self.bounds = [bl[0], bl[1], bl[2], bh[0], bh[1], bh[2]];
        self.opaque = rm.opaque;
        self.trans = rm.translucent;
        if agents {
            for a in 0..self.world.agents.len() {
                let p = self.agent_feet(a);
                let inside = p[0] >= self.lo[0] as f32 && p[0] <= self.hi[0] as f32 + 1.0 && p[2] >= self.lo[2] as f32 && p[2] <= self.hi[2] as f32 + 1.0 && p[1] >= self.lo[1] as f32 && p[1] <= self.hi[1] as f32 + 1.0;
                if inside {
                    mesh::agent_figure(&mut self.opaque, p, mesh::agent_color(a));
                }
            }
        }
    }
}

thread_local! {
    static VIEW: RefCell<Option<Viewer>> = const { RefCell::new(None) };
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ATLAS: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn with<R>(d: R, f: impl FnOnce(&mut Viewer) -> R) -> R {
    VIEW.with(|v| match v.borrow_mut().as_mut() {
        Some(v) => f(v),
        None => d,
    })
}

fn put_text(s: &str) -> u32 {
    TEXT.with(|t| {
        let mut t = t.borrow_mut();
        t.clear();
        t.extend_from_slice(s.as_bytes());
        t.len() as u32
    })
}

#[no_mangle]
pub extern "C" fn vx_alloc(n: u32) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n as usize);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub unsafe extern "C" fn vx_free(p: *mut u8, n: u32) {
    if !p.is_null() {
        drop(Vec::from_raw_parts(p, 0, n as usize));
    }
}

#[no_mangle]
pub unsafe extern "C" fn vx_load(p: *const u8, n: u32) -> i32 {
    let bytes = std::slice::from_raw_parts(p, n as usize);
    let src = String::from_utf8_lossy(bytes);
    match Viewer::from_json(&src) {
        Ok(v) => {
            let steps = v.world.log.len() as i32;
            VIEW.with(|s| *s.borrow_mut() = Some(v));
            steps
        }
        Err(e) => {
            put_text(&e);
            -1
        }
    }
}

#[no_mangle]
pub extern "C" fn vx_steps() -> u32 {
    with(0, |v| v.world.log.len() as u32)
}

#[no_mangle]
pub extern "C" fn vx_cur() -> u32 {
    with(0, |v| v.cur as u32)
}

#[no_mangle]
pub extern "C" fn vx_seek(n: u32) -> u32 {
    with(0, |v| {
        v.seek(n as usize);
        v.cur as u32
    })
}

#[no_mangle]
pub extern "C" fn vx_action(i: u32) -> u32 {
    let s = with(String::new(), |v| v.world.log.get(i as usize).map(|s| s.action.clone()).unwrap_or_default());
    put_text(&s)
}

#[no_mangle]
pub extern "C" fn vx_step_agent(i: u32) -> i32 {
    with(-1, |v| v.world.log.get(i as usize).map(|s| s.agent as i32).unwrap_or(-1))
}

#[no_mangle]
pub extern "C" fn vx_step_changes(i: u32) -> u32 {
    with(0, |v| v.world.log.get(i as usize).map(|s| s.changes.len() as u32).unwrap_or(0))
}

#[no_mangle]
pub extern "C" fn vx_agents() -> u32 {
    with(0, |v| v.world.agents.len() as u32)
}

#[no_mangle]
pub extern "C" fn vx_agent_name(i: u32) -> u32 {
    let s = with(String::new(), |v| v.world.agents.get(i as usize).map(|a| a.name.clone()).unwrap_or_default());
    put_text(&s)
}

#[no_mangle]
pub extern "C" fn vx_seed_lo() -> u32 {
    with(0, |v| v.world.seed as u32)
}

#[no_mangle]
pub extern "C" fn vx_seed_hi() -> u32 {
    with(0, |v| (v.world.seed >> 32) as u32)
}

#[no_mangle]
pub extern "C" fn vx_text() -> *const u8 {
    TEXT.with(|t| t.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn vx_text_len() -> u32 {
    TEXT.with(|t| t.borrow().len() as u32)
}

#[no_mangle]
pub extern "C" fn vx_region(k: u32) -> i32 {
    with(0, |v| match k {
        0..=2 => v.lo[k as usize],
        3..=5 => v.hi[k as usize - 3],
        _ => 0,
    })
}

#[no_mangle]
pub extern "C" fn vx_bounds(k: u32) -> f32 {
    with(0.0, |v| v.bounds.get(k as usize).copied().unwrap_or(0.0))
}

#[no_mangle]
pub extern "C" fn vx_mesh(agents: u32) -> u32 {
    with(0, |v| {
        v.remesh(agents != 0);
        v.opaque.vertex_count() as u32
    })
}

fn mesh_of<R>(kind: u32, d: R, f: impl FnOnce(&Mesh) -> R) -> R {
    with(d, |v| if kind == 0 { f(&v.opaque) } else { f(&v.trans) })
}

#[no_mangle]
pub extern "C" fn vx_count(kind: u32) -> u32 {
    mesh_of(kind, 0, |m| m.vertex_count() as u32)
}

#[no_mangle]
pub extern "C" fn vx_pos(kind: u32) -> *const f32 {
    mesh_of(kind, std::ptr::null(), |m| m.pos.as_ptr())
}

#[no_mangle]
pub extern "C" fn vx_uv(kind: u32) -> *const f32 {
    mesh_of(kind, std::ptr::null(), |m| m.uv.as_ptr())
}

#[no_mangle]
pub extern "C" fn vx_col(kind: u32) -> *const u8 {
    mesh_of(kind, std::ptr::null(), |m| m.col.as_ptr())
}

#[no_mangle]
pub extern "C" fn vx_sort(ex: f32, ey: f32, ez: f32) {
    with((), |v| v.trans.sort_from_eye([ex, ey, ez]))
}

#[no_mangle]
pub extern "C" fn vx_atlas() -> *const u8 {
    ATLAS.with(|a| {
        let mut a = a.borrow_mut();
        if a.is_empty() {
            *a = texture::atlas();
        }
        a.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn vx_atlas_w() -> u32 {
    ATLAS_W as u32
}

#[no_mangle]
pub extern "C" fn vx_atlas_h() -> u32 {
    ATLAS_H as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxyard_core::block::*;
    use voxyard_core::Mode;

    #[test]
    fn seek_round_trip_restores_world() {
        let mut w = World::new(9, Mode::Creative);
        let p = w.agents[0].block();
        for k in 0..4 {
            w.begin_step(0, &format!("layer {}", k + 1));
            for dx in 0..3 {
                w.set(p[0] + 2 + dx, p[1] + k, p[2] + 2, if k == 3 { GLASS } else { PLANKS }, true);
            }
            w.end_step();
        }
        w.begin_step(0, "dig");
        w.set(p[0] + 3, p[1] + 1, p[2] + 2, AIR, false);
        w.set(p[0] + 5, p[1] - 1, p[2] + 2, WATER, true);
        w.end_step();
        let src = save::save(&w);
        let mut v = Viewer::from_json(&src).unwrap();
        let (lo, hi) = (v.lo, v.hi);
        let end = v.world.region_hash(lo, hi);
        let fresh = World::empty(9, Mode::Creative).region_hash(lo, hi);
        assert_eq!(v.cur, 5);
        v.seek(0);
        assert_eq!(v.world.region_hash(lo, hi), fresh);
        v.seek(2);
        v.seek(5);
        assert_eq!(v.world.region_hash(lo, hi), end);
        v.remesh(true);
        assert!(v.opaque.vertex_count() > 0);
        assert!(v.trans.vertex_count() > 0);
    }
}
