use crate::actions;
use crate::agent::Agent;
use crate::block::*;
use crate::blueprint::Blueprint;
use crate::json::Json;
use crate::nav;
use crate::terrain::HEIGHT;
use crate::world::{FxMap, FxSet, Mode, World};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

const DIRS: [[i32; 2]; 4] = nav::DIRS4;
const MAX_PILLAR: i32 = 24;
const MAX_TORCHES: usize = 24;
const SEARCH_LIMIT: usize = 40000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Place(Block, [i32; 3]),
    Mine([i32; 3]),
    Fill([i32; 3], [i32; 3], Block, bool),
}

impl Op {
    pub fn text(&self) -> String {
        match *self {
            Op::Place(b, p) => format!("place {} {} {} {}", name(b), p[0], p[1], p[2]),
            Op::Mine(p) => format!("mine {} {} {}", p[0], p[1], p[2]),
            Op::Fill(a, c, b, keep) => format!("fill {} {} {} {} {} {} {}{}", a[0], a[1], a[2], c[0], c[1], c[2], name(b), if keep { " keep" } else { "" }),
        }
    }
}

pub fn ops_text(ops: &[Op]) -> String {
    ops.iter().map(|o| o.text()).collect::<Vec<_>>().join("; ")
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub kind: &'static str,
    pub severity: Severity,
    pub structure: usize,
    pub message: String,
    pub at: [i32; 3],
    pub cells: Vec<[i32; 3]>,
    pub fix: String,
    pub ops: Vec<Op>,
    pub verified: bool,
    pub no_fix: Option<String>,
    pub needs: Vec<(&'static str, u32)>,
    cands: Vec<Vec<Op>>,
}

fn issue(kind: &'static str, severity: Severity, structure: usize, message: String, at: [i32; 3], cells: Vec<[i32; 3]>, cands: Vec<Vec<Op>>) -> Issue {
    let mut uniq: Vec<Vec<Op>> = Vec::new();
    for c in cands {
        if !c.is_empty() && !uniq.contains(&c) {
            uniq.push(c);
        }
    }
    Issue { kind, severity, structure, message, at, cells, fix: String::new(), ops: Vec::new(), verified: false, no_fix: None, needs: Vec::new(), cands: uniq }
}

#[derive(Clone, Debug)]
pub struct StructureInfo {
    pub id: usize,
    pub kind: &'static str,
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub blocks: usize,
    pub doors: usize,
    pub rooms: usize,
    pub walls: Option<([i32; 3], [i32; 3])>,
}

#[derive(Clone, Debug, Default)]
pub struct Diff {
    pub expected: usize,
    pub matching: usize,
    pub missing: Vec<([i32; 3], Block)>,
    pub wrong: Vec<([i32; 3], Block, Block)>,
    pub extra: Vec<([i32; 3], Block)>,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub structures: Vec<StructureInfo>,
    pub issues: Vec<Issue>,
    pub diff: Option<Diff>,
    pub survival: bool,
}

#[derive(Clone, Debug)]
pub struct Opts {
    pub region: Option<([i32; 3], [i32; 3])>,
    pub blueprint: Option<(Blueprint, [i32; 3], i32)>,
    pub max_span: i32,
    pub max_overhang: i32,
    pub min_light: u8,
    pub verify: bool,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { region: None, blueprint: None, max_span: 8, max_overhang: 4, min_light: 7, verify: true }
    }
}

fn p3(p: [i32; 3]) -> String {
    format!("({},{},{})", p[0], p[1], p[2])
}

fn plist(v: &[[i32; 3]], n: usize) -> String {
    let mut s: Vec<String> = v.iter().take(n).map(|p| p3(*p)).collect();
    if v.len() > n {
        s.push(format!("and {} more", v.len() - n));
    }
    s.join(", ")
}

fn up(p: [i32; 3], k: i32) -> [i32; 3] {
    [p[0], p[1] + k, p[2]]
}

struct S {
    cells: Vec<[i32; 3]>,
    set: FxSet<[i32; 3]>,
    lo: [i32; 3],
    hi: [i32; 3],
    flat: bool,
}

fn groups(cells: &[[i32; 3]]) -> Vec<Vec<[i32; 3]>> {
    let all: FxSet<[i32; 3]> = cells.iter().copied().collect();
    let mut seen: FxSet<[i32; 3]> = FxSet::default();
    let mut out = Vec::new();
    for &p in cells {
        if !seen.insert(p) {
            continue;
        }
        let mut g = vec![p];
        let mut i = 0;
        while i < g.len() {
            let c = g[i];
            i += 1;
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        let n = [c[0] + dx, c[1] + dy, c[2] + dz];
                        if all.contains(&n) && seen.insert(n) {
                            g.push(n);
                        }
                    }
                }
            }
        }
        out.push(g);
    }
    out
}

fn bounds(cells: &[[i32; 3]]) -> ([i32; 3], [i32; 3]) {
    let mut a = [i32::MAX; 3];
    let mut b = [i32::MIN; 3];
    for c in cells {
        for k in 0..3 {
            a[k] = a[k].min(c[k]);
            b[k] = b[k].max(c[k]);
        }
    }
    (a, b)
}

fn components(w: &World, lo: [i32; 3], hi: [i32; 3]) -> Vec<S> {
    let pts = w.placed_in(lo, hi);
    let all: FxSet<[i32; 3]> = pts.iter().copied().collect();
    let paving = |c: [i32; 3]| -> bool {
        if w.getp(c) == WATER {
            return true;
        }
        let (mut b, mut t) = (c[1], c[1]);
        while all.contains(&[c[0], b - 1, c[2]]) {
            b -= 1;
        }
        while all.contains(&[c[0], t + 1, c[2]]) {
            t += 1;
        }
        t - b < 2 && solid(w.get(c[0], b - 1, c[2])) && !w.is_placed(c[0], b - 1, c[2])
    };
    let (pave, core): (Vec<[i32; 3]>, Vec<[i32; 3]>) = pts.iter().copied().partition(|c| paving(*c));
    let mut comps: Vec<(Vec<[i32; 3]>, bool)> = groups(&core).into_iter().map(|g| (g, false)).collect();
    comps.sort_by_key(|g| std::cmp::Reverse(g.0.len()));
    let boxes: Vec<([i32; 3], [i32; 3])> = comps.iter().map(|g| bounds(&g.0)).collect();
    let mut owner: FxMap<[i32; 3], usize> = FxMap::default();
    for (i, g) in comps.iter().enumerate() {
        for c in &g.0 {
            owner.insert(*c, i);
        }
    }
    for pg in groups(&pave) {
        let mut touch: Vec<usize> = Vec::new();
        for c in &pg {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        if let Some(&o) = owner.get(&[c[0] + dx, c[1] + dy, c[2] + dz]) {
                            if !touch.contains(&o) {
                                touch.push(o);
                            }
                        }
                    }
                }
            }
        }
        touch.sort();
        match touch.len() {
            0 => comps.push((pg, true)),
            1 => comps[touch[0]].0.extend(pg),
            _ => {
                let mut rest = Vec::new();
                for c in pg {
                    let home = touch.iter().copied().find(|&t| {
                        let (a, b) = boxes[t];
                        c[0] >= a[0] - 1 && c[0] <= b[0] + 1 && c[2] >= a[2] - 1 && c[2] <= b[2] + 1
                    });
                    match home {
                        Some(t) => comps[t].0.push(c),
                        None => rest.push(c),
                    }
                }
                for g in groups(&rest) {
                    comps.push((g, true));
                }
            }
        }
    }
    let mut out: Vec<S> = comps
        .into_iter()
        .filter(|g| !g.0.is_empty())
        .map(|(mut cells, flat)| {
            cells.sort_by_key(|c| (c[1], c[2], c[0]));
            let (a, b) = bounds(&cells);
            let set = cells.iter().copied().collect();
            S { cells, set, lo: a, hi: b, flat }
        })
        .collect();
    out.sort_by_key(|s| (std::cmp::Reverse(s.cells.len()), s.lo[1], s.lo[2], s.lo[0]));
    out
}

struct Interior {
    cols: FxSet<[i32; 2]>,
    rain: FxMap<[i32; 2], i32>,
    eave: FxMap<[i32; 2], i32>,
    itop: FxMap<[i32; 2], i32>,
}

fn top_solid(w: &World, x: i32, z: i32, from: i32) -> i32 {
    let mut y = from.min(HEIGHT - 1);
    while y > 0 && !solid(w.get(x, y, z)) {
        y -= 1;
    }
    y
}

