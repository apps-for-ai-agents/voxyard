use crate::block::*;
use crate::json::Json;
use crate::world::World;

#[derive(Clone, Debug)]
pub struct Blueprint {
    pub name: String,
    pub size: [i32; 3],
    pub cells: Vec<Option<Block>>,
    pub warnings: Vec<String>,
}

impl Blueprint {
    pub fn cell(&self, x: i32, y: i32, z: i32) -> Option<Block> {
        if x < 0 || y < 0 || z < 0 || x >= self.size[0] || y >= self.size[1] || z >= self.size[2] {
            return None;
        }
        self.cells[((y * self.size[2] + z) * self.size[0] + x) as usize]
    }

    pub fn footprint(&self, rot: i32) -> [i32; 3] {
        if rot == 90 || rot == 270 {
            [self.size[2], self.size[1], self.size[0]]
        } else {
            self.size
        }
    }

    pub fn world_pos(&self, at: [i32; 3], rot: i32, x: i32, y: i32, z: i32) -> [i32; 3] {
        let (w, d) = (self.size[0], self.size[2]);
        let (rx, rz) = match rot {
            90 => (d - 1 - z, x),
            180 => (w - 1 - x, d - 1 - z),
            270 => (z, w - 1 - x),
            _ => (x, z),
        };
        [at[0] + rx, at[1] + y, at[2] + rz]
    }

    pub fn each(&self, at: [i32; 3], rot: i32) -> Vec<([i32; 3], Block)> {
        let mut v = Vec::new();
        for y in 0..self.size[1] {
            for z in 0..self.size[2] {
                for x in 0..self.size[0] {
                    if let Some(b) = self.cell(x, y, z) {
                        v.push((self.world_pos(at, rot, x, y, z), b));
                    }
                }
            }
        }
        v
    }

    pub fn count(&self) -> std::collections::BTreeMap<&'static str, u32> {
        let mut m = std::collections::BTreeMap::new();
        for c in self.cells.iter().flatten() {
            if *c != AIR {
                *m.entry(name(*c)).or_insert(0) += 1;
            }
        }
        m
    }

    pub fn from_world(w: &World, lo: [i32; 3], hi: [i32; 3], name_: &str) -> Blueprint {
        let size = [hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1];
        let mut cells = Vec::with_capacity((size[0] * size[1] * size[2]) as usize);
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    cells.push(if w.is_placed(x, y, z) { Some(w.get(x, y, z)) } else { None });
                }
            }
        }
        Blueprint { name: name_.to_string(), size, cells, warnings: Vec::new() }
    }

    pub fn to_json(&self) -> String {
        let mut used: Vec<Block> = Vec::new();
        for c in self.cells.iter().flatten() {
            if !used.contains(c) {
                used.push(*c);
            }
        }
        let mut s = String::from("{\n  \"name\": ");
        crate::json::write_str(&self.name, &mut s);
        s.push_str(",\n  \"palette\": {");
        for (i, b) in used.iter().enumerate() {
            if i > 0 {
                s.push_str(", ");
            }
            s.push_str(&format!("\"{}\": \"{}\"", info(*b).ch, name(*b)));
        }
        s.push_str("},\n  \"layers\": [\n");
        for y in 0..self.size[1] {
            s.push_str("    [");
            for z in 0..self.size[2] {
                let row: String = (0..self.size[0]).map(|x| self.cell(x, y, z).map(|b| info(b).ch).unwrap_or(' ')).collect();
                if z > 0 {
                    s.push_str(", ");
                }
                crate::json::write_str(&row, &mut s);
            }
            s.push(']');
            if y + 1 < self.size[1] {
                s.push(',');
            }
            s.push('\n');
        }
        s.push_str("  ]\n}\n");
        s
    }
}

pub fn parse(src: &str) -> Result<Blueprint, String> {
    let j = Json::parse(src).map_err(|e| format!("blueprint is not valid JSON: {}", e))?;
    from_json(&j)
}

