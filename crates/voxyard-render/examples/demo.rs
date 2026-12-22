use std::time::Instant;
use voxyard_core::block::*;
use voxyard_core::{save, Mode, World};
use voxyard_render::{render_png, render_rgba, Banner, Marker, RenderOpts};

fn house(w: &mut World) {
    let p = w.agents[0].block();
    let (x0, z0) = (p[0] + 3, p[2] + 2);
    let gy = w.surface_y(x0 + 3, z0 + 3);
    let (wx, wz) = (7, 6);
    w.begin_step(0, "clear site");
    for z in z0 - 1..z0 + wz + 1 {
        for x in x0 - 1..x0 + wx + 1 {
            for y in gy + 1..gy + 9 {
                w.set(x, y, z, AIR, false);
            }
            w.set(x, gy, z, TURF, false);
            w.set(x, gy - 1, z, SOIL, false);
        }
    }
    w.end_step();
    w.begin_step(0, "lay floor");
    for z in z0..z0 + wz {
        for x in x0..x0 + wx {
            w.set(x, gy, z, RUBBLE, true);
        }
    }
    w.end_step();
    let door_x = x0 + 3;
    for layer in 0..3 {
        let y = gy + 1 + layer;
        w.begin_step(0, &format!("build walls layer {}/3", layer + 1));
        for z in z0..z0 + wz {
            for x in x0..x0 + wx {
                let edge = x == x0 || x == x0 + wx - 1 || z == z0 || z == z0 + wz - 1;
                if !edge {
                    continue;
                }
                let corner = (x == x0 || x == x0 + wx - 1) && (z == z0 || z == z0 + wz - 1);
                let door = z == z0 + wz - 1 && x == door_x && layer < 2;
                if door {
                    continue;
                }
                let window = layer == 1 && !corner && ((z == z0 + wz - 1 && (x == x0 + 1 || x == x0 + 5)) || ((x == x0 || x == x0 + wx - 1) && (z == z0 + 2 || z == z0 + 3)));
                let b = if corner {
                    TRUNK
                } else if window {
                    GLASS
                } else {
                    PLANKS
                };
                w.set(x, y, z, b, true);
            }
        }
        w.end_step();
    }
    w.begin_step(0, "hang door");
    w.set(door_x, gy + 1, z0 + wz - 1, DOOR, true);
    w.set(door_x, gy + 2, z0 + wz - 1, DOOR, true);
    w.end_step();
    for r in 0..4 {
        w.begin_step(0, &format!("thatch roof layer {}/4", r + 1));
        let y = gy + 4 + r;
        for x in x0 - 1 + r..x0 + wx + 1 - r {
            if x > x0 + wx - r - 1 + 1 || x < x0 - 1 + r {
                continue;
            }
            for z in z0 - 1..z0 + wz + 1 {
                let b = if r == 3 { SLATE } else { THATCH };
                w.set(x, y, z, b, true);
            }
        }
        for x in x0 + r..x0 + wx - r {
            for &z in &[z0, z0 + wz - 1] {
                if r > 0 && x > x0 - 1 + r && x < x0 + wx - r {
                    w.set(x, y - 1, z, PLANKS, true);
                }
            }
        }
        w.end_step();
    }
    w.begin_step(0, "light torch");
    w.set(door_x + 1, gy + 1, z0 + wz, TORCH, true);
    w.set(x0 + 1, gy + 1, z0 + 1, LAMP, true);
    w.set(x0 + 5, gy + 1, z0 + 1, WORKBENCH, true);
    w.end_step();
    w.begin_step(0, "ladder");
    w.set(x0 + wx, gy + 1, z0 + 2, LADDER, true);
    w.set(x0 + wx, gy + 2, z0 + 2, LADDER, true);
    w.set(x0 + wx, gy + 3, z0 + 2, LADDER, true);
    w.end_step();
    w.begin_step(0, "gravel path");
    for z in z0 + wz..z0 + wz + 4 {
        let sy = if z == z0 + wz { gy } else { w.surface_y(door_x, z) };
        w.set(door_x, sy, z, GRAVEL, true);
    }
    w.end_step();
    w.begin_step(0, "dig pond");
    let (px, pz) = (x0 - 6, z0 + 1);
    for z in pz..pz + 4 {
        for x in px..px + 4 {
            let gy2 = w.surface_y(x, z);
            for y in gy2 - 1..=gy2 + 3 {
                w.set(x, y, z, AIR, false);
            }
        }
    }
    w.end_step();
    w.begin_step(0, "fill pond");
    for z in pz..pz + 4 {
        for x in px..px + 4 {
            let gy2 = w.surface_y(x, z);
            w.set(x, gy2 + 1, z, WATER, true);
            w.set(x, gy2 + 2, z, WATER, true);
            for &(dx, dz) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (nx, nz) = (x + dx, z + dz);
                if nx < px || nx >= px + 4 || nz < pz || nz >= pz + 4 {
                    let s = w.surface_y(nx, nz);
                    if s < gy2 + 2 {
                        w.set(nx, gy2 + 2, nz, SAND, true);
                    }
                }
            }
        }
    }
    w.end_step();
    let sy = w.surface_y(door_x, z0 + wz + 2);
    w.agents[0].teleport([door_x, sy + 1, z0 + wz + 2]);
}

