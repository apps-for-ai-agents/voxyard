use crate::agent::isqrt;
use crate::block::*;
use crate::json::Json;
use crate::terrain::HEIGHT;
use crate::world::World;

pub const MAX_SIZE: i32 = 256;
pub const MAX_CELLS: i32 = 64;
pub const MAX_SITE: i32 = 48;

#[derive(Clone, Debug)]
pub struct SurveyOpts {
    pub center: Option<[i32; 2]>,
    pub size: i32,
    pub cell: i32,
    pub site: Option<[i32; 2]>,
}

impl Default for SurveyOpts {
    fn default() -> SurveyOpts {
        SurveyOpts { center: None, size: 128, cell: 4, site: None }
    }
}

#[derive(Clone, Copy)]
struct Col {
    ground: i32,
    top: Block,
    tree: bool,
    built: bool,
}

#[derive(Clone, Debug)]
pub struct Site {
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub at: [i32; 3],
    pub low: i32,
    pub high: i32,
    pub fill: i32,
    pub trees: i32,
    pub surface: Block,
    pub dist: i32,
    pub dir: String,
    pub score: i64,
}

impl Site {
    pub fn level(&self) -> Option<String> {
        (self.low < self.high).then(|| format!("fill {} {} {} {} {} {} rubble keep", self.lo[0], self.low + 1, self.lo[2], self.hi[0], self.high, self.hi[2]))
    }
    pub fn clear(&self) -> Option<String> {
        (self.trees > 0).then(|| format!("fill {} {} {} {} {} {} air", self.lo[0], self.high + 1, self.lo[2], self.hi[0], (self.high + 12).min(HEIGHT - 1), self.hi[2]))
    }
}

pub struct Survey {
    pub agent: String,
    pub me: [i32; 3],
    pub center: [i32; 2],
    pub x0: i32,
    pub z0: i32,
    pub size: i32,
    pub cell: i32,
    pub n: i32,
    pub heights: Vec<Vec<i32>>,
    pub map: Vec<String>,
    pub peaks: Vec<[i32; 3]>,
    pub climb: Option<[i32; 3]>,
    pub water: (usize, Option<[i32; 3]>),
    pub trees: (usize, Option<[i32; 3]>),
    pub built: (usize, Option<[i32; 3]>),
    pub others: Vec<(String, [i32; 3])>,
    pub site_dims: Option<[i32; 2]>,
    pub sites: Vec<Site>,
    pub columns: usize,
}

fn column(w: &World, x: i32, z: i32) -> Col {
    let mut y = HEIGHT - 1;
    let mut tree = false;
    let mut built = false;
    while y > 0 {
        let b = w.get(x, y, z);
        if b == AIR {
            y -= 1;
            continue;
        }
        if w.is_placed(x, y, z) {
            built = true;
            y -= 1;
            continue;
        }
        if b == FOLIAGE || b == TRUNK {
            tree = true;
            y -= 1;
            continue;
        }
        break;
    }
    Col { ground: y, top: w.get(x, y, z), tree, built }
}

pub fn compass(dx: i32, dz: i32) -> String {
    let mut s = String::new();
    if dz < 0 && (-dz) * 2 >= dx.abs() {
        s.push('N');
    }
    if dz > 0 && dz * 2 >= dx.abs() {
        s.push('S');
    }
    if dx > 0 && dx * 2 >= dz.abs() {
        s.push('E');
    }
    if dx < 0 && (-dx) * 2 >= dz.abs() {
        s.push('W');
    }
    if s.is_empty() {
        s.push_str("here");
    }
    s
}

fn hdist(a: [i32; 2], b: [i32; 2]) -> i32 {
    let dx = (a[0] - b[0]) as i64;
    let dz = (a[1] - b[1]) as i64;
    isqrt(dx * dx + dz * dz) as i32
}

pub fn parse_site(s: &str) -> Result<[i32; 2], String> {
    let t: Vec<&str> = s.split(['x', 'X', '*', ' ', ',']).filter(|v| !v.is_empty()).collect();
    let n: Vec<i32> = t.iter().map(|v| v.parse::<i32>()).collect::<Result<_, _>>().map_err(|_| format!("site '{}' must look like 9x9 (width by depth)", s))?;
    let d = match n.as_slice() {
        [a] => [*a, *a],
        [a, b] => [*a, *b],
        _ => return Err(format!("site '{}' must look like 9x9 (width by depth)", s)),
    };
    if d.iter().any(|v| !(1..=MAX_SITE).contains(v)) {
        return Err(format!("site sides must be 1..{}", MAX_SITE));
    }
    Ok(d)
}

