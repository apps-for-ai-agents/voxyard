use voxyard_core::block::*;
use voxyard_core::{mesh, texture, Mode, World};
use voxyard_render::*;

fn world() -> World {
    let mut w = World::new(5, Mode::Creative);
    let p = w.agents[0].block();
    w.begin_step(0, "test build");
    w.set(p[0] + 2, p[1], p[2], PLANKS, true);
    w.set(p[0] + 2, p[1] + 1, p[2], GLASS, true);
    w.set(p[0] + 3, p[1], p[2], DOOR, true);
    w.set(p[0] + 3, p[1] + 1, p[2], DOOR, true);
    w.set(p[0] + 2, p[1], p[2] + 1, LADDER, true);
    w.set(p[0] + 4, p[1], p[2], WATER, true);
    w.set(p[0] + 1, p[1], p[2], TORCH, true);
    w.set(p[0] + 1, p[1], p[2] + 2, ICE, true);
    w.end_step();
    w
}

fn opts() -> RenderOpts {
    let w = world();
    let p = w.agents[0].block();
    RenderOpts {
        width: 240,
        height: 180,
        markers: vec![Marker { pos: [p[0] + 2, p[1] + 2, p[2]], color: [230, 60, 50], label: Some("HOLE".into()) }],
        banner: Some(Banner { text: "ROOF HOLE x3 - DOOR UNREACHABLE".into(), color: [230, 60, 50] }),
        ..Default::default()
    }
}

#[test]
fn png_is_deterministic_and_valid() {
    let w = world();
    let o = opts();
    let a = render_png(&w, &o);
    let b = render_png(&w, &o);
    assert_eq!(a, b);
    assert_eq!(&a[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&a[12..16], b"IHDR");
    assert_eq!(u32::from_be_bytes([a[16], a[17], a[18], a[19]]), 240);
    assert_eq!(u32::from_be_bytes([a[20], a[21], a[22], a[23]]), 180);
    assert_eq!(&a[a.len() - 8..a.len() - 4], b"IEND");
}

#[test]
fn rgba_has_content_and_sky() {
    let w = world();
    let o = opts();
    let img = render_rgba(&w, &o);
    assert_eq!(img.len(), 240 * 180 * 4);
    let top = &img[0..4];
    assert!(top[2] > top[0], "sky should be blue at the top");
    let distinct: std::collections::HashSet<[u8; 3]> = img.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect();
    assert!(distinct.len() > 500);
}

#[test]
fn mesh_buffers_are_consistent() {
    let w = world();
    let (lo, hi) = auto_region(&w, 4);
    let m = mesh::build(&w, lo, hi);
    for mm in [&m.opaque, &m.translucent] {
        let n = mm.vertex_count();
        assert_eq!(n % 3, 0);
        assert_eq!(mm.uv.len(), n * 2);
        assert_eq!(mm.col.len(), n * 4);
        assert!(mm.uv.iter().all(|&v| (0.0..=1.0).contains(&v)));
    }
    assert!(m.opaque.vertex_count() > 1000);
    assert!(m.translucent.vertex_count() >= 12);
    let again = mesh::build(&w, lo, hi);
    assert_eq!(m.opaque.pos, again.opaque.pos);
    assert_eq!(m.opaque.col, again.opaque.col);
    assert_eq!(m.translucent.uv, again.translucent.uv);
}

#[test]
fn atlas_tiles_cover_all_blocks() {
    let a = texture::atlas();
    assert_eq!(a.len(), texture::ATLAS_W * texture::ATLAS_H * 4);
    for b in 1..BLOCK_COUNT as u8 {
        for f in 0..6 {
            assert!(texture::tile_for(b, f) < texture::TILE_COUNT);
        }
    }
}

#[test]
fn encode_png_keeps_alpha_when_needed() {
    let mut px = vec![255u8; 4 * 4 * 4];
    px[3] = 10;
    let png = encode_png(4, 4, &px);
    assert_eq!(png[25], 6);
    let png = encode_png(4, 4, &vec![255u8; 4 * 4 * 4]);
    assert_eq!(png[25], 2);
}

#[test]
fn edge_cases_do_not_panic() {
    let w = world();
    let p = w.agents[0].block();
    let sky = RenderOpts { lo: [p[0], 120, p[2]], hi: [p[0] + 4, 127, p[2] + 4], width: 64, height: 48, ..Default::default() };
    assert_eq!(render_rgba(&w, &sky).len(), 64 * 48 * 4);
    for &(yaw, pitch, persp) in &[(0.0, 90.0, false), (10.0, -40.0, true), (-720.0, 0.0, true), (45.0, 30.0, true)] {
        let o = RenderOpts { yaw_deg: yaw, pitch_deg: pitch, perspective: persp, width: 1, height: 1, ..opts() };
        assert_eq!(render_png(&w, &o)[..8], *b"\x89PNG\r\n\x1a\n");
    }
    let far = RenderOpts { markers: vec![Marker { pos: [p[0] + 300, 10, p[2] - 300], color: [255, 255, 0], label: Some("FAR AWAY".into()) }], width: 120, height: 90, ..Default::default() };
    assert_eq!(render_rgba(&w, &far).len(), 120 * 90 * 4);
}