pub fn from_json(j: &Json) -> Result<Blueprint, String> {
    let name_ = j.str_of("name").unwrap_or("blueprint").to_string();
    let mut pal: Vec<(char, Option<Block>)> = Vec::new();
    for bi in BLOCKS.iter() {
        pal.push((bi.ch, by_name(bi.name)));
    }
    pal.push((' ', None));
    pal.push(('?', None));
    if let Some(p) = j.get("palette").and_then(|p| p.as_obj()) {
        for (k, v) in p {
            let mut cs = k.chars();
            let c = cs.next().ok_or("empty palette key")?;
            if cs.next().is_some() {
                return Err(format!("palette key '{}' must be one character", k));
            }
            let vs = v.as_str().ok_or_else(|| format!("palette value for '{}' must be a block name", k))?;
            let b = if vs == "skip" || vs == "any" || vs.is_empty() {
                None
            } else {
                Some(by_name(vs).ok_or_else(|| format!("palette '{}': unknown block '{}' (see `voxyard blocks`)", k, vs))?)
            };
            pal.retain(|(pc, _)| *pc != c);
            pal.push((c, b));
        }
    }
    let layers_j = j.get("layers").and_then(|l| l.as_arr()).ok_or("blueprint needs \"layers\": a list of layers, bottom first, each a list of rows (north to south), each row a string (west to east)")?;
    let mut layers: Vec<Vec<Vec<char>>> = Vec::new();
    for (li, l) in layers_j.iter().enumerate() {
        let rows: Vec<String> = match l {
            Json::Arr(a) => a.iter().map(|r| r.as_str().map(|s| s.to_string()).ok_or_else(|| format!("layer {} has a non-string row", li))).collect::<Result<_, _>>()?,
            Json::Str(s) => s.split('\n').map(|r| r.to_string()).collect(),
            _ => return Err(format!("layer {} must be a list of row strings", li)),
        };
        layers.push(rows.iter().map(|r| r.chars().collect()).collect());
    }
    if layers.is_empty() {
        return Err("blueprint has no layers".into());
    }
    let w = layers.iter().flat_map(|l| l.iter().map(|r| r.len())).max().unwrap_or(0) as i32;
    let d = layers.iter().map(|l| l.len()).max().unwrap_or(0) as i32;
    let h = layers.len() as i32;
    if w == 0 || d == 0 {
        return Err("blueprint is empty".into());
    }
    if w * h * d > 64 * 64 * 64 {
        return Err("blueprint is larger than 64x64x64".into());
    }
    let mut warnings = Vec::new();
    for (li, l) in layers.iter().enumerate() {
        if l.len() as i32 != d {
            warnings.push(format!("layer {} has {} rows, other layers have {}; missing rows are left as they are", li, l.len(), d));
        }
        for (ri, r) in l.iter().enumerate() {
            if r.len() as i32 != w {
                warnings.push(format!("layer {} row {} has {} chars, expected {}; missing cells are left as they are", li, ri, r.len(), w));
            }
        }
    }
    let mut cells = vec![None; (w * h * d) as usize];
    let mut unknown: Vec<char> = Vec::new();
    for (y, l) in layers.iter().enumerate() {
        for (z, r) in l.iter().enumerate() {
            for (x, c) in r.iter().enumerate() {
                let v = match pal.iter().find(|(pc, _)| pc == c) {
                    Some((_, b)) => *b,
                    None => {
                        if !unknown.contains(c) {
                            unknown.push(*c);
                        }
                        None
                    }
                };
                cells[((y as i32 * d + z as i32) * w + x as i32) as usize] = v;
            }
        }
    }
    if !unknown.is_empty() {
        let s: String = unknown.iter().collect();
        return Err(format!("unknown blueprint characters '{}'; add them to \"palette\"", s));
    }
    Ok(Blueprint { name: name_, size: [w, h, d], cells, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_and_rotate() {
        let bp = parse(r###"{"name":"t","palette":{"#":"planks"},"layers":[["##.","#  "]]}"###).unwrap();
        assert_eq!(bp.size, [3, 1, 2]);
        assert_eq!(bp.cell(0, 0, 0), Some(PLANKS));
        assert_eq!(bp.cell(2, 0, 0), Some(AIR));
        assert_eq!(bp.cell(1, 0, 1), None);
        assert_eq!(bp.world_pos([0, 0, 0], 90, 0, 0, 0), [1, 0, 0]);
        assert_eq!(bp.world_pos([0, 0, 0], 180, 0, 0, 0), [2, 0, 1]);
        let rag = parse(r#"{"layers":[["ppp","pp"]]}"#).unwrap();
        assert_eq!(rag.warnings.len(), 1);
        assert!(parse(r#"{"layers":[["pQp"]]}"#).is_err());
    }
}