pub fn survey(w: &mut World, ai: usize, o: &SurveyOpts) -> Result<Survey, String> {
    if ai >= w.agents.len() {
        return Err(format!("no agent {}", ai));
    }
    let me = w.agents[ai].block();
    let center = o.center.unwrap_or([me[0], me[2]]);
    let size = o.size.clamp(16, MAX_SIZE);
    let mut cell = o.cell.clamp(1, 16);
    while (size + cell - 1) / cell > MAX_CELLS {
        cell += 1;
    }
    let n = (size + cell - 1) / cell;
    let span = n * cell;
    let x0 = center[0] - span / 2;
    let z0 = center[1] - span / 2;
    w.ensure_area(x0, z0, x0 + span - 1, z0 + span - 1);
    let w: &World = w;
    let cols: Vec<Col> = (0..span).flat_map(|dz| (0..span).map(move |dx| (dx, dz))).map(|(dx, dz)| column(w, x0 + dx, z0 + dz)).collect();
    let col = |x: i32, z: i32| cols[((z - z0) * span + (x - x0)) as usize];
    let others: Vec<(String, [i32; 3])> = w.agents.iter().enumerate().filter(|(i, _)| *i != ai).map(|(_, a)| (a.name.clone(), a.block())).collect();
    let inside = |p: [i32; 3]| p[0] >= x0 && p[0] < x0 + span && p[2] >= z0 && p[2] < z0 + span;

    let mut heights = Vec::new();
    let mut map: Vec<Vec<char>> = Vec::new();
    for cz in 0..n {
        let mut hrow = Vec::new();
        let mut mrow = Vec::new();
        for cx in 0..n {
            let (bx, bz) = (x0 + cx * cell, z0 + cz * cell);
            let mut h = 0;
            let (mut water, mut tree, mut built) = (0, 0, 0);
            let mut kinds = [0u32; BLOCK_COUNT];
            for z in bz..bz + cell {
                for x in bx..bx + cell {
                    let c = col(x, z);
                    h = h.max(c.ground);
                    if c.top == WATER {
                        water += 1;
                    } else {
                        kinds[c.top as usize] += 1;
                    }
                    tree += c.tree as i32;
                    built += c.built as i32;
                }
            }
            let total = cell * cell;
            let in_cell = |p: [i32; 3]| p[0] >= bx && p[0] < bx + cell && p[2] >= bz && p[2] < bz + cell;
            let ch = if in_cell(me) {
                '@'
            } else if others.iter().any(|(_, p)| in_cell(*p)) {
                '&'
            } else if built > 0 {
                '#'
            } else if water * 2 >= total {
                '~'
            } else if tree * 2 >= total {
                '*'
            } else {
                let mut best = 0;
                for (k, &v) in kinds.iter().enumerate() {
                    if v > kinds[best] {
                        best = k;
                    }
                }
                info(best as Block).ch
            };
            hrow.push(h);
            mrow.push(ch);
        }
        heights.push(hrow);
        map.push(mrow);
    }

    let mut peaks: Vec<[i32; 3]> = Vec::new();
    for _ in 0..3 {
        let mut best: Option<[i32; 3]> = None;
        for z in z0..z0 + span {
            for x in x0..x0 + span {
                let c = col(x, z);
                if c.top == WATER || best.map(|b| c.ground <= b[1]).unwrap_or(false) {
                    continue;
                }
                if peaks.iter().all(|p| (p[0] - x).abs().max((p[2] - z).abs()) >= 24) {
                    best = Some([x, c.ground, z]);
                }
            }
        }
        match best {
            Some(b) => peaks.push(b),
            None => break,
        }
    }

    let from = [center[0], center[1]];
    let mut climb: Option<([i32; 3], i32)> = None;
    let (mut nwater, mut ntrees, mut nbuilt) = (0, 0, 0);
    let mut near_water: Option<([i32; 3], i32)> = None;
    let mut near_tree: Option<([i32; 3], i32)> = None;
    let mut near_built: Option<([i32; 3], i32)> = None;
    let closer = |slot: &mut Option<([i32; 3], i32)>, p: [i32; 3], d: i32| {
        if slot.map(|s| d < s.1).unwrap_or(true) {
            *slot = Some((p, d));
        }
    };
    for z in z0..z0 + span {
        for x in x0..x0 + span {
            let c = col(x, z);
            let d = hdist(from, [x, z]);
            if c.top == WATER {
                nwater += 1;
                closer(&mut near_water, [x, c.ground, z], d);
            } else if c.ground + 1 >= me[1] + 5 {
                closer(&mut climb, [x, c.ground, z], d);
            }
            if c.tree {
                ntrees += 1;
                if w.get(x, c.ground + 1, z) == TRUNK {
                    closer(&mut near_tree, [x, c.ground + 1, z], d);
                }
            }
            if c.built {
                nbuilt += 1;
                let mut y = HEIGHT - 1;
                while y > 0 && !w.is_placed(x, y, z) {
                    y -= 1;
                }
                closer(&mut near_built, [x, y, z], d);
            }
        }
    }

    let mut sites: Vec<Site> = Vec::new();
    if let Some([sw, sd]) = o.site {
        let mut cands: Vec<(i64, [i32; 8])> = Vec::new();
        for sz in z0..=z0 + span - sd {
            for sx in x0..=x0 + span - sw {
                let (mut lo, mut hi, mut sum, mut trees) = (i32::MAX, i32::MIN, 0i64, 0);
                let mut kinds = [0u32; BLOCK_COUNT];
                let mut bad = false;
                'cells: for z in sz..sz + sd {
                    for x in sx..sx + sw {
                        let c = col(x, z);
                        if c.top == WATER || c.built {
                            bad = true;
                            break 'cells;
                        }
                        lo = lo.min(c.ground);
                        hi = hi.max(c.ground);
                        sum += c.ground as i64;
                        trees += c.tree as i32;
                        kinds[c.top as usize] += 1;
                    }
                }
                if bad {
                    continue;
                }
                let fill = (hi as i64 * (sw * sd) as i64 - sum) as i32;
                let dist = hdist(from, [sx + sw / 2, sz + sd / 2]);
                let spread = (hi - lo) as i64;
                let score = fill as i64 + spread * spread * 4 + trees as i64 * 3 + dist as i64;
                let mut surface = 0;
                for (k, &v) in kinds.iter().enumerate() {
                    if v > kinds[surface] {
                        surface = k;
                    }
                }
                cands.push((score, [sx, sz, lo, hi, fill, trees, surface as i32, dist]));
            }
        }
        while sites.len() < 5 {
            let mut best: Option<usize> = None;
            for (i, (score, v)) in cands.iter().enumerate() {
                if best.map(|b| *score >= cands[b].0).unwrap_or(false) {
                    continue;
                }
                let apart = sites.iter().all(|s| v[0] + sw - 1 + 2 < s.lo[0] || s.hi[0] + 2 < v[0] || v[1] + sd - 1 + 2 < s.lo[2] || s.hi[2] + 2 < v[1]);
                if apart {
                    best = Some(i);
                }
            }
            let Some(b) = best else { break };
            let (score, [sx, sz, lo, hi, fill, trees, surface, dist]) = cands[b];
            sites.push(Site {
                lo: [sx, lo, sz],
                hi: [sx + sw - 1, hi, sz + sd - 1],
                at: [sx, hi + 1, sz],
                low: lo,
                high: hi,
                fill,
                trees,
                surface: surface as Block,
                dist,
                dir: compass(sx + sw / 2 - from[0], sz + sd / 2 - from[1]),
                score,
            });
        }
        for (k, s) in sites.iter().enumerate() {
            let mid = [s.lo[0] + (s.hi[0] - s.lo[0]) / 2, s.lo[2] + (s.hi[2] - s.lo[2]) / 2];
            let (cx, cz) = ((mid[0] - x0) / cell, (mid[1] - z0) / cell);
            let slot = &mut map[cz as usize][cx as usize];
            if *slot != '@' {
                *slot = (b'A' + k as u8) as char;
            }
        }
    }

    Ok(Survey {
        agent: w.agents[ai].name.clone(),
        me,
        center,
        x0,
        z0,
        size: span,
        cell,
        n,
        heights,
        map: map.into_iter().map(|r| r.into_iter().collect()).collect(),
        peaks,
        climb: climb.map(|c| c.0),
        water: (nwater, near_water.map(|c| c.0)),
        trees: (ntrees, near_tree.map(|c| c.0)),
        built: (nbuilt, near_built.map(|c| c.0)),
        others: others.into_iter().filter(|(_, p)| inside(*p)).collect(),
        site_dims: o.site,
        sites,
        columns: (span * span) as usize,
    })
}