fn interior(w: &World, s: &S) -> Interior {
    let (lo, hi) = (s.lo, s.hi);
    let mut col_top: FxMap<[i32; 2], i32> = FxMap::default();
    for c in &s.cells {
        let e = col_top.entry([c[0], c[2]]).or_insert(i32::MIN);
        *e = (*e).max(c[1]);
    }
    let nx = (hi[0] - lo[0] + 1) as usize;
    let nz = (hi[2] - lo[2] + 1) as usize;
    let at = |i: usize| [lo[0] + (i % nx) as i32, lo[2] + (i / nx) as i32];
    let mut inside = vec![false; nx * nz];
    let mut itop_v = vec![i32::MIN; nx * nz];
    let mut prev = vec![false; nx * nz];
    let mut cur = vec![false; nx * nz];
    let mut mark = vec![0u32; nx * nz];
    let mut stamp = 0u32;
    let mut q: VecDeque<usize> = VecDeque::new();
    for y in lo[1] + 1..hi[1] {
        stamp += 2;
        std::mem::swap(&mut prev, &mut cur);
        cur.iter_mut().for_each(|v| *v = false);
        let blocked = |i: usize| {
            let c = at(i);
            let b = w.get(c[0], y, c[1]);
            solid(b) || b == DOOR
        };
        let nb = |i: usize| -> [Option<usize>; 4] {
            let (x, z) = (i % nx, i / nx);
            [if x + 1 < nx { Some(i + 1) } else { None }, if x > 0 { Some(i - 1) } else { None }, if z + 1 < nz { Some(i + nx) } else { None }, if z > 0 { Some(i - nx) } else { None }]
        };
        for i in 0..nx * nz {
            let (x, z) = (i % nx, i / nx);
            if (x == 0 || z == 0 || x + 1 == nx || z + 1 == nz) && !blocked(i) {
                mark[i] = stamp;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            for n in nb(i).into_iter().flatten() {
                if mark[n] != stamp && !blocked(n) {
                    mark[n] = stamp;
                    q.push_back(n);
                }
            }
        }
        for i in 0..nx * nz {
            if mark[i] == stamp || mark[i] == stamp + 1 || blocked(i) {
                continue;
            }
            let mut comp = vec![i];
            mark[i] = stamp + 1;
            let (mut built, mut wild) = (0, 0);
            let mut k = 0;
            while k < comp.len() {
                let c = comp[k];
                k += 1;
                for n in nb(c).into_iter().flatten() {
                    if blocked(n) {
                        let p = at(n);
                        if w.is_placed(p[0], y, p[1]) {
                            built += 1;
                        } else {
                            wild += 1;
                        }
                    } else if mark[n] != stamp + 1 {
                        mark[n] = stamp + 1;
                        comp.push(n);
                    }
                }
            }
            if built >= wild {
                for c in comp {
                    cur[c] = true;
                    if prev[c] {
                        inside[c] = true;
                        itop_v[c] = y;
                    }
                }
            }
        }
    }
    let mut cols = FxSet::default();
    let mut itop = FxMap::default();
    for i in 0..nx * nz {
        if inside[i] {
            cols.insert(at(i));
            itop.insert(at(i), itop_v[i]);
        }
    }
    let mut rain = FxMap::default();
    let mut eave = FxMap::default();
    for c in &cols {
        let mut e = i32::MAX;
        for d in DIRS {
            let (mut x, mut z) = (c[0] + d[0], c[1] + d[1]);
            while cols.contains(&[x, z]) {
                x += d[0];
                z += d[1];
            }
            let t = col_top.get(&[x, z]).copied().unwrap_or_else(|| top_solid(w, x, z, hi[1]));
            e = e.min(t);
        }
        rain.insert(*c, top_solid(w, c[0], c[1], HEIGHT - 1));
        eave.insert(*c, e);
    }
    Interior { cols, rain, eave, itop }
}

fn floor_of(w: &World, x: i32, z: i32, below: i32) -> i32 {
    top_solid(w, x, z, below)
}

fn support_of(b: Block) -> Block {
    if solid(b) && opaque(b) && !has(b, FALLS) && !has(b, UNBREAKABLE) && !matches!(b, WORKBENCH | LAMP | STAIRS) {
        b
    } else {
        RUBBLE
    }
}

fn most_common(w: &World, cells: impl Iterator<Item = [i32; 3]>) -> Option<Block> {
    let mut counts: FxMap<Block, usize> = FxMap::default();
    for c in cells {
        let b = w.getp(c);
        if solid(b) && b != GLASS {
            *counts.entry(b).or_insert(0) += 1;
        }
    }
    let mut v: Vec<(Block, usize)> = counts.into_iter().collect();
    v.sort_by_key(|(b, n)| (std::cmp::Reverse(*n), *b));
    v.first().map(|x| x.0)
}

fn base_block(w: &World, s: &S) -> Block {
    support_of(most_common(w, s.cells.iter().copied().filter(|c| c[1] == s.lo[1])).unwrap_or(RUBBLE))
}

fn walk(w: &World, seeds: &[[i32; 3]], lo: [i32; 3], hi: [i32; 3], col: &dyn Fn(i32, i32) -> bool) -> FxMap<[i32; 3], u32> {
    let mut seen: FxMap<[i32; 3], u32> = FxMap::default();
    let mut q = VecDeque::new();
    for &s in seeds {
        if nav::standable(w, s[0], s[1], s[2]) && seen.insert(s, 0).is_none() {
            q.push_back(s);
        }
    }
    let mut nb = Vec::new();
    while let Some(p) = q.pop_front() {
        let d = seen[&p];
        nav::neighbors(w, p, &mut nb);
        for &n in &nb {
            if (0..3).any(|k| n[k] < lo[k] || n[k] > hi[k]) || !col(n[0], n[2]) {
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

struct Ground {
    lo: [i32; 3],
    hi: [i32; 3],
    reach: FxMap<[i32; 3], u32>,
}

fn ground_seeds(w: &World, lo: [i32; 3], hi: [i32; 3], s: &S) -> Vec<[i32; 3]> {
    let mut seeds = Vec::new();
    for z in lo[2]..=hi[2] {
        for x in lo[0]..=hi[0] {
            let ring = x == lo[0] || x == hi[0] || z == lo[2] || z == hi[2];
            let outside = x < s.lo[0] - 1 || x > s.hi[0] + 1 || z < s.lo[2] - 1 || z > s.hi[2] + 1;
            if !ring && !outside {
                continue;
            }
            let mut y = top_solid(w, x, z, hi[1]);
            while y > lo[1] && w.is_placed(x, y, z) {
                y = top_solid(w, x, z, y - 1);
            }
            let st = y + 1;
            if st >= lo[1] && st <= hi[1] && nav::standable(w, x, st, z) && !w.is_placed(x, y, z) {
                seeds.push([x, st, z]);
            }
        }
    }
    seeds
}

fn ground(w: &World, s: &S) -> Ground {
    let m = 10;
    let lo = [s.lo[0] - m, (s.lo[1] - 12).max(1), s.lo[2] - m];
    let hi = [s.hi[0] + m, (s.hi[1] + 6).min(HEIGHT - 2), s.hi[2] + m];
    let seeds = ground_seeds(w, lo, hi, s);
    let reach = nav::reachable_set(w, &seeds, lo, hi);
    Ground { lo, hi, reach }
}

#[derive(Clone)]
struct Leg {
    mine: Vec<[i32; 3]>,
    stair: Option<[i32; 3]>,
    pillar: Option<([i32; 3], [i32; 3])>,
}

struct Route<'a> {
    w: &'a World,
    lo: [i32; 3],
    hi: [i32; 3],
    col_ok: &'a dyn Fn(i32, i32) -> bool,
    goal: &'a dyn Fn([i32; 3]) -> bool,
    mine_placed: bool,
    stoop: bool,
    first: Vec<usize>,
}

impl Route<'_> {
    fn minable(&self, p: [i32; 3]) -> bool {
        let b = self.w.getp(p);
        !has(b, UNBREAKABLE) && b != DOOR && (self.mine_placed || !self.w.is_placed(p[0], p[1], p[2]))
    }

    fn leg(&self, s: [i32; 3], n: [i32; 3]) -> Option<(i32, Leg)> {
        let w = self.w;
        if (0..3).any(|k| n[k] < self.lo[k] || n[k] > self.hi[k]) || n[1] < 2 {
            return None;
        }
        let climb = n[1] < s[1];
        let mut cost = 1;
        let mut mine = Vec::new();
        let body = if climb { 3 } else { 2 };
        for k in 0..body {
            let c = up(n, k);
            let b = w.getp(c);
            if solid(b) {
                if !self.minable(c) {
                    return None;
                }
                cost += if w.is_placed(c[0], c[1], c[2]) { 20 } else { 15 };
                mine.push(c);
            } else if b == WATER {
                cost += 20;
            }
        }
        if let Some(&t) = mine.last() {
            if has(w.getp(up(t, 1)), FALLS) {
                return None;
            }
        }
        let feet = if mine.contains(&n) { AIR } else { w.getp(n) };
        let below = up(n, -1);
        let bb = w.getp(below);
        let mut stair = None;
        let mut pillar = None;
        if !(solid(bb) || bb == LADDER || feet == LADDER || feet == WATER) {
            if w.is_placed(below[0], below[1], below[2]) {
                return None;
            }
            stair = Some(below);
            cost += 10;
            let mut y = n[1] - 2;
            while y > 0 && !solid(w.get(n[0], y, n[2])) {
                if w.is_placed(n[0], y, n[2]) || n[1] - 2 - y >= MAX_PILLAR {
                    return None;
                }
                y -= 1;
            }
            if y <= 0 {
                return None;
            }
            if y + 1 <= n[1] - 2 {
                pillar = Some(([n[0], y + 1, n[2]], [n[0], n[1] - 2, n[2]]));
                cost += 10 * (n[1] - 2 - y);
            }
        }
        Some((cost, Leg { mine, stair, pillar }))
    }

    fn search(&self, starts: &[[i32; 3]]) -> Option<Vec<Leg>> {
        type K = ([i32; 3], u8);
        let mut dist: FxMap<K, i32> = FxMap::default();
        let mut prev: FxMap<K, K> = FxMap::default();
        let mut legs: FxMap<K, Leg> = FxMap::default();
        let mut heap = BinaryHeap::new();
        for &s in starts {
            if dist.insert((s, 4), 0).is_none() {
                heap.push(Reverse((0, s, 4u8)));
            }
        }
        let mut expanded = 0;
        while let Some(Reverse((c, s, sd))) = heap.pop() {
            let key = (s, sd);
            if c > *dist.get(&key).unwrap_or(&i32::MAX) {
                continue;
            }
            if sd != 4 && (self.goal)(s) {
                let mut out = Vec::new();
                let mut k = key;
                while k.1 != 4 {
                    out.push(legs.remove(&k).unwrap());
                    k = prev[&k];
                }
                out.reverse();
                return Some(out);
            }
            expanded += 1;
            if expanded > SEARCH_LIMIT {
                return None;
            }
            let mut cols: Vec<[i32; 2]> = vec![[s[0], s[2]]];
            let mut k = key;
            while let Some(p) = prev.get(&k) {
                cols.push([p.0[0], p.0[2]]);
                k = *p;
            }
            let at_start = sd == 4;
            for (di, d) in DIRS.iter().enumerate() {
                if at_start && !self.first.is_empty() && !self.first.contains(&di) {
                    continue;
                }
                let (nx, nz) = (s[0] + d[0], s[2] + d[1]);
                if !(self.col_ok)(nx, nz) || cols.contains(&[nx, nz]) {
                    continue;
                }
                let levels: &[i32] = if at_start && self.stoop { &[0] } else { &[0, -1] };
                for &dy in levels {
                    let n = [nx, s[1] + dy, nz];
                    if let Some((lc, leg)) = self.leg(s, n) {
                        let turn = if !at_start && di as u8 != sd { 3 } else { 0 };
                        let nk = (n, di as u8);
                        let nc = c + lc + turn;
                        if nc < *dist.get(&nk).unwrap_or(&i32::MAX) {
                            dist.insert(nk, nc);
                            prev.insert(nk, key);
                            legs.insert(nk, leg);
                            heap.push(Reverse((nc, n, di as u8)));
                        }
                    }
                }
            }
        }
        None
    }
}

fn legs_ops(legs: &[Leg], support: Block) -> Vec<Op> {
    let mut ops = Vec::new();
    for l in legs {
        for m in &l.mine {
            ops.push(Op::Mine(*m));
        }
        if let Some(st) = l.stair {
            ops.push(Op::Place(STAIRS, st));
        }
        if let Some((a, b)) = l.pillar {
            ops.push(Op::Fill(a, b, support, false));
        }
    }
    ops
}

fn hole_groups(holes: &[[i32; 2]]) -> Vec<Vec<[i32; 2]>> {
    let set: FxSet<[i32; 2]> = holes.iter().copied().collect();
    let mut seen: FxSet<[i32; 2]> = FxSet::default();
    let mut out = Vec::new();
    for &h in holes {
        if !seen.insert(h) {
            continue;
        }
        let mut g = vec![h];
        let mut i = 0;
        while i < g.len() {
            let c = g[i];
            i += 1;
            for d in DIRS {
                let n = [c[0] + d[0], c[1] + d[1]];
                if set.contains(&n) && seen.insert(n) {
                    g.push(n);
                }
            }
        }
        out.push(g);
    }
    out
}

fn roof_holes(w: &World, s: &S, inn: &Interior, hatch: &FxSet<[i32; 2]>, sid: usize, kind: &str, out: &mut Vec<Issue>) {
    let mut cols: Vec<[i32; 2]> = inn.cols.iter().copied().collect();
    cols.sort_by_key(|c| (c[1], c[0]));
    let covered = |c: &[i32; 2]| inn.rain[c] > inn.itop[c];
    let shelter = |c: &[i32; 2], level: i32| inn.cols.contains(c) && covered(c) && inn.rain[c] <= level + 2 && (s.lo[1]..inn.rain[c]).any(|y| !solid(w.get(c[0], y, c[1])));
    let open_cols: Vec<[i32; 2]> = cols.iter().copied().filter(|c| !covered(c) && !hatch.contains(c)).collect();
    let roofed = cols.iter().filter(|c| covered(c)).count();
    let mut yard: FxSet<[i32; 2]> = FxSet::default();
    if roofed > 0 {
        for g in hole_groups(&open_cols) {
            let gs: FxSet<[i32; 2]> = g.iter().copied().collect();
            let (mut edge, mut roof) = (0, 0);
            for c in &g {
                for d in DIRS {
                    let n = [c[0] + d[0], c[1] + d[1]];
                    if gs.contains(&n) {
                        continue;
                    }
                    edge += 1;
                    if shelter(&n, inn.itop[c]) {
                        roof += 1;
                    }
                }
            }
            if roof * 4 < edge {
                yard.extend(g);
            }
        }
    }
    let mut holes: Vec<[i32; 3]> = Vec::new();
    for c in &open_cols {
        if yard.contains(c) {
            continue;
        }
        let e = inn.eave[c];
        let roofed_at = |n: [i32; 2]| -> Option<i32> {
            match inn.rain.get(&n) {
                Some(&nr) if nr > inn.itop[&n] => Some(nr),
                Some(_) => None,
                None => {
                    let t = top_solid(w, n[0], n[1], HEIGHT - 1);
                    if s.set.contains(&[n[0], t, n[1]]) && t >= e - 1 {
                        Some(t)
                    } else {
                        None
                    }
                }
            }
        };
        let ew = (roofed_at([c[0] + 1, c[1]]), roofed_at([c[0] - 1, c[1]]));
        let ns = (roofed_at([c[0], c[1] + 1]), roofed_at([c[0], c[1] - 1]));
        let ny = match (ew, ns) {
            ((Some(a), Some(b)), _) if a == b => a,
            (_, (Some(a), Some(b))) if a == b => a,
            _ => {
                let v: Vec<i32> = [ew.0, ew.1, ns.0, ns.1].iter().flatten().copied().collect();
                v.iter().copied().max().unwrap_or(e)
            }
        };
        holes.push([c[0], ny, c[1]]);
    }
    if holes.is_empty() {
        return;
    }
    let roof_block = {
        let mut counts: FxMap<Block, usize> = FxMap::default();
        for h in &holes {
            for d in DIRS {
                let b = w.get(h[0] + d[0], h[1], h[2] + d[1]);
                if solid(b) && w.is_placed(h[0] + d[0], h[1], h[2] + d[1]) {
                    *counts.entry(b).or_insert(0) += 1;
                }
            }
        }
        let mut v: Vec<(Block, usize)> = counts.into_iter().filter(|(b, _)| !matches!(*b, STAIRS | WORKBENCH | LAMP) && !has(*b, FALLS)).collect();
        v.sort_by_key(|(b, n)| (std::cmp::Reverse(*n), *b));
        v.first().map(|x| x.0).unwrap_or(PLANKS)
    };
    let total = holes.len() + roofed;
    if roofed == 0 || holes.len() * 2 > total && holes.len() > 4 {
        let lows = holes.iter().map(|h| [h[0], h[2]]).collect::<Vec<_>>();
        let (mut a, mut b) = ([i32::MAX; 2], [i32::MIN; 2]);
        for c in &lows {
            a = [a[0].min(c[0]), a[1].min(c[1])];
            b = [b[0].max(c[0]), b[1].max(c[1])];
        }
        let y = lows.iter().map(|c| inn.eave[c]).max().unwrap() + 1;
        if roofed == 0 && (inn.cols.len() > 400 || lows.iter().all(|c| inn.eave[c] - floor_of(w, c[0], c[1], inn.eave[c] - 1) <= 3)) {
            return;
        }
        let ops = vec![Op::Fill([a[0] - 1, y, a[1] - 1], [b[0] + 1, y, b[1] + 1], roof_block, true)];
        out.push(issue("roof_missing", Severity::Error, sid, format!("{} has no roof over {} of {} interior cells", kind, holes.len(), total), holes[0], holes.clone(), vec![ops]));
        return;
    }
    let ops: Vec<Op> = holes.iter().map(|h| Op::Place(roof_block, *h)).collect();
    out.push(issue(
        "roof_hole",
        Severity::Error,
        sid,
        format!("{} has {} {} in the roof at {}", kind, holes.len(), if holes.len() == 1 { "hole" } else { "holes" }, plist(&holes, 8)),
        holes[0],
        holes.clone(),
        vec![ops],
    ));
}

fn door_bottoms(w: &World, s: &S) -> Vec<[i32; 3]> {
    s.cells.iter().copied().filter(|c| w.getp(*c) == DOOR && w.get(c[0], c[1] - 1, c[2]) != DOOR).collect()
}

fn outward(w: &World, inn: &Interior, d: [i32; 3]) -> Vec<usize> {
    let side = |k: usize| solid(w.get(d[0] + DIRS[k][0], d[1], d[2] + DIRS[k][1]));
    let axis: Vec<usize> = if side(0) && side(1) && !(side(2) && side(3)) {
        vec![2, 3]
    } else if side(2) && side(3) && !(side(0) && side(1)) {
        vec![0, 1]
    } else {
        vec![0, 1, 2, 3]
    };
    axis.into_iter().filter(|&k| !inn.cols.contains(&[d[0] + DIRS[k][0], d[2] + DIRS[k][1]])).collect()
}

fn door_ladder(w: &World, d: [i32; 3], k: usize) -> Option<Vec<Op>> {
    let f = [d[0] + DIRS[k][0], d[1], d[2] + DIRS[k][1]];
    if solid(w.getp(f)) || solid(w.getp(up(f, 1))) {
        return None;
    }
    let g = top_solid(w, f[0], f[2], d[1] - 1);
    if g + 1 > d[1] - 1 || d[1] - 1 - g > MAX_PILLAR {
        return None;
    }
    for y in g + 1..d[1] {
        let b = w.get(f[0], y, f[2]);
        if !(b == AIR || b == WATER) || w.is_placed(f[0], y, f[2]) {
            return None;
        }
    }
    Some(vec![Op::Fill([f[0], g + 1, f[2]], [f[0], d[1] - 1, f[2]], LADDER, false)])
}

fn doors(w: &World, s: &S, inn: &Interior, ds: &[[i32; 3]], g: &Ground, sid: usize, out: &mut Vec<Issue>) {
    let m = 10;
    let support = base_block(w, s);
    let door_cols: FxSet<[i32; 2]> = ds.iter().map(|d| [d[0], d[2]]).collect();
    for d in ds {
        if g.reach.contains_key(d) {
            continue;
        }
        let outs = outward(w, inn, *d);
        let mut best: Option<(i32, [i32; 3], [i32; 3])> = None;
        let mut blocked: Option<([i32; 3], Block)> = None;
        for &k in &outs {
            let f = [d[0] + DIRS[k][0], d[1], d[2] + DIRS[k][1]];
            let hit = if solid(w.getp(f)) { Some(f) } else if solid(w.getp(up(f, 1))) { Some(up(f, 1)) } else { None };
            if let Some(b) = hit {
                if blocked.is_none() {
                    blocked = Some((b, w.getp(b)));
                }
                continue;
            }
            let gy = top_solid(w, f[0], f[2], d[1]);
            let gap = d[1] - (gy + 1);
            if best.map(|b| gap < b.0).unwrap_or(true) {
                best = Some((gap, [f[0], gy, f[2]], f));
            }
        }
        let message = match (best, blocked) {
            (Some((gap, gc, _)), _) if gap >= 2 => format!("door at {} unreachable from ground: its threshold is {} blocks above the ground at {} and no stairs or ladder lead up to it", p3(*d), gap, p3(gc)),
            (Some((_, _, f)), _) => format!("door at {} unreachable from ground: no walkable path from the ground near {} within {} blocks", p3(*d), p3(f), m),
            (None, Some((b, blk))) => format!("door at {} unreachable from ground: it opens into {} at {}", p3(*d), name(blk), p3(b)),
            (None, None) => format!("door at {} unreachable from ground: no walkable path within {} blocks", p3(*d), m),
        };
        let pre: Vec<Op> = if solid(w.getp(up(*d, -1))) { Vec::new() } else { vec![Op::Place(support, up(*d, -1))] };
        let col_ok = |x: i32, z: i32| !inn.cols.contains(&[x, z]) && !door_cols.contains(&[x, z]);
        let goal = |p: [i32; 3]| g.reach.contains_key(&p);
        let mut route = Route { w, lo: g.lo, hi: g.hi, col_ok: &col_ok, goal: &goal, mine_placed: false, stoop: true, first: outs.clone() };
        let mut cands: Vec<Vec<Op>> = Vec::new();
        let mut cells = vec![*d];
        let with_pre = |ops: Vec<Op>| -> Vec<Op> { pre.iter().copied().chain(ops).collect() };
        if let Some(legs) = route.search(&[*d]) {
            cells.extend(legs.iter().filter_map(|l| l.stair));
            cands.push(with_pre(legs_ops(&legs, support)));
        }
        for &k in &outs {
            if let Some(ops) = door_ladder(w, *d, k) {
                cands.push(with_pre(ops));
            }
        }
        route.stoop = false;
        if let Some(legs) = route.search(&[*d]) {
            cands.push(with_pre(legs_ops(&legs, support)));
        }
        if cells.len() == 1 {
            if let Some((b, _)) = blocked {
                cells.push(b);
            }
        }
        let mut is = issue("door_unreachable", Severity::Error, sid, message, *d, cells, cands);
        if is.cands.is_empty() {
            is.no_fix = Some("no stairs, ladder or passage from the ground fits within 10 blocks of this door; move the door to a side that faces open ground".into());
        }
        out.push(is);
    }
}

struct Top {
    cells: Vec<[i32; 3]>,
    what: &'static str,
    y: i32,
}

fn find_top(w: &World, s: &S, inn: &Interior) -> Option<Top> {
    let n = inn.cols.len();
    if s.hi[1] - s.lo[1] + 1 <= 6 || n == 0 {
        return None;
    }
    let mut cols: Vec<[i32; 2]> = inn.cols.iter().copied().collect();
    cols.sort_by_key(|c| (c[1], c[0]));
    let r = cols.iter().map(|c| inn.rain[c]).max().unwrap();
    let deck: Vec<[i32; 3]> = cols.iter().filter(|c| inn.rain[*c] == r && s.set.contains(&[c[0], r, c[1]]) && nav::standable(w, c[0], r + 1, c[1])).map(|c| [c[0], r + 1, c[1]]).collect();
    if deck.len() >= 4 && deck.len() * 2 >= n {
        let ring: FxSet<[i32; 2]> = cols.iter().flat_map(|c| DIRS.iter().map(move |d| [c[0] + d[0], c[1] + d[1]])).filter(|c| !inn.cols.contains(c)).collect();
        let parapet = ring.iter().filter(|c| s.set.contains(&[c[0], r + 1, c[1]])).count();
        if parapet * 3 >= ring.len() {
            return Some(Top { cells: deck, what: "roof deck", y: r + 1 });
        }
    }
    let mut levels: FxMap<i32, Vec<[i32; 3]>> = FxMap::default();
    for c in &cols {
        for y in s.lo[1] + 1..=inn.rain[c].min(HEIGHT - 2) {
            if w.is_placed(c[0], y - 1, c[1]) && nav::standable(w, c[0], y, c[1]) {
                levels.entry(y).or_default().push([c[0], y, c[1]]);
            }
        }
    }
    let need = 4.max(n / 3);
    let mut floors: Vec<(i32, Vec<[i32; 3]>)> = levels.into_iter().filter(|(_, v)| v.len() >= need).collect();
    floors.sort_by_key(|f| f.0);
    if floors.len() >= 2 && floors[floors.len() - 1].0 - floors[0].0 >= 3 {
        let (y, mut cells) = floors.pop().unwrap();
        cells.sort_by_key(|c| (c[2], c[0]));
        return Some(Top { cells, what: "top floor", y });
    }
    None
}

fn ladder_shaft(w: &World, s: &S, inn: &Interior, inside: &FxMap<[i32; 3], u32>, top: &Top) -> Option<Vec<Op>> {
    let mut cols: Vec<[i32; 2]> = inn.cols.iter().copied().collect();
    cols.sort_by_key(|c| (c[1], c[0]));
    let mut best: Option<(usize, Vec<Op>)> = None;
    for c in cols {
        let wall = DIRS.iter().any(|d| !inn.cols.contains(&[c[0] + d[0], c[1] + d[1]]));
        if !wall {
            continue;
        }
        let bottom = (s.lo[1]..top.y).find(|y| inside.contains_key(&[c[0], *y, c[1]]));
        let Some(b) = bottom else { continue };
        let t = top.y - 1;
        let mut cost = 0;
        let mut ok = true;
        for y in b..=t {
            let blk = w.get(c[0], y, c[1]);
            if blk == DOOR || has(blk, UNBREAKABLE) || blk == TORCH {
                ok = false;
                break;
            }
            if solid(blk) {
                cost += 1;
            }
        }
        if !ok || solid(w.get(c[0], top.y, c[1])) || solid(w.get(c[0], top.y + 1, c[1])) {
            continue;
        }
        if best.as_ref().map(|x| cost < x.0).unwrap_or(true) {
            best = Some((cost, vec![Op::Fill([c[0], b, c[1]], [c[0], t, c[1]], LADDER, false)]));
        }
    }
    best.map(|b| b.1)
}

fn top_route(w: &World, s: &S, inn: &Interior, ds: &[[i32; 3]], inside: &FxMap<[i32; 3], u32>, top: &Top, sid: usize, kind: &str, out: &mut Vec<Issue>) {
    let high = inside.keys().copied().max_by_key(|p| (p[1], -p[2], -p[0])).unwrap_or(ds[0]);
    let (mut a, mut b) = ([i32::MAX; 2], [i32::MIN; 2]);
    for c in &inn.cols {
        a = [a[0].min(c[0]), a[1].min(c[1])];
        b = [b[0].max(c[0]), b[1].max(c[1])];
    }
    let col_ok = |x: i32, z: i32| inn.cols.contains(&[x, z]);
    let goal = |p: [i32; 3]| inside.contains_key(&p);
    let route = Route { w, lo: [a[0], s.lo[1], a[1]], hi: [b[0], top.y + 1, b[1]], col_ok: &col_ok, goal: &goal, mine_placed: true, stoop: false, first: Vec::new() };
    let mut cands = Vec::new();
    let mut cells = vec![high];
    if let Some(mut legs) = route.search(&top.cells) {
        legs.reverse();
        cells.extend(legs.iter().flat_map(|l| l.mine.iter().copied().chain(l.stair)));
        cands.push(legs_ops(&legs, base_block(w, s)));
    }
    if let Some(ops) = ladder_shaft(w, s, inn, inside, top) {
        cands.push(ops);
    }
    let message = format!(
        "no walkable route from the door to the top: from the door at {} you can walk up only to {}; the {} of the {} at y {} is not reachable from inside",
        p3(ds[0]),
        p3(high),
        top.what,
        kind,
        top.y
    );
    let mut is = issue("top_unreachable", Severity::Error, sid, message, high, cells, cands);
    if is.cands.is_empty() {
        is.no_fix = Some("build stairs or a ladder inside from the door's floor up to the top and open the floor or roof above them".into());
    }
    out.push(is);
}

fn floats(w: &World, s: &S, region: ([i32; 3], [i32; 3]), sid: usize, kind: &str, out: &mut Vec<Issue>) {
    let mut on_water = false;
    let inr = |p: [i32; 3]| (0..3).all(|k| p[k] >= region.0[k] && p[k] <= region.1[k]);
    for c in &s.cells {
        for d in [[0, -1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0]] {
            let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
            if s.set.contains(&n) {
                continue;
            }
            let b = w.getp(n);
            if w.is_placed(n[0], n[1], n[2]) {
                if solid(b) && d[1] <= 0 && inr(n) {
                    return;
                }
                continue;
            }
            if solid(b) {
                return;
            }
            if b == WATER && d[1] == -1 {
                on_water = true;
            }
        }
    }
    if on_water {
        return;
    }
    let low = s.cells.iter().copied().min_by_key(|c| (c[1], c[2], c[0])).unwrap();
    let g = top_solid(w, low[0], low[2], low[1] - 1);
    let gap = low[1] - g - 1;
    let mut cands = Vec::new();
    for c in &s.cells {
        if !solid(w.getp(*c)) || s.set.contains(&up(*c, -1)) {
            continue;
        }
        let gy = top_solid(w, c[0], c[2], c[1] - 1);
        if gy <= 0 || w.is_placed(c[0], gy, c[2]) || (gy + 1..c[1]).any(|y| w.is_placed(c[0], y, c[2]) || !matches!(w.get(c[0], y, c[2]), AIR | WATER)) {
            continue;
        }
        let ops = if gy + 1 <= c[1] - 1 { vec![Op::Fill([c[0], gy + 1, c[2]], [c[0], c[1] - 1, c[2]], support_of(w.getp(*c)), false)] } else { continue };
        cands.push((c[1] - gy, *c, ops));
        if cands.len() > 64 {
            break;
        }
    }
    cands.sort_by_key(|x| (x.0, x.1[1], x.1[2], x.1[0]));
    cands.truncate(3);
    let mut is = issue(
        "floats",
        Severity::Error,
        sid,
        format!(
            "{} floats: {} blocks touch nothing natural; its lowest block {} is {} blocks above the {} at {}",
            kind,
            s.cells.len(),
            p3(low),
            gap,
            name(w.get(low[0], g, low[2])),
            p3([low[0], g, low[2]])
        ),
        low,
        vec![low],
        cands.into_iter().map(|c| c.2).collect(),
    );
    if is.cands.is_empty() {
        is.no_fix = Some("it rests only on blocks outside the checked region; check a larger region".into());
    }
    out.push(is);
}

struct Run {
    axis: usize,
    y: i32,
    row: i32,
    a: i32,
    b: i32,
    free_a: bool,
    free_b: bool,
}

fn pillars(w: &World, at: &dyn Fn(i32, i32) -> [i32; 3], spots: &[i32], rows: (i32, i32), block: Block) -> Vec<Op> {
    let mut ops = Vec::new();
    for &i in spots {
        let (c0, c1) = (at(i, rows.0), at(i, rows.1));
        let y = c0[1] - 1;
        let mut gmin = y;
        for row in rows.0..=rows.1 {
            let c = at(i, row);
            gmin = gmin.min(top_solid(w, c[0], c[2], y));
        }
        if gmin + 1 <= y {
            ops.push(Op::Fill([c0[0].min(c1[0]), gmin + 1, c0[2].min(c1[2])], [c0[0].max(c1[0]), y, c0[2].max(c1[2])], block, true));
        }
    }
    ops
}

fn spans(w: &World, s: &S, inn: &Interior, sid: usize, max_span: i32, max_over: i32, out: &mut Vec<Issue>) -> bool {
    let unsup = |c: [i32; 3]| -> bool { solid(w.getp(c)) && !solid(w.get(c[0], c[1] - 1, c[2])) };
    let mut runs: Vec<Run> = Vec::new();
    for y in s.lo[1]..=s.hi[1] {
        for axis in [0usize, 2usize] {
            let (r0, r1, a0, a1) = if axis == 0 { (s.lo[2], s.hi[2], s.lo[0], s.hi[0]) } else { (s.lo[0], s.hi[0], s.lo[2], s.hi[2]) };
            for row in r0..=r1 {
                let at = |i: i32| if axis == 0 { [i, y, row] } else { [row, y, i] };
                let mut i = a0;
                while i <= a1 {
                    let c = at(i);
                    if s.set.contains(&c) && unsup(c) {
                        let st = i;
                        while i < a1 && s.set.contains(&at(i + 1)) && unsup(at(i + 1)) {
                            i += 1;
                        }
                        let free_a = !solid(w.getp(at(st - 1)));
                        let free_b = !solid(w.getp(at(i + 1)));
                        runs.push(Run { axis, y, row, a: st, b: i, free_a, free_b });
                    }
                    i += 1;
                }
            }
        }
    }
    let mut bridge = false;
    let mut used = vec![false; runs.len()];
    for i in 0..runs.len() {
        if used[i] {
            continue;
        }
        let r = &runs[i];
        let len = r.b - r.a + 1;
        let cantilever = r.free_a || r.free_b;
        let too_long = if cantilever { len > max_over && !(r.free_a && r.free_b) } else { len > max_span };
        if !too_long {
            continue;
        }
        let mut group = vec![i];
        used[i] = true;
        let mut rows = (r.row, r.row);
        let (mut ga, mut gb) = (r.a, r.b);
        loop {
            let mut grew = false;
            for j in 0..runs.len() {
                if used[j] {
                    continue;
                }
                let q = &runs[j];
                if q.axis == r.axis && q.y == r.y && (q.row == rows.0 - 1 || q.row == rows.1 + 1) && q.a <= r.b && q.b >= r.a && q.b - q.a + 1 > max_span.min(max_over) {
                    used[j] = true;
                    group.push(j);
                    rows = (rows.0.min(q.row), rows.1.max(q.row));
                    ga = ga.min(q.a);
                    gb = gb.max(q.b);
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        let at = |i: i32, row: i32| if r.axis == 0 { [i, r.y, row] } else { [row, r.y, i] };
        let a = at(r.a, r.row);
        let b = at(r.b, r.row);
        let mid_i = (r.a + r.b) / 2;
        let mid = at(mid_i, r.row);
        let under_interior = inn.cols.contains(&[mid[0], mid[2]]);
        if !cantilever && under_interior && len <= max_span + 4 {
            continue;
        }
        let g = top_solid(w, mid[0], mid[2], mid[1] - 1);
        let over_water = (g + 1..mid[1]).any(|y| w.get(mid[0], y, mid[2]) == WATER);
        let width = rows.1 - rows.0 + 1;
        let block = support_of(w.getp(mid));
        let cells: Vec<[i32; 3]> = (r.a..=r.b).map(|i| at(i, r.row)).collect();
        if r.free_a && r.free_b {
            continue;
        }
        let glen = gb - ga + 1;
        let spots: Vec<i32> = if cantilever {
            let end = if r.free_a { ga } else { gb };
            let rest = glen - 1;
            let k = if rest > max_span { (rest - max_span + max_span) / (max_span + 1) } else { 0 };
            let mut v = vec![end];
            for j in 1..=k {
                v.push(if r.free_a { gb - (j * glen) / (k + 1) } else { ga + (j * glen) / (k + 1) });
            }
            v
        } else {
            let k = (glen - max_span + max_span) / (max_span + 1);
            (1..=k.max(1)).map(|j| ga + (j * (glen + 1)) / (k.max(1) + 1) - 1).collect()
        };
        let ops = pillars(w, &at, &spots, rows, block);
        if cantilever {
            out.push(issue("overhang", Severity::Warning, sid, format!("overhang of {} blocks sticks out unsupported from {} to {} (limit {})", len, p3(a), p3(b), max_over), if r.free_a { a } else { b }, cells, vec![ops]));
        } else if under_interior {
            out.push(issue("ceiling_span", Severity::Warning, sid, format!("ceiling spans {} blocks without support from {} to {} (limit {})", len, p3(a), p3(b), max_span + 4), mid, cells, vec![ops]));
        } else {
            bridge = true;
            out.push(issue(
                "span_unsupported",
                Severity::Error,
                sid,
                format!(
                    "bridge span unsupported over {} blocks from {} to {}{}{} (limit {}); add a pillar under {}",
                    len,
                    p3(a),
                    p3(b),
                    if width > 1 { format!(", {} wide", width) } else { String::new() },
                    if over_water { ", over water" } else { "" },
                    max_span,
                    p3(mid)
                ),
                mid,
                cells,
                vec![ops],
            ));
        }
    }
    bridge
}

fn stairs(w: &World, s: &S, g: Option<&Ground>, inside: &FxMap<[i32; 3], u32>, sid: usize, out: &mut Vec<Issue>) -> bool {
    let st: Vec<[i32; 3]> = s.cells.iter().copied().filter(|c| w.getp(*c) == STAIRS).collect();
    if st.is_empty() {
        return false;
    }
    let support = base_block(w, s);
    let set: FxSet<[i32; 3]> = st.iter().copied().collect();
    let mut seen: FxSet<[i32; 3]> = FxSet::default();
    for &p in &st {
        if seen.contains(&p) {
            continue;
        }
        let mut flight = Vec::new();
        let mut stack = vec![p];
        seen.insert(p);
        while let Some(c) = stack.pop() {
            flight.push(c);
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        let n = [c[0] + dx, c[1] + dy, c[2] + dz];
                        if set.contains(&n) && !seen.contains(&n) {
                            seen.insert(n);
                            stack.push(n);
                        }
                    }
                }
            }
        }
        flight.sort_by_key(|c| (c[1], c[2], c[0]));
        let fset: FxSet<[i32; 3]> = flight.iter().copied().collect();
        let mut steep: Vec<([i32; 3], i32, bool)> = Vec::new();
        let mut head: Vec<[i32; 3]> = Vec::new();
        let tops: Vec<[i32; 3]> = flight.iter().copied().filter(|c| !fset.contains(&[c[0], c[1] + 1, c[2]])).collect();
        for &c in &tops {
            if solid(w.get(c[0], c[1] + 1, c[2])) || solid(w.get(c[0], c[1] + 2, c[2])) {
                if !fset.contains(&[c[0], c[1] + 1, c[2]]) {
                    head.push(c);
                }
                continue;
            }
            let mut ok_approach = false;
            let mut lowest_rise = i32::MAX;
            let mut diag_only = false;
            for d in DIRS {
                let (nx, nz) = (c[0] + d[0], c[2] + d[1]);
                if nav::standable(w, nx, c[1], nz) && !solid(w.get(nx, c[1] + 2, nz)) || nav::standable(w, nx, c[1] + 1, nz) {
                    ok_approach = true;
                    break;
                }
                let g = top_solid(w, nx, nz, c[1] - 1);
                if !solid(w.get(nx, c[1], nz)) {
                    lowest_rise = lowest_rise.min(c[1] - g);
                }
            }
            if ok_approach {
                continue;
            }
            for dz in [-1, 1] {
                for dx in [-1, 1] {
                    if fset.contains(&[c[0] + dx, c[1] - 1, c[2] + dz]) {
                        diag_only = true;
                    }
                }
            }
            let is_bottom = c[1] == flight[0][1];
            if !is_bottom || lowest_rise >= 2 {
                steep.push((c, if lowest_rise == i32::MAX { 2 } else { lowest_rise }, diag_only));
            }
        }
        let (lo, hi) = match g {
            Some(g) => (g.lo, g.hi),
            None => ([s.lo[0] - 10, (s.lo[1] - 12).max(1), s.lo[2] - 10], [s.hi[0] + 10, (s.hi[1] + 6).min(HEIGHT - 2), s.hi[2] + 10]),
        };
        for (c, rise, diag) in steep {
            let msg = if diag {
                format!("stairs too steep at {}: the step below is only diagonally adjacent; walkers need a straight step", p3(c))
            } else {
                format!("stairs too steep at {}: rises {} blocks in one step (max 1)", p3(c), rise)
            };
            let start = up(c, 1);
            let col_ok = |_: i32, _: i32| true;
            let reach_goal = |p: [i32; 3]| g.map(|g| g.reach.contains_key(&p)).unwrap_or(false) || inside.contains_key(&p);
            let any_goal = |p: [i32; 3]| p[1] < start[1] && nav::standable(w, p[0], p[1], p[2]);
            let mut route = Route { w, lo, hi, col_ok: &col_ok, goal: &reach_goal, mine_placed: false, stoop: false, first: Vec::new() };
            let mut cands = Vec::new();
            let mut cells = vec![c];
            if let Some(legs) = route.search(&[start]) {
                cells.extend(legs.iter().filter_map(|l| l.stair));
                cands.push(legs_ops(&legs, support));
            }
            route.goal = &any_goal;
            if let Some(legs) = route.search(&[start]) {
                cands.push(legs_ops(&legs, support));
            }
            cands.push(vec![Op::Mine(c)]);
            out.push(issue("stairs_steep", Severity::Error, sid, msg, c, cells, cands));
        }
        for c in head {
            let blk = if solid(w.get(c[0], c[1] + 1, c[2])) { [c[0], c[1] + 1, c[2]] } else { [c[0], c[1] + 2, c[2]] };
            let clear: Vec<Op> = [up(c, 1), up(c, 2)].iter().filter(|p| solid(w.getp(**p)) && !has(w.getp(**p), UNBREAKABLE)).map(|p| Op::Mine(*p)).collect();
            out.push(issue(
                "stairs_headroom",
                Severity::Error,
                sid,
                format!("stairs blocked at {}: {} at {} leaves less than 2 blocks of headroom", p3(c), name(w.getp(blk)), p3(blk)),
                c,
                vec![c, blk],
                vec![clear, vec![Op::Mine(c)]],
            ));
        }
    }
    true
}

fn light_from(w: &World, light: &mut [u8], lo: [i32; 3], hi: [i32; 3], src: [i32; 3], level: u8) {
    let dim = [hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1];
    let idx = |p: [i32; 3]| ((p[1] - lo[1]) * dim[2] + (p[2] - lo[2])) as usize * dim[0] as usize + (p[0] - lo[0]) as usize;
    let mut q = VecDeque::new();
    if light[idx(src)] < level {
        light[idx(src)] = level;
    }
    q.push_back(src);
    while let Some(p) = q.pop_front() {
        let l = light[idx(p)];
        if l <= 1 {
            continue;
        }
        for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
            let n = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
            if (0..3).any(|k| n[k] < lo[k] || n[k] > hi[k]) || !light_passes(w.getp(n)) {
                continue;
            }
            let i = idx(n);
            if light[i] < l - 1 {
                light[i] = l - 1;
                q.push_back(n);
            }
        }
    }
}

fn rooms(w: &World, s: &S, inn: &Interior, sid: usize, kind: &str, min_light: u8, out: &mut Vec<Issue>) -> usize {
    let m = 15;
    let lo = [s.lo[0] - m, (s.lo[1] - m).max(0), s.lo[2] - m];
    let hi = [s.hi[0] + m, (s.hi[1] + m).min(HEIGHT - 1), s.hi[2] + m];
    let mut cells: FxSet<[i32; 3]> = FxSet::default();
    for c in &inn.cols {
        let top = inn.rain[c].max(inn.eave[c]).min(s.hi[1] + 1);
        let floor = floor_of(w, c[0], c[1], s.lo[1]).max(s.lo[1] - 1);
        for y in floor + 1..top {
            let b = w.get(c[0], y, c[1]);
            if !solid(b) && b != DOOR && b != WATER && y < HEIGHT {
                cells.insert([c[0], y, c[1]]);
            }
        }
    }
    if cells.is_empty() {
        return 0;
    }
    let dim = [hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1];
    let idx = |p: [i32; 3]| ((p[1] - lo[1]) * dim[2] + (p[2] - lo[2])) as usize * dim[0] as usize + (p[0] - lo[0]) as usize;
    let mut light = vec![0u8; (dim[0] * dim[1] * dim[2]) as usize];
    for y in lo[1]..=hi[1] {
        for z in lo[2]..=hi[2] {
            for x in lo[0]..=hi[0] {
                let e = emits(w.get(x, y, z));
                if e > 0 {
                    light_from(w, &mut light, lo, hi, [x, y, z], e);
                }
            }
        }
    }
    let mut seen: FxSet<[i32; 3]> = FxSet::default();
    let mut sorted: Vec<[i32; 3]> = cells.iter().copied().collect();
    sorted.sort_by_key(|c| (c[1], c[2], c[0]));
    let mut count = 0;
    for &p in &sorted {
        if seen.contains(&p) {
            continue;
        }
        let mut comp = Vec::new();
        let mut stack = vec![p];
        seen.insert(p);
        while let Some(c) = stack.pop() {
            comp.push(c);
            for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
                let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
                if cells.contains(&n) && !seen.contains(&n) {
                    seen.insert(n);
                    stack.push(n);
                }
            }
        }
        let floor: Vec<[i32; 3]> = comp.iter().copied().filter(|c| solid(w.get(c[0], c[1] - 1, c[2])) && !solid(w.get(c[0], c[1] + 1, c[2]))).collect();
        if comp.len() < 4 || floor.len() < 2 {
            continue;
        }
        let open_side = comp.iter().any(|c| {
            DIRS.iter().any(|d| {
                let n = [c[0] + d[0], c[1], c[2] + d[1]];
                let b = w.getp(n);
                !cells.contains(&n) && !solid(b) && b != DOOR
            })
        });
        if open_side {
            continue;
        }
        let (mut built, mut wild) = (0, 0);
        for c in &comp {
            for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
                let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
                if cells.contains(&n) || !solid(w.getp(n)) {
                    continue;
                }
                if w.is_placed(n[0], n[1], n[2]) {
                    built += 1;
                } else {
                    wild += 1;
                }
            }
        }
        if wild > built {
            continue;
        }
        count += 1;
        let mut a = [i32::MAX; 3];
        let mut b = [i32::MIN; 3];
        for c in &floor {
            for k in 0..3 {
                a[k] = a[k].min(c[k]);
                b[k] = b[k].max(c[k]);
            }
        }
        let maxl = comp.iter().map(|c| light[idx(*c)]).max().unwrap_or(0);
        let dark: Vec<[i32; 3]> = floor.iter().copied().filter(|c| light[idx(*c)] < min_light).collect();
        if maxl > 0 && dark.is_empty() {
            continue;
        }
        let cx = (a[0] + b[0]) as f64 / 2.0;
        let cz = (a[2] + b[2]) as f64 / 2.0;
        let near = |v: &[[i32; 3]], x: f64, z: f64| -> Option<[i32; 3]> {
            v.iter().copied().min_by(|p, q| {
                let dp = (p[0] as f64 - x).powi(2) + (p[2] as f64 - z).powi(2);
                let dq = (q[0] as f64 - x).powi(2) + (q[2] as f64 - z).powi(2);
                dp.partial_cmp(&dq).unwrap().then(p[1].cmp(&q[1])).then(p[2].cmp(&q[2])).then(p[0].cmp(&q[0]))
            })
        };
        let center = near(&floor, cx, cz).unwrap();
        let mut lit = light.clone();
        let mut torches: Vec<[i32; 3]> = Vec::new();
        while torches.len() < MAX_TORCHES {
            let need: Vec<[i32; 3]> = floor.iter().copied().filter(|c| lit[idx(*c)] < min_light).collect();
            let spots: Vec<[i32; 3]> = need.iter().copied().filter(|c| w.getp(*c) == AIR && !torches.contains(c)).collect();
            if need.is_empty() || spots.is_empty() {
                break;
            }
            let t = if torches.is_empty() && maxl == 0 && spots.contains(&center) {
                center
            } else {
                let mx = spots.iter().map(|c| c[0] as f64).sum::<f64>() / spots.len() as f64;
                let mz = spots.iter().map(|c| c[2] as f64).sum::<f64>() / spots.len() as f64;
                near(&spots, mx, mz).unwrap()
            };
            torches.push(t);
            light_from(w, &mut lit, lo, hi, t, emits(TORCH));
        }
        let ops: Vec<Op> = torches.iter().map(|t| Op::Place(TORCH, *t)).collect();
        let size = format!("{}x{}", b[0] - a[0] + 1, b[2] - a[2] + 1);
        if maxl == 0 {
            out.push(issue(
                "room_dark",
                Severity::Error,
                sid,
                format!("room has no light: the {} room of {} at {}-{} has {} floor cells and no torch or lamp reaches them", size, kind, p3(a), p3(b), floor.len()),
                center,
                vec![center],
                vec![ops],
            ));
            continue;
        }
        let worst = *dark.iter().min_by_key(|c| (light[idx(**c)], c[1], c[2], c[0])).unwrap();
        out.push(issue(
            "room_dim",
            Severity::Warning,
            sid,
            format!("room is dim: {} of {} floor cells are below light {}; darkest {} has light {}", dark.len(), floor.len(), min_light, p3(worst), light[idx(worst)]),
            worst,
            dark.clone(),
            vec![ops],
        ));
    }
    count
}

