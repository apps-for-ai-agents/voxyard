use std::time::Instant;
use voxyard_core::save;
use voxyard_render::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let w = save::load(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let land = a.get(2).map(|s| s == "land").unwrap_or(false);
    let high = a.get(3).map(|s| s == "high").unwrap_or(false);
    for th in [1usize, 8, 16, 30] {
        let o = RenderOpts { view: if land { View::Landscape } else { View::Diorama }, quality: if high { Quality::High } else { Quality::Fast }, threads: th, pitch_deg: if land { 16.0 } else { 30.0 }, ..Default::default() };
        let mut best = f64::MAX;
        for _ in 0..3 {
            let t = Instant::now();
            let img = render_rgba(&w, &o);
            best = best.min(t.elapsed().as_secs_f64());
            std::hint::black_box(img);
        }
        let t = Instant::now();
        let img = render_rgba(&w, &o);
        let r = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let png = encode_png(960, 720, &img);
        println!("threads {:>2}: render best {:.0} ms (last {:.0}), png {:.0} ms {} B", th, best * 1e3, r * 1e3, t.elapsed().as_secs_f64() * 1e3, png.len());
    }
}