impl Survey {
    fn rel(&self, p: [i32; 3]) -> String {
        let d = hdist([self.center[0], self.center[1]], [p[0], p[2]]);
        format!("({},{},{}) {} {}", p[0], p[1], p[2], d, compass(p[0] - self.center[0], p[2] - self.center[1]))
    }

    fn pct(&self, k: usize) -> usize {
        (k * 100 + self.columns / 2) / self.columns
    }

    fn legend(&self) -> String {
        let mut used: Vec<char> = Vec::new();
        for r in &self.map {
            for c in r.chars() {
                if !used.contains(&c) {
                    used.push(c);
                }
            }
        }
        let mut out = Vec::new();
        for (c, what) in [('@', "you"), ('&', "other agents"), ('#', "built"), ('~', "water"), ('*', "trees")] {
            if used.contains(&c) {
                out.push(format!("{} {}", c, what));
            }
        }
        if self.sites.iter().enumerate().any(|(k, _)| used.contains(&((b'A' + k as u8) as char))) {
            out.push(format!("A-{} flat sites below", (b'A' + self.sites.len() as u8 - 1) as char));
        }
        for bi in BLOCKS.iter() {
            if used.contains(&bi.ch) && !"@&#~*ABCDE".contains(bi.ch) {
                out.push(format!("{} {}", bi.ch, bi.name));
            }
        }
        out.join(", ")
    }