pub fn blueprint_diff(w: &World, bp: &Blueprint, at: [i32; 3], rot: i32) -> Diff {
    let mut d = Diff::default();
    for (p, want) in bp.each(at, rot) {
        let got = w.getp(p);
        if want == AIR {
            if got != AIR && got != WATER && !(got == FOLIAGE) {
                d.extra.push((p, got));
            } else {
                d.matching += 1;
            }
            continue;
        }
        d.expected += 1;
        if got == want {
            d.matching += 1;
        } else if got == AIR || got == WATER {
            d.missing.push((p, want));
        } else {
            d.wrong.push((p, want, got));
        }
    }
    d
}

fn runs_of(cells: &[([i32; 3], Block)], fill: bool) -> Vec<Op> {
    let mut v: Vec<([i32; 3], Block)> = cells.to_vec();
    v.sort_by_key(|(p, _)| (p[1], p[2], p[0]));
    let mut ops = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let (p, b) = v[i];
        let mut j = i;
        while fill && b != DOOR && j + 1 < v.len() && v[j + 1].1 == b && v[j + 1].0 == [v[j].0[0] + 1, p[1], p[2]] {
            j += 1;
        }
        if j > i {
            ops.push(Op::Fill(p, v[j].0, b, false));
        } else if b == AIR {
            ops.push(Op::Mine(p));
        } else {
            ops.push(Op::Place(b, p));
        }
        i = j + 1;
    }
    ops
}

