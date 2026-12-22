use crate::block::*;
use crate::blueprint::Blueprint;
use crate::json::Json;
use crate::nav;
use crate::terrain::HEIGHT;
use crate::world::{FxMap, FxSet, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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

#[derive(Clone, Debug)]
pub struct Issue {
    pub kind: &'static str,
    pub severity: Severity,
    pub structure: usize,
    pub message: String,
    pub at: [i32; 3],
    pub cells: Vec<[i32; 3]>,
    pub fix: String,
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
}

#[derive(Clone, Debug)]
pub struct Opts {
    pub region: Option<([i32; 3], [i32; 3])>,
    pub blueprint: Option<(Blueprint, [i32; 3], i32)>,
    pub max_span: i32,
    pub max_overhang: i32,
    pub min_light: u8,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { region: None, blueprint: None, max_span: 8, max_overhang: 4, min_light: 7 }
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

struct S {
    cells: Vec<[i32; 3]>,
    set: FxSet<[i32; 3]>,
    lo: [i32; 3],
    hi: [i32; 3],
}

fn components(w: &World, lo: [i32; 3], hi: [i32; 3]) -> Vec<S> {
    let pts = w.placed_in(lo, hi);
    let all: FxSet<[i32; 3]> = pts.iter().copied().collect();
    let mut seen: FxSet<[i32; 3]> = FxSet::default();
    let mut out = Vec::new();
    for &p in &pts {
        if seen.contains(&p) {
            continue;
        }
        let mut stack = vec![p];
        seen.insert(p);
        let mut cells = Vec::new();
        while let Some(c) = stack.pop() {
            cells.push(c);
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        let n = [c[0] + dx, c[1] + dy, c[2] + dz];
                        if all.contains(&n) && !seen.contains(&n) {
                            seen.insert(n);
                            stack.push(n);
                        }
                    }
                }
            }
        }
        cells.sort_by_key(|c| (c[1], c[2], c[0]));
        let mut a = [i32::MAX; 3];
        let mut b = [i32::MIN; 3];
        for c in &cells {
            for k in 0..3 {
                a[k] = a[k].min(c[k]);
                b[k] = b[k].max(c[k]);
            }
        }
        let set = cells.iter().copied().collect();
        out.push(S { cells, set, lo: a, hi: b });
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.cells.len()));
    out
}

struct Interior {
    cols: FxSet<[i32; 2]>,
    rain: FxMap<[i32; 2], i32>,
    eave: FxMap<[i32; 2], i32>,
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
    let mut wall_top: FxMap<[i32; 2], i32> = FxMap::default();
    for c in &s.cells {
        if c[1] > lo[1] && c[1] < hi[1] {
            let e = wall_top.entry([c[0], c[2]]).or_insert(i32::MIN);
            *e = (*e).max(c[1]);
        }
    }
    let mut col_top: FxMap<[i32; 2], i32> = FxMap::default();
    for c in &s.cells {
        let e = col_top.entry([c[0], c[2]]).or_insert(i32::MIN);
        *e = (*e).max(c[1]);
    }
    let mut cols = FxSet::default();
    let mut rain = FxMap::default();
    let mut eave = FxMap::default();
    for z in lo[2]..=hi[2] {
        for x in lo[0]..=hi[0] {
            let mut tops = [i32::MIN; 4];
            let dirs = [[1, 0], [-1, 0], [0, 1], [0, -1]];
            let mut all = true;
            for (k, d) in dirs.iter().enumerate() {
                let (mut cx, mut cz) = (x + d[0], z + d[1]);
                let mut found = false;
                while cx >= lo[0] && cx <= hi[0] && cz >= lo[2] && cz <= hi[2] {
                    if wall_top.contains_key(&[cx, cz]) {
                        tops[k] = *col_top.get(&[cx, cz]).unwrap_or(&lo[1]);
                        found = true;
                        break;
                    }
                    cx += d[0];
                    cz += d[1];
                }
                if !found {
                    all = false;
                    break;
                }
            }
            if !all {
                continue;
            }
            let has_air = (lo[1] + 1..hi[1]).any(|y| !solid(w.get(x, y, z)));
            if !has_air {
                continue;
            }
            cols.insert([x, z]);
            rain.insert([x, z], top_solid(w, x, z, HEIGHT - 1));
            eave.insert([x, z], *tops.iter().min().unwrap());
        }
    }
    Interior { cols, rain, eave }
}

fn floor_of(w: &World, x: i32, z: i32, below: i32) -> i32 {
    top_solid(w, x, z, below)
}