    pub fn text(&self) -> String {
        let mut s = String::new();
        let here = if self.center == [self.me[0], self.me[2]] { "you".to_string() } else { format!("({},{})", self.center[0], self.center[1]) };
        s.push_str(&format!(
            "survey of {}x{} blocks around {} (x {}..{}, z {}..{}); agent {} stands at ({},{},{})\n",
            self.size,
            self.size,
            here,
            self.x0,
            self.x0 + self.size - 1,
            self.z0,
            self.z0 + self.size - 1,
            self.agent,
            self.me[0],
            self.me[1],
            self.me[2]
        ));
        s.push_str(&format!("each cell is {}x{} blocks: the highest ground y in it, then what covers most of it: {}\n", self.cell, self.cell, self.legend()));
        let wide = self.heights.iter().flatten().any(|&h| h >= 100);
        let cw = if wide { 5 } else { 4 };
        let nw = cw - 2;
        let label = 8;
        let mut ruler = format!("{:<label$}", "x:");
        let mut k = 0;
        while k < self.n {
            let slot = (cw * 4) as usize;
            ruler.push_str(&format!("{:<slot$}", self.x0 + k * self.cell));
            k += 4;
        }
        s.push_str(ruler.trim_end());
        s.push('\n');
        for (r, (hrow, mrow)) in self.heights.iter().zip(&self.map).enumerate() {
            let mut line = format!("z {:>5}", self.z0 + r as i32 * self.cell);
            for (h, c) in hrow.iter().zip(mrow.chars()) {
                line.push_str(&format!(" {:>nw$}{}", h, c));
            }
            s.push_str(&line);
            s.push('\n');
        }
        let over = |p: [i32; 3]| format!("{} ({:+} vs your feet)", self.rel(p), p[1] + 1 - self.me[1]);
        let peaks: Vec<String> = self.peaks.iter().map(|p| over(*p)).collect();
        s.push_str(&format!("positions are (x, top block y, z), distance and direction from the center\nhighest ground: {}\n", peaks.join("; ")));
        match self.climb {
            Some(p) => s.push_str(&format!("nearest ground 5+ blocks above your feet: {}\n", over(p))),
            None => s.push_str("no ground 5+ blocks above your feet in this area\n"),
        }
        match self.water.1 {
            Some(p) => s.push_str(&format!("water: {}% of the area; nearest {}\n", self.pct(self.water.0), self.rel(p))),
            None => s.push_str("water: none in this area\n"),
        }
        match self.trees.1 {
            Some(p) => s.push_str(&format!("trees: {}% of the area; nearest trunk {}\n", self.pct(self.trees.0), self.rel(p))),
            None => s.push_str("trees: none in this area\n"),
        }
        match self.built.1 {
            Some(p) => s.push_str(&format!("built: {} columns; nearest {}\n", self.built.0, self.rel(p))),
            None => s.push_str("built: nothing in this area yet\n"),
        }
        if !self.others.is_empty() {
            let mut items: Vec<String> = self.others.iter().take(12).map(|(n, p)| format!("{} {}", n, self.rel(*p))).collect();
            if self.others.len() > 12 {
                items.push(format!("and {} more", self.others.len() - 12));
            }
            s.push_str(&format!("other agents: {}\n", items.join("; ")));
        }
        if let Some([sw, sd]) = self.site_dims {
            if self.sites.is_empty() {
                s.push_str(&format!("no dry, unbuilt {}x{} site in this area; survey somewhere else with a center\n", sw, sd));
            } else {
                s.push_str(&format!("flat sites for {}x{} (x by z), best first; `at` is the west-north-bottom corner to build at:\n", sw, sd));
                for (k, st) in self.sites.iter().enumerate() {
                    let ground = if st.low == st.high { format!("ground {}", st.high) } else { format!("ground {}..{}", st.low, st.high) };
                    let mut line = format!(
                        "  {}. at {} {} {}: x {}..{}, z {}..{}, {} {}, {} {} of {}",
                        (b'A' + k as u8) as char,
                        st.at[0],
                        st.at[1],
                        st.at[2],
                        st.lo[0],
                        st.hi[0],
                        st.lo[2],
                        st.hi[2],
                        ground,
                        name(st.surface),
                        st.dist,
                        st.dir,
                        if here == "you" { "you".to_string() } else { here.clone() }
                    );
                    let on = |p: [i32; 3]| p[0] >= st.lo[0] && p[0] <= st.hi[0] && p[2] >= st.lo[2] && p[2] <= st.hi[2];
                    let mut here_now: Vec<&str> = self.others.iter().filter(|(_, p)| on(*p)).map(|(n, _)| n.as_str()).collect();
                    if on(self.me) {
                        here_now.insert(0, "you");
                    }
                    if !here_now.is_empty() {
                        line.push_str(&format!("; {} {} on it now, walk off before building", here_now.join(", "), if here_now.len() == 1 && here_now[0] != "you" { "stands" } else { "stand" }));
                    }
                    if let Some(c) = st.clear() {
                        line.push_str(&format!("; {} tree columns, clear first: {}", st.trees, c));
                    }
                    if let Some(l) = st.level() {
                        line.push_str(&format!("; level first: {}", l));
                    }
                    s.push_str(&line);
                    s.push('\n');
                }
            }
        }
        s
    }

