use voxyard_core::block::*;
use voxyard_core::check::{check, Opts, Severity};
use voxyard_core::terrain::HEIGHT;
use voxyard_core::World;
use voxyard_render::{render_png, Banner, Marker, Quality, RenderOpts, Time, View};

pub struct PicOpts {
    pub region: Option<([i32; 3], [i32; 3])>,
    pub width: u32,
    pub height: u32,
    pub yaw: f32,
    pub pitch: f32,
    pub perspective: bool,
    pub checks: bool,
    pub agents: bool,
    pub caption: Option<String>,
    pub style: Style,
}

#[derive(Clone, Debug)]
pub struct Style {
    pub fit_region: bool,
    pub center: Option<[f32; 3]>,
    pub scale: Option<f32>,
    pub eye: Option<[f32; 3]>,
    pub look: Option<[f32; 3]>,
    pub fov: f32,
    pub banner: bool,
    pub view: View,
    pub time: Time,
    pub quality: Quality,
    pub samples: u32,
    pub threads: usize,
    pub sun: Option<f32>,
}

impl Default for Style {
    fn default() -> Self {
        Style { fit_region: false, center: None, scale: None, eye: None, look: None, fov: 50.0, banner: true, view: View::Diorama, time: Time::Noon, quality: Quality::Fast, samples: 0, threads: 0, sun: None }
    }
}

pub fn default_region(w: &World) -> ([i32; 3], [i32; 3]) {
    let (lo, hi) = match w.placed_bounds() {
        Some((a, b)) => {
            let m = 5;
            let mut lo = [a[0] - m, a[1], a[2] - m];
            let mut hi = [b[0] + m, b[1] + 2, b[2] + m];
            for k in [0, 2] {
                let span = hi[k] - lo[k] + 1;
                if span < 20 {
                    lo[k] -= (20 - span) / 2;
                    hi[k] = lo[k] + 19;
                }
            }
            (lo, hi)
        }
        None => {
            let c = w.agents[0].block();
            ([c[0] - 12, c[1], c[2] - 12], [c[0] + 12, c[1] + 8, c[2] + 12])
        }
    };
    let mut ymin = lo[1];
    for z in lo[2]..=hi[2] {
        for x in lo[0]..=hi[0] {
            let mut y = hi[1].min(HEIGHT - 1);
            while y > 0 && !solid(w.get(x, y, z)) && w.get(x, y, z) != WATER {
                y -= 1;
            }
            ymin = ymin.min(y);
        }
    }
    ([lo[0], (ymin - 3).max(0), lo[2]], [hi[0], hi[1].min(HEIGHT - 1), hi[2]])
}

pub fn render(w: &World, o: &PicOpts) -> (Vec<u8>, String) {
    let (lo, hi) = o.region.unwrap_or_else(|| default_region(w));
    let mut markers = Vec::new();
    let mut banner = None;
    let mut summary = format!("region ({},{},{})-({},{},{})", lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]);
    if o.checks && w.placed_bounds().is_some() {
        let r = check(w, &Opts { verify: false, ..Opts::default() });
        let fail = !r.ok();
        let mut pins = 0;
        for i in r.issues.iter().filter(|i| !fail || i.severity == Severity::Error) {
            let color = if i.severity == Severity::Error { [235, 64, 52] } else { [240, 176, 40] };
            let cells: Vec<[i32; 3]> = if i.cells.is_empty() { vec![i.at] } else { i.cells.iter().take(32).copied().collect() };
            let mut pin = i.severity == Severity::Error && pins < 6;
            pins += pin as usize;
            for c in cells {
                let label = if pin { Some(i.kind.replace('_', " ").to_uppercase()) } else { None };
                pin = false;
                markers.push(Marker { pos: c, color, label });
            }
        }
        if r.ok() {
            banner = Some(Banner { text: if r.warnings() > 0 { format!("ALL CHECKS PASS - {} WARNING{}", r.warnings(), if r.warnings() == 1 { "" } else { "S" }) } else { "ALL CHECKS PASS".to_string() }, color: [46, 160, 67] });
        } else {
            let mut kinds: Vec<(String, usize)> = Vec::new();
            for i in r.issues.iter().filter(|i| i.severity == Severity::Error) {
                let label = i.kind.replace('_', " ").to_uppercase();
                let n = if i.kind == "roof_hole" { i.cells.len() } else { 1 };
                match kinds.iter_mut().find(|(k, _)| *k == label) {
                    Some(e) => e.1 += n,
                    None => kinds.push((label, n)),
                }
            }
            let text: Vec<String> = kinds.iter().map(|(k, n)| if *n > 1 { format!("{} X{}", k, n) } else { k.clone() }).collect();
            banner = Some(Banner { text: text.join(" - "), color: [200, 48, 40] });
        }
        summary.push_str(&format!("; checks: {} errors, {} warnings", r.errors(), r.warnings()));
    }
    if let Some(c) = &o.caption {
        banner = Some(Banner { text: c.to_uppercase(), color: [96, 150, 230] });
    }
    if !o.style.banner {
        banner = None;
    }
    let st = &o.style;
    let opts = RenderOpts {
        lo,
        hi,
        width: o.width,
        height: o.height,
        yaw_deg: o.yaw,
        pitch_deg: o.pitch,
        perspective: o.perspective || st.eye.is_some(),
        markers,
        banner,
        agents: o.agents,
        fit_region: st.fit_region,
        center: st.center,
        scale: st.scale,
        eye: st.eye,
        look: st.look,
        fov_deg: st.fov,
        view: st.view,
        time: st.time,
        quality: st.quality,
        samples: st.samples,
        threads: st.threads,
        sun_yaw: st.sun,
    };
    (render_png(w, &opts), summary)
}