fn diff_issues(w: &World, d: &Diff, out: &mut Vec<Issue>) {
    let creative = w.mode == Mode::Creative;
    let skip_upper = |p: [i32; 3], b: Block, all: &[([i32; 3], Block)]| b == DOOR && all.iter().any(|(q, c)| *c == DOOR && *q == up(p, -1));
    if !d.missing.is_empty() {
        let cells: Vec<[i32; 3]> = d.missing.iter().map(|m| m.0).collect();
        let want: Vec<([i32; 3], Block)> = d.missing.iter().copied().filter(|(p, b)| !skip_upper(*p, *b, &d.missing)).collect();
        let mut kinds: Vec<&str> = d.missing.iter().map(|m| name(m.1)).collect();
        kinds.sort();
        kinds.dedup();
        out.push(issue(
            "blueprint_missing",
            Severity::Error,
            0,
            format!("blueprint diff: {} blocks missing ({}) at {}", d.missing.len(), kinds.join(", "), plist(&cells, 8)),
            cells[0],
            cells,
            vec![runs_of(&want, creative)],
        ));
    }
    if !d.wrong.is_empty() {
        let cells: Vec<[i32; 3]> = d.wrong.iter().map(|m| m.0).collect();
        let desc: Vec<String> = d.wrong.iter().take(6).map(|(p, want, got)| format!("{} is {} not {}", p3(*p), name(*got), name(*want))).collect();
        let all: Vec<([i32; 3], Block)> = d.wrong.iter().map(|(p, want, _)| (*p, *want)).collect();
        let want: Vec<([i32; 3], Block)> = all.iter().copied().filter(|(p, b)| !skip_upper(*p, *b, &all)).collect();
        let ops = if creative {
            runs_of(&want, true)
        } else {
            want.iter().flat_map(|(p, b)| [Op::Mine(*p), Op::Place(*b, *p)]).collect()
        };
        out.push(issue(
            "blueprint_wrong",
            Severity::Error,
            0,
            format!("blueprint diff: {} blocks differ: {}{}", d.wrong.len(), desc.join("; "), if d.wrong.len() > 6 { format!("; and {} more", d.wrong.len() - 6) } else { String::new() }),
            cells[0],
            cells,
            vec![ops],
        ));
    }
    if !d.extra.is_empty() {
        let cells: Vec<[i32; 3]> = d.extra.iter().map(|m| m.0).collect();
        let mut clear: Vec<([i32; 3], Block)> = Vec::new();
        for (p, b) in &d.extra {
            if has(*b, UNBREAKABLE) || (*b == DOOR && clear.iter().any(|(q, _)| (q[1] - p[1]).abs() == 1 && q[0] == p[0] && q[2] == p[2] && w.getp(*q) == DOOR)) {
                continue;
            }
            clear.push((*p, AIR));
        }
        out.push(issue(
            "blueprint_extra",
            Severity::Warning,
            0,
            format!("blueprint diff: {} cells should be empty but hold blocks at {}", d.extra.len(), plist(&cells, 8)),
            cells[0],
            cells,
            vec![runs_of(&clear, creative)],
        ));
    }
}