    pub fn json(&self) -> Json {
        let p3 = |p: [i32; 3]| Json::obj().set("at", p).set("dist", hdist([self.center[0], self.center[1]], [p[0], p[2]])).set("dir", compass(p[0] - self.center[0], p[2] - self.center[1]));
        let opt = |p: Option<[i32; 3]>| p.map(p3).unwrap_or(Json::Null);
        let mut j = Json::obj()
            .set("agent", Json::obj().set("name", self.agent.as_str()).set("block", self.me))
            .set("center", Json::Arr(vec![Json::from(self.center[0]), Json::from(self.center[1])]))
            .set("x0", self.x0)
            .set("z0", self.z0)
            .set("size", self.size)
            .set("cell", self.cell)
            .set("heights", self.heights.iter().map(|r| Json::Arr(r.iter().map(|&h| Json::from(h)).collect())).collect::<Vec<Json>>())
            .set("map", self.map.iter().map(|r| Json::from(r.as_str())).collect::<Vec<Json>>())
            .set("legend", self.legend())
            .set("highest", self.peaks.iter().map(|p| p3(*p)).collect::<Vec<Json>>())
            .set("nearest_higher_ground", opt(self.climb))
            .set("water", Json::obj().set("percent", self.pct(self.water.0)).set("nearest", opt(self.water.1)))
            .set("trees", Json::obj().set("percent", self.pct(self.trees.0)).set("nearest_trunk", opt(self.trees.1)))
            .set("built", Json::obj().set("columns", self.built.0).set("nearest", opt(self.built.1)))
            .set("other_agents", self.others.iter().map(|(n, p)| p3(*p).set("name", n.as_str())).collect::<Vec<Json>>());
        if let Some([sw, sd]) = self.site_dims {
            j = j.set("site", Json::Arr(vec![Json::from(sw), Json::from(sd)])).set(
                "sites",
                self.sites
                    .iter()
                    .map(|st| {
                        Json::obj()
                            .set("at", st.at)
                            .set("from", st.lo)
                            .set("to", st.hi)
                            .set("ground", Json::Arr(vec![Json::from(st.low), Json::from(st.high)]))
                            .set("surface", name(st.surface))
                            .set("trees", st.trees)
                            .set("fill", st.fill)
                            .set("dist", st.dist)
                            .set("dir", st.dir.as_str())
                            .set("clear", st.clear().map(Json::from).unwrap_or(Json::Null))
                            .set("level", st.level().map(Json::from).unwrap_or(Json::Null))
                    })
                    .collect::<Vec<Json>>(),
            );
        }
        j
    }
}