fn roof_holes(w: &World, s: &S, inn: &Interior, sid: usize, kind: &str, out: &mut Vec<Issue>) {
    let mut holes: Vec<[i32; 3]> = Vec::new();
    let mut roofed = 0;
    let mut cols: Vec<[i32; 2]> = inn.cols.iter().copied().collect();
    cols.sort_by_key(|c| (c[1], c[0]));
    for c in &cols {
        let r = inn.rain[c];
        let e = inn.eave[c];
        if r >= e - 1 {
            roofed += 1;
            continue;
        }
        let roofed_at = |n: [i32; 2]| -> Option<i32> {
            match inn.rain.get(&n) {
                Some(&nr) if nr >= inn.eave[&n] - 1 => Some(nr),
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
            for d in nav::DIRS4 {
                let b = w.get(h[0] + d[0], h[1], h[2] + d[1]);
                if solid(b) && w.is_placed(h[0] + d[0], h[1], h[2] + d[1]) {
                    *counts.entry(b).or_insert(0) += 1;
                }
            }
        }
        let mut v: Vec<(Block, usize)> = counts.into_iter().collect();
        v.sort_by_key(|(b, n)| (std::cmp::Reverse(*n), *b));
        v.first().map(|x| x.0).unwrap_or(PLANKS)
    };
    let fix: Vec<String> = holes.iter().map(|h| format!("place {} {} {} {}", name(roof_block), h[0], h[1], h[2])).collect();
    let total = holes.len() + roofed;
    if roofed == 0 || holes.len() * 2 > total && holes.len() > 4 {
        out.push(Issue {
            kind: "roof_missing",
            severity: Severity::Error,
            structure: sid,
            message: format!("{} has no roof over {} of {} interior cells", kind, holes.len(), total),
            at: holes[0],
            cells: holes.clone(),
            fix: format!("fill {} {} {} {} {} {} {}", s.lo[0], s.hi[1].max(holes[0][1]), s.lo[2], s.hi[0], s.hi[1].max(holes[0][1]), s.hi[2], name(roof_block)),
        });
        return;
    }
    out.push(Issue {
        kind: "roof_hole",
        severity: Severity::Error,
        structure: sid,
        message: format!("{} has {} {} in the roof at {}", kind, holes.len(), if holes.len() == 1 { "hole" } else { "holes" }, plist(&holes, 8)),
        at: holes[0],
        cells: holes.clone(),
        fix: fix.join("; "),
    });
}

fn door_bottoms(w: &World, s: &S) -> Vec<[i32; 3]> {
    s.cells.iter().copied().filter(|c| w.getp(*c) == DOOR && w.get(c[0], c[1] - 1, c[2]) != DOOR).collect()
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

fn doors(w: &World, s: &S, inn: &Interior, sid: usize, out: &mut Vec<Issue>) -> usize {
    let ds = door_bottoms(w, s);
    if ds.is_empty() {
        return 0;
    }
    let m = 10;
    let lo = [s.lo[0] - m, (s.lo[1] - 12).max(1), s.lo[2] - m];
    let hi = [s.hi[0] + m, (s.hi[1] + 6).min(HEIGHT - 2), s.hi[2] + m];
    let seeds = ground_seeds(w, lo, hi, s);
    let reach = nav::reachable_set(w, &seeds, lo, hi);
    for d in &ds {
        if reach.contains_key(d) {
            continue;
        }
        let mut best: Option<(i32, [i32; 3], [i32; 2])> = None;
        let mut blocked: Option<([i32; 3], Block)> = None;
        for dir in nav::DIRS4 {
            let f = [d[0] + dir[0], d[1], d[2] + dir[1]];
            if inn.cols.contains(&[f[0], f[2]]) {
                continue;
            }
            if solid(w.getp(f)) {
                if blocked.is_none() {
                    blocked = Some((f, w.getp(f)));
                }
                continue;
            }
            let g = top_solid(w, f[0], f[2], d[1]);
            let gap = d[1] - (g + 1);
            if best.map(|b| gap < b.0).unwrap_or(true) {
                best = Some((gap, [f[0], g, f[2]], dir));
            }
        }
        let (message, fix, cells) = match best {
            Some((gap, g, dir)) if gap >= 2 => {
                let mut steps = Vec::new();
                let mut fix = Vec::new();
                let support = {
                    let mut counts: FxMap<Block, usize> = FxMap::default();
                    for c in s.cells.iter().filter(|c| c[1] == s.lo[1]) {
                        let b = w.getp(*c);
                        if solid(b) && b != GLASS {
                            *counts.entry(b).or_insert(0) += 1;
                        }
                    }
                    let mut v: Vec<(Block, usize)> = counts.into_iter().collect();
                    v.sort_by_key(|(b, n)| (std::cmp::Reverse(*n), *b));
                    v.first().map(|x| x.0).unwrap_or(RUBBLE)
                };
                let mut level = d[1];
                for j in 1..=16 {
                    let c = [d[0] + dir[0] * j, level - 1, d[2] + dir[1] * j];
                    let g = top_solid(w, c[0], c[2], level + 1);
                    if g + 1 >= level || solid(w.getp(c)) {
                        break;
                    }
                    steps.push(c);
                    fix.push(format!("place stairs {} {} {}", c[0], c[1], c[2]));
                    if g + 1 <= c[1] - 1 {
                        fix.push(format!("fill {} {} {} {} {} {} {}", c[0], g + 1, c[2], c[0], c[1] - 1, c[2], name(support)));
                    }
                    let next = [c[0] + dir[0], c[2] + dir[1]];
                    let gn = top_solid(w, next[0], next[1], level);
                    level -= 1;
                    if gn + 1 >= level {
                        break;
                    }
                }
                (
                    format!("door at {} unreachable from ground: its threshold is {} blocks above the ground at {} and no stairs or ladder lead up to it", p3(*d), gap, p3(g)),
                    fix.join("; "),
                    steps,
                )
            }
            Some((gap, g, _)) if gap <= 0 && blocked.is_none() => (
                format!("door at {} unreachable from ground: no walkable path from the ground near {} within {} blocks", p3(*d), p3(g), m),
                String::new(),
                vec![],
            ),
            _ => match blocked {
                Some((f, b)) => (format!("door at {} unreachable from ground: it opens into {} at {}", p3(*d), name(b), p3(f)), format!("mine {} {} {}; mine {} {} {}", f[0], f[1], f[2], f[0], f[1] + 1, f[2]), vec![f]),
                None => (format!("door at {} unreachable from ground: no walkable path within {} blocks", p3(*d), m), String::new(), vec![]),
            },
        };
        let mut cells = cells;
        cells.insert(0, *d);
        out.push(Issue { kind: "door_unreachable", severity: Severity::Error, structure: sid, message, at: *d, cells, fix });
    }
    ds.len()
}

fn floats(w: &World, s: &S, sid: usize, kind: &str, out: &mut Vec<Issue>) {
    let mut on_water = false;
    for c in &s.cells {
        for d in [[0, -1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0]] {
            let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
            if s.set.contains(&n) || w.is_placed(n[0], n[1], n[2]) {
                continue;
            }
            let b = w.getp(n);
            if solid(b) {
                return;
            }
            if b == WATER && d[1] == -1 {
                on_water = true;
            }
        }
    }
    let low = s.cells.iter().copied().min_by_key(|c| (c[1], c[2], c[0])).unwrap();
    let g = top_solid(w, low[0], low[2], low[1] - 1);
    let gap = low[1] - g - 1;
    let bname = name(w.getp(low));
    let support = if solid(w.getp(low)) { bname } else { "rubble" };
    let fix = if gap > 0 { format!("fill {} {} {} {} {} {} {}", low[0], g + 1, low[2], low[0], low[1] - 1, low[2], support) } else { String::new() };
    out.push(Issue {
        kind: "floats",
        severity: Severity::Error,
        structure: sid,
        message: format!(
            "{} floats: {} blocks touch nothing natural{}; its lowest block {} is {} blocks above the {} at {}",
            kind,
            s.cells.len(),
            if on_water { " (it rests on water)" } else { "" },
            p3(low),
            gap,
            name(w.get(low[0], g, low[2])),
            p3([low[0], g, low[2]])
        ),
        at: low,
        cells: vec![low],
        fix,
    });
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
                        while i + 1 <= a1 && s.set.contains(&at(i + 1)) && unsup(at(i + 1)) {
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
        let g = top_solid(w, mid[0], mid[2], mid[1] - 1);
        let over_water = (g + 1..mid[1]).any(|y| w.get(mid[0], y, mid[2]) == WATER);
        let width = rows.1 - rows.0 + 1;
        let bname = name(w.getp(mid));
        let (m0, m1) = (at(mid_i, rows.0), at(mid_i, rows.1));
        let pillar = if mid[1] - 1 >= g + 1 { format!("fill {} {} {} {} {} {} {}", m0[0], g + 1, m0[2], m1[0], mid[1] - 1, m1[2], if bname == "glass" { "rubble" } else { bname }) } else { String::new() };
        let cells: Vec<[i32; 3]> = (r.a..=r.b).map(|i| at(i, r.row)).collect();
        if r.free_a && r.free_b {
            continue;
        }
        if cantilever {
            out.push(Issue {
                kind: "overhang",
                severity: Severity::Warning,
                structure: sid,
                message: format!("overhang of {} blocks sticks out unsupported from {} to {} (limit {})", len, p3(a), p3(b), max_over),
                at: if r.free_a { a } else { b },
                cells,
                fix: pillar,
            });
        } else if under_interior {
            out.push(Issue {
                kind: "ceiling_span",
                severity: Severity::Warning,
                structure: sid,
                message: format!("ceiling spans {} blocks without support from {} to {} (limit {})", len, p3(a), p3(b), max_span),
                at: mid,
                cells,
                fix: pillar,
            });
        } else {
            bridge = true;
            out.push(Issue {
                kind: "span_unsupported",
                severity: Severity::Error,
                structure: sid,
                message: format!(
                    "bridge span unsupported over {} blocks from {} to {}{}{} (limit {}); add a pillar under {}",
                    len,
                    p3(a),
                    p3(b),
                    if width > 1 { format!(", {} wide", width) } else { String::new() },
                    if over_water { ", over water" } else { "" },
                    max_span,
                    p3(mid)
                ),
                at: mid,
                cells,
                fix: pillar,
            });
        }
    }
    bridge
}

fn stairs(w: &World, s: &S, sid: usize, out: &mut Vec<Issue>) -> bool {
    let st: Vec<[i32; 3]> = s.cells.iter().copied().filter(|c| w.getp(*c) == STAIRS).collect();
    if st.is_empty() {
        return false;
    }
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
            for d in nav::DIRS4 {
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
        for (c, rise, diag) in steep {
            let msg = if diag {
                format!("stairs too steep at {}: the step below is only diagonally adjacent; walkers need a straight step", p3(c))
            } else {
                format!("stairs too steep at {}: rises {} blocks in one step (max 1)", p3(c), rise)
            };
            out.push(Issue { kind: "stairs_steep", severity: Severity::Error, structure: sid, message: msg, at: c, cells: vec![c], fix: String::new() });
        }
        for c in head {
            let blk = if solid(w.get(c[0], c[1] + 1, c[2])) { [c[0], c[1] + 1, c[2]] } else { [c[0], c[1] + 2, c[2]] };
            out.push(Issue {
                kind: "stairs_headroom",
                severity: Severity::Error,
                structure: sid,
                message: format!("stairs blocked at {}: {} at {} leaves less than 2 blocks of headroom", p3(c), name(w.getp(blk)), p3(blk)),
                at: c,
                cells: vec![c, blk],
                fix: format!("mine {} {} {}", blk[0], blk[1], blk[2]),
            });
        }
    }
    true
}

fn rooms(w: &World, s: &S, inn: &Interior, sid: usize, kind: &str, min_light: u8, out: &mut Vec<Issue>) -> usize {
    let mut cells: FxSet<[i32; 3]> = FxSet::default();
    for c in &inn.cols {
        let top = inn.rain[c].max(inn.eave[c]);
        let floor = floor_of(w, c[0], c[1], s.lo[1]);
        for y in floor + 1..top {
            let b = w.get(c[0], y, c[1]);
            if !solid(b) && b != DOOR && y < HEIGHT {
                cells.insert([c[0], y, c[1]]);
            }
        }
    }
    if cells.is_empty() {
        return 0;
    }
    let m = 15;
    let lo = [s.lo[0] - m, (s.lo[1] - m).max(0), s.lo[2] - m];
    let hi = [s.hi[0] + m, (s.hi[1] + m).min(HEIGHT - 1), s.hi[2] + m];
    let dim = [hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1];
    let idx = |p: [i32; 3]| ((p[1] - lo[1]) * dim[2] + (p[2] - lo[2])) as usize * dim[0] as usize + (p[0] - lo[0]) as usize;
    let mut light = vec![0u8; (dim[0] * dim[1] * dim[2]) as usize];
    let mut q = std::collections::VecDeque::new();
    for y in lo[1]..=hi[1] {
        for z in lo[2]..=hi[2] {
            for x in lo[0]..=hi[0] {
                let e = emits(w.get(x, y, z));
                if e > 0 {
                    light[idx([x, y, z])] = e;
                    q.push_back([x, y, z]);
                }
            }
        }
    }
    while let Some(p) = q.pop_front() {
        let l = light[idx(p)];
        if l <= 1 {
            continue;
        }
        for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
            let n = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
            if (0..3).any(|k| n[k] < lo[k] || n[k] > hi[k]) {
                continue;
            }
            if !light_passes(w.getp(n)) {
                continue;
            }
            let i = idx(n);
            if light[i] < l - 1 {
                light[i] = l - 1;
                q.push_back(n);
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
            nav::DIRS4.iter().any(|d| {
                let n = [c[0] + d[0], c[1], c[2] + d[1]];
                let b = w.getp(n);
                !cells.contains(&n) && !solid(b) && b != DOOR
            })
        });
        if open_side {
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
        let cx = (a[0] + b[0]) as f64 / 2.0;
        let cz = (a[2] + b[2]) as f64 / 2.0;
        let center = *floor.iter().min_by(|p, q| {
            let dp = (p[0] as f64 - cx).powi(2) + (p[2] as f64 - cz).powi(2);
            let dq = (q[0] as f64 - cx).powi(2) + (q[2] as f64 - cz).powi(2);
            dp.partial_cmp(&dq).unwrap().then(p[1].cmp(&q[1]))
        }).unwrap();
        let size = format!("{}x{}", b[0] - a[0] + 1, b[2] - a[2] + 1);
        if maxl == 0 {
            out.push(Issue {
                kind: "room_dark",
                severity: Severity::Error,
                structure: sid,
                message: format!("room has no light: the {} room of {} at {}-{} has {} floor cells and no torch or lamp reaches them", size, kind, p3(a), p3(b), floor.len()),
                at: center,
                cells: vec![center],
                fix: format!("place torch {} {} {}", center[0], center[1], center[2]),
            });
            continue;
        }
        let dark: Vec<[i32; 3]> = floor.iter().copied().filter(|c| light[idx(*c)] < min_light).collect();
        if !dark.is_empty() {
            let worst = *dark.iter().min_by_key(|c| (light[idx(**c)], c[1], c[2], c[0])).unwrap();
            out.push(Issue {
                kind: "room_dim",
                severity: Severity::Warning,
                structure: sid,
                message: format!("room is dim: {} of {} floor cells are below light {}; darkest {} has light {}", dark.len(), floor.len(), min_light, p3(worst), light[idx(worst)]),
                at: worst,
                cells: dark.clone(),
                fix: format!("place torch {} {} {}", worst[0], worst[1], worst[2]),
            });
        }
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

fn diff_issues(d: &Diff, out: &mut Vec<Issue>) {
    if !d.missing.is_empty() {
        let cells: Vec<[i32; 3]> = d.missing.iter().map(|m| m.0).collect();
        let fix: Vec<String> = d.missing.iter().take(64).map(|(p, b)| format!("place {} {} {} {}", name(*b), p[0], p[1], p[2])).collect();
        let mut kinds: Vec<&str> = d.missing.iter().map(|m| name(m.1)).collect();
        kinds.sort();
        kinds.dedup();
        out.push(Issue {
            kind: "blueprint_missing",
            severity: Severity::Error,
            structure: 0,
            message: format!("blueprint diff: {} blocks missing ({}) at {}", d.missing.len(), kinds.join(", "), plist(&cells, 8)),
            at: cells[0],
            cells,
            fix: fix.join("; "),
        });
    }
    if !d.wrong.is_empty() {
        let cells: Vec<[i32; 3]> = d.wrong.iter().map(|m| m.0).collect();
        let desc: Vec<String> = d.wrong.iter().take(6).map(|(p, want, got)| format!("{} is {} not {}", p3(*p), name(*got), name(*want))).collect();
        let fix: Vec<String> = d.wrong.iter().take(32).map(|(p, want, _)| format!("mine {} {} {}; place {} {} {} {}", p[0], p[1], p[2], name(*want), p[0], p[1], p[2])).collect();
        out.push(Issue {
            kind: "blueprint_wrong",
            severity: Severity::Error,
            structure: 0,
            message: format!("blueprint diff: {} blocks differ: {}{}", d.wrong.len(), desc.join("; "), if d.wrong.len() > 6 { format!("; and {} more", d.wrong.len() - 6) } else { String::new() }),
            at: cells[0],
            cells,
            fix: fix.join("; "),
        });
    }
    if !d.extra.is_empty() {
        let cells: Vec<[i32; 3]> = d.extra.iter().map(|m| m.0).collect();
        let fix: Vec<String> = d.extra.iter().take(32).map(|(p, _)| format!("mine {} {} {}", p[0], p[1], p[2])).collect();
        out.push(Issue {
            kind: "blueprint_extra",
            severity: Severity::Warning,
            structure: 0,
            message: format!("blueprint diff: {} cells should be empty but hold blocks at {}", d.extra.len(), plist(&cells, 8)),
            at: cells[0],
            cells,
            fix: fix.join("; "),
        });
    }
}

pub fn check(w: &World, o: &Opts) -> Report {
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
            let sid = i + 1;
            let inn = interior(w, s);
            let ndoors = door_bottoms(w, s).len();
            let kind_guess = if !inn.cols.is_empty() {
                if ndoors > 0 {
                    "house"
                } else {
                    "building"
                }
            } else {
                "structure"
            };
            let mut local = Vec::new();
            if !inn.cols.is_empty() {
                roof_holes(w, s, &inn, sid, kind_guess, &mut local);
            }
            doors(w, s, &inn, sid, &mut local);
            let is_bridge = spans(w, s, &inn, sid, o.max_span, o.max_overhang, &mut local);
            let has_stairs = stairs(w, s, sid, &mut local);
            let nrooms = if !inn.cols.is_empty() { rooms(w, s, &inn, sid, kind_guess, o.min_light, &mut local) } else { 0 };
            let kind = if kind_guess != "structure" {
                kind_guess
            } else if is_bridge || s.hi[0] - s.lo[0] >= 6 && s.hi[1] - s.lo[1] <= 2 || s.hi[2] - s.lo[2] >= 6 && s.hi[1] - s.lo[1] <= 2 {
                "bridge"
            } else if has_stairs {
                "stairs"
            } else if s.hi[1] - s.lo[1] >= 2 * (s.hi[0] - s.lo[0]).max(s.hi[2] - s.lo[2]).max(1) {
                "tower"
            } else {
                "structure"
            };
            floats(w, s, sid, kind, &mut local);
            for is in local.iter_mut() {
                if kind != kind_guess && is.message.starts_with("structure") {
                    is.message = is.message.replacen("structure", kind, 1);
                }
            }
            issues.extend(local);
            infos.push(StructureInfo { id: sid, kind, lo: s.lo, hi: s.hi, blocks: s.cells.len(), doors: ndoors, rooms: nrooms });
        }
    }
    let mut diff = None;
    if let Some((bp, at, rot)) = &o.blueprint {
        let d = blueprint_diff(w, bp, *at, *rot);
        diff_issues(&d, &mut issues);
        diff = Some(d);
    }
    issues.sort_by_key(|i| (i.severity, i.structure, i.kind));
    Report { lo, hi, structures: infos, issues, diff }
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
                "#{} {}  {}x{}x{}  {}-{}  {} blocks{}{}\n",
                st.id,
                st.kind,
                st.hi[0] - st.lo[0] + 1,
                st.hi[1] - st.lo[1] + 1,
                st.hi[2] - st.lo[2] + 1,
                p3(st.lo),
                p3(st.hi),
                st.blocks,
                if st.doors > 0 { format!(", {} door{}", st.doors, if st.doors == 1 { "" } else { "s" }) } else { String::new() },
                if st.rooms > 0 { format!(", {} room{}", st.rooms, if st.rooms == 1 { "" } else { "s" }) } else { String::new() }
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
            .map(|st| Json::obj().set("id", st.id).set("kind", st.kind).set("lo", st.lo).set("hi", st.hi).set("blocks", st.blocks).set("doors", st.doors).set("rooms", st.rooms))
            .collect();
        let issues: Vec<Json> = self
            .issues
            .iter()
            .map(|i| {
                Json::obj()
                    .set("kind", i.kind)
                    .set("severity", i.severity.name())
                    .set("structure", i.structure)
                    .set("message", i.message.as_str())
                    .set("at", i.at)
                    .set("cells", Json::Arr(i.cells.iter().map(|c| Json::from(*c)).collect()))
                    .set("fix", i.fix.as_str())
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

fn push_issue(s: &mut String, i: &Issue) {
    s.push_str(&format!("  {:<7} {:<17} {}\n", i.severity.name(), i.kind, i.message));
    if !i.fix.is_empty() {
        s.push_str(&format!("          fix: {}\n", i.fix));
    }
}