fn first_num(s: &str, after: &str) -> i32 {
    s.split(after).nth(1).and_then(|t| t.split(' ').next()).and_then(|t| t.parse().ok()).unwrap_or(0)
}

fn group_runs(v: &mut Vec<Issue>, max_span: i32, max_over: i32) {
    for kind in ["ceiling_span", "overhang"] {
        let idx: Vec<usize> = (0..v.len()).filter(|&i| v[i].kind == kind).collect();
        if idx.len() < 2 {
            continue;
        }
        let mut parent: Vec<usize> = (0..idx.len()).collect();
        fn root(p: &mut Vec<usize>, i: usize) -> usize {
            let mut r = i;
            while p[r] != r {
                r = p[r];
            }
            p[i] = r;
            r
        }
        let sets: Vec<FxSet<[i32; 3]>> = idx.iter().map(|&i| v[i].cells.iter().copied().collect()).collect();
        for a in 0..idx.len() {
            for b in a + 1..idx.len() {
                let near = v[idx[a]].cells.iter().any(|c| {
                    (-1..=1).any(|dy| (-3..=3).any(|dz| (-3..=3).any(|dx| sets[b].contains(&[c[0] + dx, c[1] + dy, c[2] + dz]))))
                });
                if near {
                    let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                    if ra != rb {
                        parent[rb] = ra;
                    }
                }
            }
        }
        let mut groups: FxMap<usize, Vec<usize>> = FxMap::default();
        for k in 0..idx.len() {
            let r = root(&mut parent, k);
            groups.entry(r).or_default().push(idx[k]);
        }
        let mut drop: FxSet<usize> = FxSet::default();
        let mut keys: Vec<usize> = groups.keys().copied().collect();
        keys.sort();
        for r in keys {
            let g = &groups[&r];
            if g.len() < 2 {
                continue;
            }
            let head = g[0];
            let mut cells: Vec<[i32; 3]> = Vec::new();
            let mut ops: Vec<Op> = Vec::new();
            let mut longest = 0;
            for &i in g {
                cells.extend(v[i].cells.iter().copied());
                if let Some(c) = v[i].cands.first() {
                    ops.extend(c.iter().cloned());
                }
                longest = longest.max(if kind == "overhang" { first_num(&v[i].message, "overhang of ") } else { first_num(&v[i].message, "spans ") });
            }
            let (a, b) = bounds(&cells);
            let message = if kind == "overhang" {
                format!("{} overhangs of up to {} blocks stick out unsupported between {} and {} (limit {})", g.len(), longest, p3(a), p3(b), max_over)
            } else {
                format!("ceiling spans up to {} blocks without support across {} rows between {} and {} (limit {})", longest, g.len(), p3(a), p3(b), max_span + 4)
            };
            let at = v[head].at;
            let sid = v[head].structure;
            v[head] = issue(kind, Severity::Warning, sid, message, at, cells, vec![ops]);
            for &i in &g[1..] {
                drop.insert(i);
            }
        }
        let mut k = 0;
        v.retain(|_| {
            let keep = !drop.contains(&k);
            k += 1;
            keep
        });
    }
}

