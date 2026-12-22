use crate::block::*;
use crate::terrain::HEIGHT;
use crate::world::{FxMap, World};
use std::collections::{BinaryHeap, VecDeque};

pub const MAX_DROP: i32 = 3;

#[inline]
pub fn open(w: &World, x: i32, y: i32, z: i32) -> bool {
    !solid(w.get(x, y, z))
}

#[inline]
pub fn standable(w: &World, x: i32, y: i32, z: i32) -> bool {
    if !(1..HEIGHT - 1).contains(&y) {
        return false;
    }
    let f = w.get(x, y, z);
    if solid(f) || solid(w.get(x, y + 1, z)) {
        return false;
    }
    f == LADDER || f == WATER || solid(w.get(x, y - 1, z)) || w.get(x, y - 1, z) == LADDER
}

pub const DIRS4: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

pub fn neighbors(w: &World, p: [i32; 3], out: &mut Vec<[i32; 3]>) {
    out.clear();
    let [x, y, z] = p;
    let here = w.get(x, y, z);
    for d in DIRS4 {
        let (nx, nz) = (x + d[0], z + d[1]);
        if standable(w, nx, y, nz) {
            out.push([nx, y, nz]);
            continue;
        }
        if standable(w, nx, y + 1, nz) && open(w, x, y + 2, z) {
            out.push([nx, y + 1, nz]);
            continue;
        }
        if open(w, nx, y, nz) && open(w, nx, y + 1, nz) {
            let mut ny = y - 1;
            while ny >= y - MAX_DROP && ny > 0 && open(w, nx, ny, nz) {
                if standable(w, nx, ny, nz) {
                    out.push([nx, ny, nz]);
                    break;
                }
                ny -= 1;
            }
        }
    }
    if (here == LADDER || here == WATER) && standable(w, x, y + 1, z) && open(w, x, y + 2, z) {
        out.push([x, y + 1, z]);
    }
    let below = w.get(x, y - 1, z);
    if (below == LADDER || below == WATER) && standable(w, x, y - 1, z) {
        out.push([x, y - 1, z]);
    }
}

pub fn reachable_set(w: &World, seeds: &[[i32; 3]], lo: [i32; 3], hi: [i32; 3]) -> FxMap<[i32; 3], u32> {
    let mut seen: FxMap<[i32; 3], u32> = FxMap::default();
    let mut q = VecDeque::new();
    for &s in seeds {
        if seen.insert(s, 0).is_none() {
            q.push_back(s);
        }
    }
    let mut nb = Vec::new();
    while let Some(p) = q.pop_front() {
        let d = seen[&p];
        neighbors(w, p, &mut nb);
        for &n in &nb {
            if n[0] < lo[0] || n[0] > hi[0] || n[2] < lo[2] || n[2] > hi[2] || n[1] < lo[1] || n[1] > hi[1] {
                continue;
            }
            if !seen.contains_key(&n) {
                seen.insert(n, d + 1);
                q.push_back(n);
            }
        }
    }
    seen
}

#[derive(PartialEq, Eq)]
struct Node(i32, i32, [i32; 3]);
impl Ord for Node {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.0.cmp(&self.0).then(o.1.cmp(&self.1)).then(self.2.cmp(&o.2))
    }
}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

pub fn find_path(w: &World, from: [i32; 3], to: [i32; 3], max_nodes: usize) -> Option<Vec<[i32; 3]>> {
    let h = |p: [i32; 3]| (p[0] - to[0]).abs() + (p[1] - to[1]).abs() + (p[2] - to[2]).abs();
    let mut open_set = BinaryHeap::new();
    let mut came: FxMap<[i32; 3], [i32; 3]> = FxMap::default();
    let mut g: FxMap<[i32; 3], i32> = FxMap::default();
    g.insert(from, 0);
    open_set.push(Node(h(from), 0, from));
    let mut nb = Vec::new();
    let mut expanded = 0;
    while let Some(Node(_, gc, p)) = open_set.pop() {
        if p == to {
            let mut path = vec![p];
            let mut c = p;
            while let Some(&pr) = came.get(&c) {
                path.push(pr);
                c = pr;
            }
            path.reverse();
            return Some(path);
        }
        if gc > *g.get(&p).unwrap_or(&i32::MAX) {
            continue;
        }
        expanded += 1;
        if expanded > max_nodes {
            return None;
        }
        neighbors(w, p, &mut nb);
        for &n in &nb {
            let cost = gc + 1 + if n[1] > p[1] { 1 } else { 0 };
            if cost < *g.get(&n).unwrap_or(&i32::MAX) {
                g.insert(n, cost);
                came.insert(n, p);
                open_set.push(Node(cost + h(n), cost, n));
            }
        }
    }
    None
}

pub fn nearest_standable(w: &World, x: i32, y: i32, z: i32, r: i32) -> Option<[i32; 3]> {
    let mut best: Option<([i32; 3], i32)> = None;
    for dy in -r..=r {
        for dz in -r..=r {
            for dx in -r..=r {
                let p = [x + dx, y + dy, z + dz];
                if standable(w, p[0], p[1], p[2]) {
                    let d = dx * dx + dz * dz + dy * dy * 2;
                    if best.map(|b| d < b.1).unwrap_or(true) {
                        best = Some((p, d));
                    }
                }
            }
        }
    }
    best.map(|b| b.0)
}

pub fn column_stand(w: &World, x: i32, z: i32, near_y: i32) -> Option<[i32; 3]> {
    for d in 0..HEIGHT {
        for y in [near_y + d, near_y - d] {
            if standable(w, x, y, z) && !(w.get(x, y, z) == WATER && w.get(x, y + 1, z) == WATER) {
                return Some([x, y, z]);
            }
        }
    }
    None
}

pub fn why_not_standable(w: &World, x: i32, y: i32, z: i32) -> String {
    if y >= HEIGHT - 1 {
        return format!("is above the world (feet go at y 1..{})", HEIGHT - 2);
    }
    if y < 1 {
        return format!("is below the world (feet go at y 1..{})", HEIGHT - 2);
    }
    let f = w.get(x, y, z);
    if solid(f) {
        return format!("is inside {}", name(f));
    }
    let h = w.get(x, y + 1, z);
    if solid(h) {
        return format!("has no headroom: {} at ({},{},{})", name(h), x, y + 1, z);
    }
    let mut g = y - 1;
    while g > 0 && !solid(w.get(x, g, z)) && w.get(x, g, z) != WATER {
        g -= 1;
    }
    format!("is in the air: {} is {} below", name(w.get(x, g, z)), y - g)
}