fn sampler() -> World {
    let mut w = World::empty(3, Mode::Creative);
    w.agents.push(voxyard_core::agent::Agent::new("a", [0, 61, 4]));
    w.begin_step(0, "sampler");
    for z in -2..6 {
        for x in -2..17 {
            for y in 50..=60 {
                w.set(x, y, z, if y == 60 { MARBLE } else { STONE }, true);
            }
            for y in 61..70 {
                w.set(x, y, z, AIR, false);
            }
        }
    }
    let list: Vec<Block> = (1..BLOCK_COUNT as u8).collect();
    for (i, &b) in list.iter().enumerate() {
        let x = (i % 15) as i32;
        let z = (i / 15) as i32 * 2;
        w.set(x, 61, z, b, true);
        if b == DOOR {
            w.set(x, 62, z, DOOR, true);
        }
    }
    w.end_step();
    w
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.iter().skip(1).find(|a| !a.starts_with("--")).cloned().unwrap_or_else(|| "out".into());
    std::fs::create_dir_all(&out).unwrap();
    let mut w = World::new(7, Mode::Creative);
    house(&mut w);
    let text = save::save(&w);
    std::fs::write(format!("{}/demo.vxy", out), &text).unwrap();
    if args.iter().any(|a| a == "--web") {
        let web = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/demo.vxy");
        std::fs::write(web, &text).unwrap();
    }
    let mut w = save::load(&text).unwrap();
    let (lo, hi) = voxyard_render::auto_region(&w, 10);
    w.ensure_area(lo[0] - 1, lo[2] - 1, hi[0] + 1, hi[2] + 1);
    println!("region {:?} {:?}", lo, hi);
    let shots: Vec<(&str, RenderOpts)> = vec![
        ("iso", RenderOpts::default()),
        ("persp", RenderOpts { yaw_deg: 150.0, pitch_deg: 32.0, perspective: true, ..Default::default() }),
        ("low", RenderOpts { yaw_deg: 20.0, pitch_deg: 14.0, perspective: true, width: 800, height: 450, ..Default::default() }),
        (
            "fail",
            RenderOpts {
                markers: {
                    let p = w.agents[0].block();
                    vec![
                        Marker { pos: [p[0] - 1, p[1] + 6, p[2] - 4], color: [232, 64, 52], label: Some("ROOF HOLE".into()) },
                        Marker { pos: [p[0], p[1], p[2] - 2], color: [240, 170, 40], label: Some("DOOR".into()) },
                        Marker { pos: [p[0] - 3, p[1], p[2] - 6], color: [232, 64, 52], label: None },
                    ]
                },
                banner: Some(Banner { text: "ROOF HOLE x3 - DOOR UNREACHABLE".into(), color: [232, 64, 52] }),
                ..Default::default()
            },
        ),
        ("pass", RenderOpts { banner: Some(Banner { text: "ALL CHECKS PASS".into(), color: [64, 196, 104] }), yaw_deg: 225.0, ..Default::default() }),
    ];
    for (name, o) in &shots {
        let t = Instant::now();
        let png = render_png(&w, o);
        println!("{} {}x{} {:.1} ms {} bytes", name, o.width, o.height, t.elapsed().as_secs_f64() * 1000.0, png.len());
        std::fs::write(format!("{}/{}.png", out, name), png).unwrap();
    }
    let (plo, phi) = w.placed_bounds().unwrap();
    let close = RenderOpts { lo: [plo[0] - 2, plo[1] - 3, plo[2] - 2], hi: [phi[0] + 2, phi[1] + 1, phi[2] + 2], ..Default::default() };
    std::fs::write(format!("{}/close.png", out), render_png(&w, &close)).unwrap();
    std::fs::write(format!("{}/close_back.png", out), render_png(&w, &RenderOpts { yaw_deg: 225.0, perspective: true, ..close.clone() })).unwrap();
    for (name, o) in &shots {
        let t = Instant::now();
        let img = render_rgba(&w, o);
        let t1 = t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        let png = voxyard_render::encode_png(o.width, o.height, &img);
        println!("{} rgba {:.1} ms, png encode {:.1} ms ({} bytes)", name, t1, t.elapsed().as_secs_f64() * 1000.0, png.len());
    }
    let mut big = World::new(11, Mode::Creative);
    let p = big.agents[0].block();
    let blo = [p[0] - 24, p[1] - 14, p[2] - 24];
    let bhi = [p[0] + 23, p[1] + 25, p[2] + 23];
    big.ensure_area(blo[0] - 1, blo[2] - 1, bhi[0] + 1, bhi[2] + 1);
    let t = Instant::now();
    let rm = voxyard_core::mesh::build(&big, blo, bhi);
    let tm = t.elapsed().as_secs_f64() * 1000.0;
    let bo = RenderOpts { lo: blo, hi: bhi, ..Default::default() };
    let t = Instant::now();
    let img = render_rgba(&big, &bo);
    let tr = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let png = voxyard_render::encode_png(bo.width, bo.height, &img);
    let tp = t.elapsed().as_secs_f64() * 1000.0;
    println!("48x40x48 region: mesh {:.1} ms ({} opaque + {} translucent verts), render_rgba {:.1} ms, encode_png {:.1} ms", tm, rm.opaque.vertex_count(), rm.translucent.vertex_count(), tr, tp);
    std::fs::write(format!("{}/big.png", out), png).unwrap();
    let t = Instant::now();
    let png = render_png(&big, &RenderOpts { perspective: true, yaw_deg: 300.0, pitch_deg: 35.0, ..bo.clone() });
    println!("48x40x48 persp render_png {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
    std::fs::write(format!("{}/big_persp.png", out), png).unwrap();
    let mut sea = None;
    'find: for r in (0..1200i32).step_by(16) {
        for dz in (-r..=r).step_by(16) {
            for dx in (-r..=r).step_by(16) {
                if dx.abs() != r && dz.abs() != r {
                    continue;
                }
                let c = voxyard_core::terrain::column(7, dx, dz);
                if c.h < voxyard_core::terrain::SEA - 5 {
                    let near_land = voxyard_core::terrain::column(7, dx + 14, dz).h > voxyard_core::terrain::SEA || voxyard_core::terrain::column(7, dx - 14, dz).h > voxyard_core::terrain::SEA;
                    if near_land {
                        sea = Some((dx, dz));
                        break 'find;
                    }
                }
            }
        }
    }
    println!("sea at {:?}", sea);
    if let Some((sx, sz)) = sea {
        let mut ws = World::new(7, Mode::Creative);
        let lo = [sx - 20, 0, sz - 20];
        let hi = [sx + 19, 0, sz + 19];
        let mut g = i32::MAX;
        for z in lo[2]..=hi[2] {
            for x in lo[0]..=hi[0] {
                g = g.min(voxyard_core::terrain::column(7, x, z).h);
            }
        }
        let (lo, hi) = ([lo[0], g - 3, lo[2]], [hi[0], 62, hi[2]]);
        let t = Instant::now();
        let png = render_png(&ws, &RenderOpts { lo, hi, ..Default::default() });
        println!("sea region without ensure_area: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
        ws.ensure_area(lo[0] - 1, lo[2] - 1, hi[0] + 1, hi[2] + 1);
        let t = Instant::now();
        let png2 = render_png(&ws, &RenderOpts { lo, hi, ..Default::default() });
        println!("sea region with ensure_area: {:.1} ms, identical {}", t.elapsed().as_secs_f64() * 1000.0, png == png2);
        std::fs::write(format!("{}/sea.png", out), png).unwrap();
        std::fs::write(format!("{}/sea_persp.png", out), render_png(&ws, &RenderOpts { lo, hi, perspective: true, yaw_deg: 160.0, pitch_deg: 22.0, ..Default::default() })).unwrap();
    }
    let mut s = sampler();
    s.ensure_area(-4, -4, 20, 10);
    let png = render_png(&s, &RenderOpts { lo: [-2, 58, -2], hi: [16, 64, 5], width: 1200, height: 600, agents: true, ..Default::default() });
    std::fs::write(format!("{}/sampler.png", out), png).unwrap();
    let png = render_png(&s, &RenderOpts { lo: [-2, 58, -2], hi: [16, 64, 5], width: 1200, height: 600, yaw_deg: 225.0, ..Default::default() });
    std::fs::write(format!("{}/sampler_back.png", out), png).unwrap();
}