fn enclosed(s: &S, inn: &Interior) -> Option<([i32; 3], [i32; 3])> {
    if inn.cols.is_empty() {
        return None;
    }
    let (mut a, mut b) = ([i32::MAX; 2], [i32::MIN; 2]);
    for c in &inn.cols {
        a = [a[0].min(c[0]), a[1].min(c[1])];
        b = [b[0].max(c[0]), b[1].max(c[1])];
    }
    let (a, b) = ([a[0] - 1, a[1] - 1], [b[0] + 1, b[1] + 1]);
    let ys: Vec<i32> = s.cells.iter().filter(|c| c[0] >= a[0] && c[0] <= b[0] && c[2] >= a[1] && c[2] <= b[1]).map(|c| c[1]).collect();
    Some(([a[0], *ys.iter().min()?, a[1]], [b[0], *ys.iter().max()?, b[1]]))
}

fn structure(w: &World, s: &S, region: ([i32; 3], [i32; 3]), sid: usize, o: &Opts, out: &mut Vec<Issue>) -> StructureInfo {
    let inn = interior(w, s);
    let ds = door_bottoms(w, s);
    let walls = enclosed(s, &inn);
    let tower = walls.map(|(a, b)| {
        let h = inn.eave.values().copied().max().unwrap_or(a[1]) - a[1] + 1;
        let wd = (b[0] - a[0] + 1).max(b[2] - a[2] + 1);
        wd <= 16 && h >= 8 && h >= 2 * wd
    }) == Some(true);
    let kind_guess = if !inn.cols.is_empty() {
        if tower {
            "tower"
        } else if !ds.is_empty() {
            "house"
        } else {
            "building"
        }
    } else {
        "structure"
    };
    let has_stairs = s.cells.iter().any(|c| w.getp(*c) == STAIRS);
    let g = if !ds.is_empty() || has_stairs { Some(ground(w, s)) } else { None };
    let mut cols_doors: FxSet<[i32; 2]> = inn.cols.clone();
    cols_doors.extend(ds.iter().map(|d| [d[0], d[2]]));
    let inside = if !inn.cols.is_empty() && !ds.is_empty() {
        walk(w, &ds, [s.lo[0], s.lo[1], s.lo[2]], [s.hi[0], (s.hi[1] + 3).min(HEIGHT - 2), s.hi[2]], &|x, z| cols_doors.contains(&[x, z]))
    } else {
        FxMap::default()
    };
    let top = if !ds.is_empty() && !inside.is_empty() { find_top(w, s, &inn) } else { None };
    let top_ok = top.as_ref().map(|t| t.cells.iter().any(|c| inside.contains_key(c)));
    let mut hatch: FxSet<[i32; 2]> = FxSet::default();
    for c in &inn.cols {
        let e = inn.eave[c];
        let ladder = (e - 2..=e).any(|y| w.get(c[0], y, c[1]) == LADDER);
        let deck = top_ok == Some(true) && top.as_ref().map(|t| t.what == "roof deck").unwrap_or(false);
        let climb = deck && (e - 3..=e + 1).any(|y| inside.contains_key(&[c[0], y, c[1]]));
        if ladder || climb {
            hatch.insert(*c);
        }
    }
    let mut local = Vec::new();
    if !inn.cols.is_empty() {
        roof_holes(w, s, &inn, &hatch, sid, kind_guess, &mut local);
    }
    if let Some(g) = &g {
        doors(w, s, &inn, &ds, g, sid, &mut local);
    }
    if let (Some(t), Some(false)) = (&top, top_ok) {
        top_route(w, s, &inn, &ds, &inside, t, sid, kind_guess, &mut local);
    }
    let is_bridge = spans(w, s, &inn, sid, o.max_span, o.max_overhang, &mut local);
    group_runs(&mut local, o.max_span, o.max_overhang);
    stairs(w, s, g.as_ref(), &inside, sid, &mut local);
    let nrooms = if !inn.cols.is_empty() { rooms(w, s, &inn, sid, kind_guess, o.min_light, &mut local) } else { 0 };
    let kind = if kind_guess != "structure" {
        kind_guess
    } else if s.flat && !is_bridge {
        "path"
    } else if is_bridge || s.hi[0] - s.lo[0] >= 6 && s.hi[1] - s.lo[1] <= 2 || s.hi[2] - s.lo[2] >= 6 && s.hi[1] - s.lo[1] <= 2 {
        "bridge"
    } else if has_stairs {
        "stairs"
    } else if s.hi[1] - s.lo[1] >= 2 * (s.hi[0] - s.lo[0]).max(s.hi[2] - s.lo[2]).max(1) {
        "tower"
    } else {
        "structure"
    };
    floats(w, s, region, sid, kind, &mut local);
    for is in local.iter_mut() {
        if kind != kind_guess && is.message.starts_with("structure") {
            is.message = is.message.replacen("structure", kind, 1);
        }
    }
    out.extend(local);
    let walls = if kind == "tower" { walls.filter(|(a, b)| *a != s.lo || *b != s.hi) } else { None };
    StructureInfo { id: sid, kind, lo: s.lo, hi: s.hi, blocks: s.cells.len(), doors: ds.len(), rooms: nrooms, walls }
}

fn analyze(w: &World, o: &Opts) -> Report {
    let (lo, hi) = match (&o.region, &o.blueprint) {
        (Some(r), _) => (r.0, r.1),
        (None, Some((bp, at, rot))) => {
            let f = bp.footprint(*rot);
            ([at[0] - 2, (at[1] - 2).max(0), at[2] - 2], [at[0] + f[0] + 1, (at[1] + f[1] + 1).min(HEIGHT - 1), at[2] + f[2] + 1])
        }
        (None, None) => match w.placed_bounds() {
            Some((a, b)) => ([a[0] - 1, (a[1] - 1).max(0), a[2] - 1], [b[0] + 1, (b[1] + 1).min(HEIGHT - 1), b[2] + 1]),
            None => ([0, 0, 0], [-1, -1, -1]),
        },
    };
    let lo = [lo[0].min(hi[0]), lo[1].min(hi[1]).max(0), lo[2].min(hi[2])];
    let hi = [lo[0].max(hi[0]), hi[1].min(HEIGHT - 1), lo[2].max(hi[2])];
    let mut issues = Vec::new();
    let mut infos = Vec::new();
    if hi[0] >= lo[0] && hi[1] >= lo[1] && (hi[0] - lo[0]) as i64 * (hi[2] - lo[2]) as i64 <= 512 * 512 {
        for (i, s) in components(w, lo, hi).iter().enumerate() {
            infos.push(structure(w, s, (lo, hi), i + 1, o, &mut issues));
        }
    }
    let mut diff = None;
    if let Some((bp, at, rot)) = &o.blueprint {
        let d = blueprint_diff(w, bp, *at, *rot);
        diff_issues(w, &d, &mut issues);
        diff = Some(d);
    }
    let mut once: FxSet<(&'static str, [i32; 3], Vec<[i32; 3]>)> = FxSet::default();
    issues.retain(|i| once.insert((i.kind, i.at, i.cells.clone())));
    issues.sort_by_key(|i| (i.severity, i.structure, i.kind));
    Report { lo, hi, structures: infos, issues, diff, survival: w.mode == Mode::Survival }
}

fn tally(r: &Report) -> FxMap<(Severity, &'static str), usize> {
    let mut m: FxMap<(Severity, &'static str), usize> = FxMap::default();
    for i in &r.issues {
        *m.entry((i.severity, i.kind)).or_insert(0) += 1;
    }
    m
}

fn trial(w: &World, o: &Opts, ops: &[Op]) -> Option<Report> {
    let mut w2 = w.clone();
    w2.mode = Mode::Creative;
    if w2.agents.is_empty() {
        w2.agents.push(Agent::new("a", [0, HEIGHT - 2, 0]));
    }
    let res = actions::run_script(&mut w2, 0, &ops_text(ops), &mut |_| Err("fixes do not build blueprints".into()));
    if !res.iter().all(|(_, x)| x.ok) {
        return None;
    }
    Some(analyze(&w2, &Opts { verify: false, ..o.clone() }))
}

fn needs(w: &World, ops: &[Op]) -> Vec<(&'static str, u32)> {
    let mut v: Vec<(&'static str, u32)> = Vec::new();
    let mut add = |n: &'static str, k: u32| match v.iter_mut().find(|e| e.0 == n) {
        Some(e) => e.1 += k,
        None => v.push((n, k)),
    };
    for op in ops {
        match *op {
            Op::Place(b, p) => {
                if w.getp(p) != b {
                    add(name(b), 1);
                }
            }
            Op::Fill(a, c, b, keep) => {
                let mut n = 0;
                for y in a[1]..=c[1] {
                    for z in a[2]..=c[2] {
                        for x in a[0]..=c[0] {
                            let cur = w.get(x, y, z);
                            if if keep { cur == AIR || cur == WATER } else { cur != b } {
                                n += 1;
                            }
                        }
                    }
                }
                if n > 0 && b != AIR {
                    add(name(b), n);
                }
            }
            Op::Mine(p) => {
                let b = w.getp(p);
                if has(b, STONE_PICK) {
                    add("stone_pick", 0);
                } else if has(b, PICK) {
                    add("wood_pick", 0);
                }
            }
        }
    }
    v
}

fn ops_box(ops: &[Op]) -> Option<([i32; 3], [i32; 3])> {
    let mut v = Vec::new();
    for op in ops {
        match *op {
            Op::Place(_, p) | Op::Mine(p) => v.push(p),
            Op::Fill(a, b, _, _) => {
                v.push(a);
                v.push(b);
            }
        }
    }
    if v.is_empty() {
        None
    } else {
        Some(bounds(&v))
    }
}

fn local(r: &Report, o: &Opts, is: &Issue, ops: &[Op]) -> Opts {
    if is.structure == 0 {
        return Opts { verify: false, ..o.clone() };
    }
    let st = &r.structures[is.structure - 1];
    let (mut a, mut b) = (st.lo, st.hi);
    if let Some((p, q)) = ops_box(ops) {
        for k in 0..3 {
            a[k] = a[k].min(p[k]);
            b[k] = b[k].max(q[k]);
        }
    }
    let m = 12;
    let lo = [(a[0] - m).max(r.lo[0]), (a[1] - m).max(r.lo[1]), (a[2] - m).max(r.lo[2])];
    let hi = [(b[0] + m).min(r.hi[0]), (b[1] + m).min(r.hi[1]), (b[2] + m).min(r.hi[2])];
    Opts { region: Some((lo, hi)), blueprint: None, verify: false, ..o.clone() }
}

type Tally = FxMap<(Severity, &'static str), usize>;

fn par_map<T: Sync, R: Send>(par: bool, items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    #[cfg(target_arch = "wasm32")]
    let _ = par;
    #[cfg(not(target_arch = "wasm32"))]
    if par {
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(items.len()).min(16);
        if n > 1 {
            let next = std::sync::atomic::AtomicUsize::new(0);
            let out: Vec<std::sync::Mutex<Option<R>>> = items.iter().map(|_| std::sync::Mutex::new(None)).collect();
            std::thread::scope(|sc| {
                for _ in 0..n {
                    sc.spawn(|| loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= items.len() {
                            break;
                        }
                        let v = f(&items[i]);
                        *out[i].lock().unwrap() = Some(v);
                    });
                }
            });
            return out.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect();
        }
    }
    items.iter().map(f).collect()
}

fn region_key(lo: &Opts) -> (Option<([i32; 3], [i32; 3])>, bool) {
    (lo.region, lo.blueprint.is_some())
}

fn pick_fix(w: &World, r: &Report, o: &Opts, i: usize, cands: &[Vec<Op>], before: &[((Option<([i32; 3], [i32; 3])>, bool), Tally, usize)]) -> Option<usize> {
    let me = (r.issues[i].severity, r.issues[i].kind);
    let mut fallback = None;
    for (ci, c) in cands.iter().enumerate() {
        let lo = local(r, o, &r.issues[i], c);
        let key = region_key(&lo);
        let (base, base_warn) = before.iter().find(|x| x.0 == key).map(|x| (&x.1, x.2)).unwrap();
        let Some(r2) = trial(w, &lo, c) else { continue };
        let t2 = tally(&r2);
        let fine = t2.iter().all(|(k, n)| {
            let before = *base.get(k).unwrap_or(&0);
            if *k == me {
                *n < before
            } else {
                k.0 == Severity::Warning || *n <= before
            }
        }) && (t2.get(&me).copied().unwrap_or(0) < *base.get(&me).unwrap_or(&0));
        if !fine {
            continue;
        }
        if r2.warnings() <= base_warn {
            return Some(ci);
        }
        if fallback.is_none() {
            fallback = Some(ci);
        }
    }
    fallback
}

pub fn check(w: &World, o: &Opts) -> Report {
    let mut r = analyze(w, o);
    let cands: Vec<Vec<Vec<Op>>> = r.issues.iter_mut().map(|i| std::mem::take(&mut i.cands)).collect();
    let picks: Vec<Option<usize>> = if o.verify {
        let par = r.structures.iter().map(|s| s.blocks).sum::<usize>() >= 2000;
        let mut regions: Vec<Opts> = Vec::new();
        for (i, cs) in cands.iter().enumerate() {
            for c in cs {
                let lo = local(&r, o, &r.issues[i], c);
                if !regions.iter().any(|x| region_key(x) == region_key(&lo)) {
                    regions.push(lo);
                }
            }
        }
        let before: Vec<((Option<([i32; 3], [i32; 3])>, bool), Tally, usize)> = par_map(par, &regions, |lo| {
            let b = analyze(w, lo);
            (region_key(lo), tally(&b), b.warnings())
        });
        let idx: Vec<usize> = (0..cands.len()).filter(|&i| !cands[i].is_empty()).collect();
        let got = par_map(par, &idx, |&i| pick_fix(w, &r, o, i, &cands[i], &before));
        let mut picks = vec![None; cands.len()];
        for (k, &i) in idx.iter().enumerate() {
            picks[i] = got[k];
        }
        picks
    } else {
        vec![None; cands.len()]
    };
    for (i, cs) in cands.into_iter().enumerate() {
        if cs.is_empty() {
            continue;
        }
        let pick = picks[i];
        let ci = pick.unwrap_or(0);
        let is = &mut r.issues[i];
        is.verified = pick.is_some();
        is.ops = cs[ci].clone();
        is.fix = ops_text(&is.ops);
        if r.survival {
            is.needs = needs(w, &is.ops);
        }
    }
    r
}

pub fn apply_fixes(w: &mut World, r: &Report, ai: usize, load_bp: &mut dyn FnMut(&str) -> Result<Blueprint, String>) -> (String, bool) {
    let todo: Vec<&Issue> = r.issues.iter().filter(|i| !i.fix.is_empty()).collect();
    let mut s = format!("--fix: applying {} fix{}\n", todo.len(), if todo.len() == 1 { "" } else { "es" });
    let mut all = true;
    for i in todo {
        let res = actions::run_script(w, ai, &i.fix, load_bp);
        match res.iter().find(|(l, o)| !o.ok && !l.is_empty()) {
            None => s.push_str(&format!("  ok    {:<17} {} action{}\n", i.kind, res.len(), if res.len() == 1 { "" } else { "s" })),
            Some((l, o)) => {
                all = false;
                s.push_str(&format!("  FAIL  {:<17} {}: {}\n", i.kind, l, o.msg));
            }
        }
    }
    (s, all)
}

impl Report {
    pub fn errors(&self) -> usize {
        self.issues.iter().filter(|i| i.severity == Severity::Error).count()
    }
    pub fn warnings(&self) -> usize {
        self.issues.iter().filter(|i| i.severity == Severity::Warning).count()
    }
    pub fn ok(&self) -> bool {
        self.errors() == 0
    }

    pub fn text(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!(
            "voxyard check: {}  {} {}, {} {}  ({} {}, region {}-{})\n",
            if self.ok() { "PASS" } else { "FAIL" },
            self.errors(),
            if self.errors() == 1 { "error" } else { "errors" },
            self.warnings(),
            if self.warnings() == 1 { "warning" } else { "warnings" },
            self.structures.len(),
            if self.structures.len() == 1 { "structure" } else { "structures" },
            p3(self.lo),
            p3(self.hi)
        ));
        if let Some(d) = &self.diff {
            s.push_str(&format!("blueprint: {}/{} blocks match, {} missing, {} wrong, {} extra\n", d.matching.min(d.expected), d.expected, d.missing.len(), d.wrong.len(), d.extra.len()));
        }
        for st in &self.structures {
            s.push_str(&format!(
                "#{} {}  {}x{}x{}  {}-{}  {} blocks{}{}{}\n",
                st.id,
                st.kind,
                st.hi[0] - st.lo[0] + 1,
                st.hi[1] - st.lo[1] + 1,
                st.hi[2] - st.lo[2] + 1,
                p3(st.lo),
                p3(st.hi),
                st.blocks,
                if st.doors > 0 { format!(", {} door{}", st.doors, if st.doors == 1 { "" } else { "s" }) } else { String::new() },
                if st.rooms > 0 { format!(", {} room{}", st.rooms, if st.rooms == 1 { "" } else { "s" }) } else { String::new() },
                match st.walls {
                    Some((a, b)) => format!(", tower walls {}-{}", p3(a), p3(b)),
                    None => String::new(),
                }
            ));
            for i in self.issues.iter().filter(|i| i.structure == st.id) {
                push_issue(&mut s, i);
            }
        }
        for i in self.issues.iter().filter(|i| i.structure == 0) {
            push_issue(&mut s, i);
        }
        s
    }

    pub fn json(&self) -> Json {
        let structures: Vec<Json> = self
            .structures
            .iter()
            .map(|st| {
                let mut j = Json::obj().set("id", st.id).set("kind", st.kind).set("lo", st.lo).set("hi", st.hi).set("blocks", st.blocks).set("doors", st.doors).set("rooms", st.rooms);
                if let Some((a, b)) = st.walls {
                    j.push("walls", Json::obj().set("lo", a).set("hi", b));
                }
                j
            })
            .collect();
        let issues: Vec<Json> = self
            .issues
            .iter()
            .map(|i| {
                let mut j = Json::obj()
                    .set("kind", i.kind)
                    .set("severity", i.severity.name())
                    .set("structure", i.structure)
                    .set("message", i.message.as_str())
                    .set("at", i.at)
                    .set("cells", Json::Arr(i.cells.iter().map(|c| Json::from(*c)).collect()))
                    .set("fix", i.fix.as_str())
                    .set("fix_verified", i.verified);
                if let Some(n) = &i.no_fix {
                    j.push("no_fix", n.as_str());
                }
                if self.survival && !i.ops.is_empty() {
                    j.push("needs", Json::Obj(i.needs.iter().map(|(n, k)| (n.to_string(), Json::from(*k))).collect()));
                }
                j
            })
            .collect();
        let mut j = Json::obj()
            .set("ok", self.ok())
            .set("errors", self.errors())
            .set("warnings", self.warnings())
            .set("region", Json::obj().set("lo", self.lo).set("hi", self.hi))
            .set("structures", structures)
            .set("issues", issues);
        if let Some(d) = &self.diff {
            let cell = |p: [i32; 3], b: Block| Json::obj().set("at", p).set("block", name(b));
            j.push(
                "blueprint",
                Json::obj()
                    .set("expected", d.expected)
                    .set("matching", d.matching)
                    .set("missing", Json::Arr(d.missing.iter().map(|(p, b)| cell(*p, *b)).collect()))
                    .set("wrong", Json::Arr(d.wrong.iter().map(|(p, want, got)| Json::obj().set("at", *p).set("want", name(*want)).set("got", name(*got))).collect()))
                    .set("extra", Json::Arr(d.extra.iter().map(|(p, b)| cell(*p, *b)).collect())),
            );
        }
        j
    }
}

fn needs_text(v: &[(&'static str, u32)]) -> String {
    v.iter().map(|(n, k)| if *k == 0 { format!("a {}", n) } else { format!("{} {}", k, n) }).collect::<Vec<_>>().join(", ")
}

fn push_issue(s: &mut String, i: &Issue) {
    s.push_str(&format!("  {:<7} {:<17} {}\n", i.severity.name(), i.kind, i.message));
    if !i.fix.is_empty() {
        s.push_str(&format!("          fix: {}\n", i.fix));
        if !i.needs.is_empty() {
            s.push_str(&format!("          needs: {} (survival: carry them and stand within 5 blocks of each cell)\n", needs_text(&i.needs)));
        }
    } else if let Some(n) = &i.no_fix {
        s.push_str(&format!("          no fix: {}\n", n));
    }
}
