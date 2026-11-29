use byondapi::prelude::*;
use byondapi::sys::CByondValue;
use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

const MAX_LOCAL_R: i32 = 32;
const LOCAL_STRIDE: usize = (MAX_LOCAL_R as usize) * 2 + 1;
const RAY_EPS: f32 = 0.00045;
const WALL_INSET_DEPTH: f32 = 0.9;

#[derive(Clone, Copy)]
pub struct ShadowBox {
    pub id: u32,
    pub z: i32,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

struct WorldMap {
    width: usize,
    height: usize,
    depth: usize,
    cells: Vec<u8>,
    boxes: HashMap<u32, ShadowBox>,
}

impl WorldMap {
    fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            depth: 0,
            cells: Vec::new(),
            boxes: HashMap::new(),
        }
    }

    fn init(&mut self, w: usize, h: usize, d: usize) {
        self.width = w;
        self.height = h;
        self.depth = d;
        self.cells = vec![0; w * h * d];
        self.boxes.clear();
    }

    #[inline(always)]
    fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if x < 1 || y < 1 || z < 1 {
            return 0;
        }
        let (xu, yu, zu) = (x as usize, y as usize, z as usize);
        if xu > self.width || yu > self.height || zu > self.depth {
            return 0;
        }
        let idx = (zu - 1) * (self.width * self.height) + (yu - 1) * self.width + (xu - 1);
        self.cells.get(idx).copied().unwrap_or(0)
    }

    #[inline(always)]
    fn set(&mut self, x: usize, y: usize, z: usize, val: u8) {
        if x < 1 || y < 1 || z < 1 || x > self.width || y > self.height || z > self.depth {
            return;
        }
        let idx = (z - 1) * (self.width * self.height) + (y - 1) * self.width + (x - 1);
        if idx < self.cells.len() {
            self.cells[idx] = val;
        }
    }
}

static WORLD_MAP: LazyLock<RwLock<WorldMap>> = LazyLock::new(|| RwLock::new(WorldMap::new()));

#[unsafe(no_mangle)]
pub unsafe extern "C" fn init_map_bounds(argc: u32, argv: *const CByondValue) -> CByondValue {
    if argc >= 3 && !argv.is_null() {
        let args = unsafe { std::slice::from_raw_parts(argv, argc as usize) };
        let w = ByondValue(args[0]).get_number().unwrap_or(255.0) as usize;
        let h = ByondValue(args[1]).get_number().unwrap_or(255.0) as usize;
        let d = ByondValue(args[2]).get_number().unwrap_or(1.0) as usize;

        if let Ok(mut map) = WORLD_MAP.write() {
            map.init(w, h, d);
        }
    }
    ByondValue::new_num(1.0).0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn set_map_cell(argc: u32, argv: *const CByondValue) -> CByondValue {
    if argc >= 4 && !argv.is_null() {
        let args = unsafe { std::slice::from_raw_parts(argv, argc as usize) };
        let x = ByondValue(args[0]).get_number().unwrap_or(0.0) as usize;
        let y = ByondValue(args[1]).get_number().unwrap_or(0.0) as usize;
        let z = ByondValue(args[2]).get_number().unwrap_or(0.0) as usize;
        let val = ByondValue(args[3]).get_number().unwrap_or(0.0) as u8;

        if let Ok(mut map) = WORLD_MAP.write() {
            map.set(x, y, z, val);
        }
    }
    ByondValue::new_num(1.0).0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn bulk_set_map_cells(argc: u32, argv: *const CByondValue) -> CByondValue {
    if argc >= 1 && !argv.is_null() {
        let raw_val = unsafe { *argv };
        let list_val = ByondValue(raw_val);

        if let Ok(cells_list) = list_val.get_list() {
            if let Ok(mut map) = WORLD_MAP.write() {
                let len = cells_list.len();
                let mut i = 0;
                while i + 3 < len {
                    let x = cells_list[i].get_number().unwrap_or(0.0) as usize;
                    let y = cells_list[i + 1].get_number().unwrap_or(0.0) as usize;
                    let z = cells_list[i + 2].get_number().unwrap_or(0.0) as usize;
                    let val = cells_list[i + 3].get_number().unwrap_or(0.0) as u8;
                    map.set(x, y, z, val);
                    i += 4;
                }
            }
        }
    }
    ByondValue::new_num(1.0).0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn set_box_world(argc: u32, argv: *const CByondValue) -> CByondValue {
    if argc >= 8 && !argv.is_null() {
        let args = unsafe { std::slice::from_raw_parts(argv, argc as usize) };
        let id = ByondValue(args[0]).get_number().unwrap_or(0.0) as u32;
        let z = ByondValue(args[1]).get_number().unwrap_or(1.0) as i32;
        let wx = ByondValue(args[2]).get_number().unwrap_or(0.0);
        let wy = ByondValue(args[3]).get_number().unwrap_or(0.0);

        let px1 = ByondValue(args[4]).get_number().unwrap_or(0.0);
        let py1 = ByondValue(args[5]).get_number().unwrap_or(0.0);
        let px2 = ByondValue(args[6]).get_number().unwrap_or(32.0);
        let py2 = ByondValue(args[7]).get_number().unwrap_or(32.0);

        let x1 = wx + px1.min(px2) / 32.0;
        let y1 = wy + py1.min(py2) / 32.0;
        let x2 = wx + px1.max(px2) / 32.0;
        let y2 = wy + py1.max(py2) / 32.0;

        if let Ok(mut map) = WORLD_MAP.write() {
            map.boxes.insert(id, ShadowBox { id, z, x1, y1, x2, y2 });
        }
    }
    ByondValue::new_num(1.0).0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn remove_box_by_id(argc: u32, argv: *const CByondValue) -> CByondValue {
    if argc >= 1 && !argv.is_null() {
        let raw_val = unsafe { *argv };
        let id = ByondValue(raw_val).get_number().unwrap_or(0.0) as u32;

        if let Ok(mut map) = WORLD_MAP.write() {
            map.boxes.remove(&id);
        }
    }
    ByondValue::new_num(1.0).0
}

struct LocalGrid {
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
    cells: [u8; LOCAL_STRIDE * LOCAL_STRIDE],
}

impl LocalGrid {
    fn from_map(map: &WorldMap, center_x: i32, center_y: i32, z: i32, r_i32: i32) -> Self {
        let r = r_i32.clamp(1, MAX_LOCAL_R);
        let min_x = center_x - r;
        let min_y = center_y - r;
        let max_x = center_x + r;
        let max_y = center_y + r;
        let mut grid = Self {
            min_x,
            min_y,
            max_x,
            max_y,
            cells: [0; LOCAL_STRIDE * LOCAL_STRIDE],
        };

        for ty in min_y..=max_y {
            let row = (ty - min_y) as usize * LOCAL_STRIDE;
            for tx in min_x..=max_x {
                let col = (tx - min_x) as usize;
                grid.cells[row + col] = map.get(tx, ty, z);
            }
        }
        grid
    }

    #[inline(always)]
    fn get(&self, x: i32, y: i32) -> u8 {
        if x < self.min_x || x > self.max_x || y < self.min_y || y > self.max_y {
            return 0;
        }
        let idx = (y - self.min_y) as usize * LOCAL_STRIDE + (x - self.min_x) as usize;
        self.cells[idx]
    }

    #[inline(always)]
    fn is_wall(&self, x: i32, y: i32) -> bool {
        self.get(x, y) == 1
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SegKind {
    Bound,
    WallSouth,
    WallNorth,
    WallWest,
    WallEast,
    Tree,
    Box,
}

#[derive(Clone, Copy)]
struct Segment {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    dx: f32,
    dy: f32,
    kind: SegKind,
}

#[derive(Clone, Copy)]
struct RayHit {
    x: f32,
    y: f32,
    seg_idx: usize,
}

#[inline(always)]
fn wrap_angle(mut a: f32) -> f32 {
    let pi = std::f32::consts::PI;
    let two_pi = std::f32::consts::TAU;
    while a >= pi {
        a -= two_pi;
    }
    while a < -pi {
        a += two_pi;
    }
    a
}

fn clip_segment_to_box(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
) -> Option<(f32, f32, f32, f32)> {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;

    let checks = [
        (-dx, x1 - min_x),
        (dx, max_x - x1),
        (-dy, y1 - min_y),
        (dy, max_y - y1),
    ];

    for &(p, q) in &checks {
        if p.abs() < 1e-8 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }

    let nx1 = x1 + t0 * dx;
    let ny1 = y1 + t0 * dy;
    let nx2 = x1 + t1 * dx;
    let ny2 = y1 + t1 * dy;
    if (nx2 - nx1).hypot(ny2 - ny1) < 1e-4 {
        return None;
    }
    Some((nx1, ny1, nx2, ny2))
}

#[inline(always)]
fn segment_proper_intersection(a: &Segment, b: &Segment) -> Option<(f32, f32)> {
    let denom = a.dx * b.dy - a.dy * b.dx;
    if denom.abs() < 1e-7 {
        return None;
    }
    let rx = b.x1 - a.x1;
    let ry = b.y1 - a.y1;
    let t = (rx * b.dy - ry * b.dx) / denom;
    let u = (rx * a.dy - ry * a.dx) / denom;
    if t > 0.001 && t < 0.999 && u > 0.001 && u < 0.999 {
        Some((a.x1 + t * a.dx, a.y1 + t * a.dy))
    } else {
        None
    }
}

#[inline(always)]
fn calc_tri_matrix(ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32) -> [f32; 6] {
    let a = (bx - ax) / 32.0;
    let d = (by - ay) / 32.0;
    let b = (cx - ax) / 32.0;
    let e = (cy - ay) / 32.0;

    let c_mat = ax + 16.0 * a + 16.0 * b - 16.0;
    let f_mat = ay + 16.0 * d + 16.0 * e - 16.0;

    [a, b, c_mat, d, e, f_mat]
}

#[inline(always)]
fn push_tri(
    out: &mut Vec<ByondValue>,
    anchor_x: f32,
    anchor_y: f32,
    key: u32,
    m: [f32; 6],
) {
    out.push(ByondValue::new_num(anchor_x));
    out.push(ByondValue::new_num(anchor_y));
    for val in m {
        out.push(ByondValue::new_num(val));
    }
    out.push(ByondValue::new_num(key as f32));
}

#[inline(always)]
fn emit_wall_slice(
    out: &mut Vec<ByondValue>,
    next_key: &mut u32,
    txf: f32,
    tyf: f32,
    kind: SegKind,
    p1x: f32,
    p1y: f32,
    p2x: f32,
    p2y: f32,
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
) {
    let af_x = txf;
    let af_y = tyf;

    let (ax1, ay1, ax2, ay2, bx1, by1, bx2, by2, span_px) = match kind {
        SegKind::WallSouth => {
            let x_a = p1x.min(p2x);
            let x_b = p1x.max(p2x);
            if x_b - x_a < 0.02 { return; }
            let y_in = (p1y + WALL_INSET_DEPTH).min(max_y);
            if y_in - p1y < 0.05 { return; }
            (x_a, p1y, x_b, p1y, x_a, y_in, x_b, y_in, (x_b - x_a) * 32.0)
        }
        SegKind::WallNorth => {
            let x_a = p1x.min(p2x);
            let x_b = p1x.max(p2x);
            if x_b - x_a < 0.02 { return; }
            let y_in = (p1y - WALL_INSET_DEPTH).max(min_y);
            if p1y - y_in < 0.05 { return; }
            (x_a, y_in, x_b, y_in, x_a, p1y, x_b, p1y, (x_b - x_a) * 32.0)
        }
        SegKind::WallWest => {
            let y_a = p1y.min(p2y);
            let y_b = p1y.max(p2y);
            if y_b - y_a < 0.02 { return; }
            let x_in = (p1x + WALL_INSET_DEPTH).min(max_x);
            if x_in - p1x < 0.05 { return; }
            (p1x, y_a, x_in, y_a, p1x, y_b, x_in, y_b, (y_b - y_a) * 32.0)
        }
        SegKind::WallEast => {
            let y_a = p1y.min(p2y);
            let y_b = p1y.max(p2y);
            if y_b - y_a < 0.02 { return; }
            let x_in = (p1x - WALL_INSET_DEPTH).max(min_x);
            if p1x - x_in < 0.05 { return; }
            (x_in, y_a, p1x, y_a, x_in, y_b, p1x, y_b, (y_b - y_a) * 32.0)
        }
        _ => return,
    };

    let w1x = (ax1 - txf) * 32.0;
    let w1y = (ay1 - tyf) * 32.0;
    let w2x = (ax2 - txf) * 32.0;
    let w2y = (ay2 - tyf) * 32.0;
    let h1x = (bx1 - txf) * 32.0;
    let h1y = (by1 - tyf) * 32.0;
    let h2x = (bx2 - txf) * 32.0;
    let h2y = (by2 - tyf) * 32.0;

    let dx = h1x - w2x;
    let dy = h1y - w2y;
    let dlen = (dx * dx + dy * dy).sqrt();
    let ov_dist = 0.5_f32.min(span_px * 0.2);
    let (ov_x, ov_y) = if dlen > 0.001 {
        (dx / dlen * ov_dist, dy / dlen * ov_dist)
    } else {
        (0.0, 0.0)
    };

    *next_key += 1;
    push_tri(
        out,
        af_x,
        af_y,
        *next_key,
        calc_tri_matrix(w1x, w1y, w2x, w2y, h2x + ov_x, h2y + ov_y),
    );

    *next_key += 1;
    push_tri(
        out,
        af_x,
        af_y,
        *next_key,
        calc_tri_matrix(w1x, w1y, h2x, h2y, h1x - ov_x, h1y - ov_y),
    );
}

#[inline(always)]
fn add_clipped_segment(
    segs: &mut Vec<Segment>,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    kind: SegKind,
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
) {
    if let Some((cx1, cy1, cx2, cy2)) = clip_segment_to_box(x1, y1, x2, y2, min_x, min_y, max_x, max_y) {
        segs.push(Segment {
            x1: cx1,
            y1: cy1,
            x2: cx2,
            y2: cy2,
            dx: cx2 - cx1,
            dy: cy2 - cy1,
            kind,
        });
    }
}

fn build_visibility_polygon(
    anchor_x: i32,
    anchor_y: i32,
    px: f32,
    py: f32,
    radius: f32,
    grid: &LocalGrid,
    nearby_boxes: &[ShadowBox],
    out: &mut Vec<ByondValue>,
) {
    let min_x = px - radius;
    let min_y = py - radius;
    let max_x = px + radius;
    let max_y = py + radius;

    let txf = anchor_x as f32;
    let tyf_anchor = anchor_y as f32;

    let mut segs: Vec<Segment> = Vec::with_capacity(128);

    segs.push(Segment { x1: min_x, y1: min_y, x2: max_x, y2: min_y, dx: max_x - min_x, dy: 0.0, kind: SegKind::Bound });
    segs.push(Segment { x1: max_x, y1: min_y, x2: max_x, y2: max_y, dx: 0.0, dy: max_y - min_y, kind: SegKind::Bound });
    segs.push(Segment { x1: max_x, y1: max_y, x2: min_x, y2: max_y, dx: min_x - max_x, dy: 0.0, kind: SegKind::Bound });
    segs.push(Segment { x1: min_x, y1: max_y, x2: min_x, y2: min_y, dx: 0.0, dy: min_y - max_y, kind: SegKind::Bound });

    for ty in grid.min_y..=grid.max_y {
        let tyf = ty as f32;
        let tyf1 = tyf + 1.0;

        for tx in grid.min_x..=grid.max_x {
            let cell = grid.get(tx, ty);
            if cell == 1 {
                let txf_w = tx as f32;
                let txf1_w = txf_w + 1.0;

                if py < tyf && tyf < max_y - 1e-4 && tyf > min_y + 1e-4 && !grid.is_wall(tx, ty - 1) {
                    let prev = grid.is_wall(tx - 1, ty) && !grid.is_wall(tx - 1, ty - 1);
                    if !prev {
                        let mut x2 = tx;
                        while x2 < grid.max_x && grid.is_wall(x2 + 1, ty) && !grid.is_wall(x2 + 1, ty - 1) {
                            x2 += 1;
                        }
                        add_clipped_segment(&mut segs, txf_w, tyf, (x2 + 1) as f32, tyf, SegKind::WallSouth, min_x, min_y, max_x, max_y);
                    }
                }

                if py > tyf1 && tyf1 > min_y + 1e-4 && tyf1 < max_y - 1e-4 && !grid.is_wall(tx, ty + 1) {
                    let prev = grid.is_wall(tx - 1, ty) && !grid.is_wall(tx - 1, ty + 1);
                    if !prev {
                        let mut x2 = tx;
                        while x2 < grid.max_x && grid.is_wall(x2 + 1, ty) && !grid.is_wall(x2 + 1, ty + 1) {
                            x2 += 1;
                        }
                        add_clipped_segment(&mut segs, txf_w, tyf1, (x2 + 1) as f32, tyf1, SegKind::WallNorth, min_x, min_y, max_x, max_y);
                    }
                }

                if px < txf_w && txf_w < max_x - 1e-4 && txf_w > min_x + 1e-4 && !grid.is_wall(tx - 1, ty) {
                    let prev = grid.is_wall(tx, ty - 1) && !grid.is_wall(tx - 1, ty - 1);
                    if !prev {
                        let mut y2 = ty;
                        while y2 < grid.max_y && grid.is_wall(tx, y2 + 1) && !grid.is_wall(tx - 1, y2 + 1) {
                            y2 += 1;
                        }
                        add_clipped_segment(&mut segs, txf_w, tyf, txf_w, (y2 + 1) as f32, SegKind::WallWest, min_x, min_y, max_x, max_y);
                    }
                }

                if px > txf1_w && txf1_w > min_x + 1e-4 && txf1_w < max_x - 1e-4 && !grid.is_wall(tx + 1, ty) {
                    let prev = grid.is_wall(tx, ty - 1) && !grid.is_wall(tx + 1, ty - 1);
                    if !prev {
                        let mut y2 = ty;
                        while y2 < grid.max_y && grid.is_wall(tx, y2 + 1) && !grid.is_wall(tx + 1, y2 + 1) {
                            y2 += 1;
                        }
                        add_clipped_segment(&mut segs, txf1_w, tyf, txf1_w, (y2 + 1) as f32, SegKind::WallEast, min_x, min_y, max_x, max_y);
                    }
                }
            } else if cell == 2 {
                let cx = tx as f32 + 0.5;
                let cy = tyf + 0.5;
                let vx = cx - px;
                let vy = cy - py;
                let dist_sq = vx * vx + vy * vy;
                let r = 0.35_f32;
                if dist_sq > r * r {
                    let dist = dist_sq.sqrt();
                    let ux = vx / dist;
                    let uy = vy / dist;
                    let nx = -uy;
                    let ny = ux;
                    let offset = r * 0.25;
                    let t1x = cx + nx * r + ux * offset;
                    let t1y = cy + ny * r + uy * offset;
                    let t2x = cx - nx * r + ux * offset;
                    let t2y = cy - ny * r + uy * offset;
                    add_clipped_segment(&mut segs, t1x, t1y, t2x, t2y, SegKind::Tree, min_x, min_y, max_x, max_y);
                }
            }
        }
    }

    for sbox in nearby_boxes {
        let inside = px >= sbox.x1 && px <= sbox.x2 && py >= sbox.y1 && py <= sbox.y2;
        if inside {
            continue;
        }
        if py < sbox.y1 && sbox.y1 < max_y - 1e-4 && sbox.y1 > min_y + 1e-4 {
            add_clipped_segment(&mut segs, sbox.x1, sbox.y1, sbox.x2, sbox.y1, SegKind::Box, min_x, min_y, max_x, max_y);
        }
        if py > sbox.y2 && sbox.y2 > min_y + 1e-4 && sbox.y2 < max_y - 1e-4 {
            add_clipped_segment(&mut segs, sbox.x1, sbox.y2, sbox.x2, sbox.y2, SegKind::Box, min_x, min_y, max_x, max_y);
        }
        if px < sbox.x1 && sbox.x1 < max_x - 1e-4 && sbox.x1 > min_x + 1e-4 {
            add_clipped_segment(&mut segs, sbox.x1, sbox.y1, sbox.x1, sbox.y2, SegKind::Box, min_x, min_y, max_x, max_y);
        }
        if px > sbox.x2 && sbox.x2 > min_x + 1e-4 && sbox.x2 < max_x - 1e-4 {
            add_clipped_segment(&mut segs, sbox.x2, sbox.y1, sbox.x2, sbox.y2, SegKind::Box, min_x, min_y, max_x, max_y);
        }
    }

    let mut angles: Vec<f32> = Vec::with_capacity(segs.len() * 6);
    let push_point_angles = |angles: &mut Vec<f32>, vx: f32, vy: f32| {
        let dx = vx - px;
        let dy = vy - py;
        if dx * dx + dy * dy < 1e-6 {
            return;
        }
        let a = dy.atan2(dx);
        angles.push(wrap_angle(a - RAY_EPS));
        angles.push(wrap_angle(a));
        angles.push(wrap_angle(a + RAY_EPS));
    };

    for i in 0..segs.len() {
        let s = &segs[i];
        push_point_angles(&mut angles, s.x1, s.y1);
        push_point_angles(&mut angles, s.x2, s.y2);

        if s.kind == SegKind::Tree || s.kind == SegKind::Box {
            for j in 4..segs.len() {
                if i == j {
                    continue;
                }
                if (segs[j].kind == SegKind::Tree || segs[j].kind == SegKind::Box) && j < i {
                    continue;
                }
                if let Some((ix, iy)) = segment_proper_intersection(s, &segs[j]) {
                    push_point_angles(&mut angles, ix, iy);
                }
            }
        }
    }

    angles.sort_unstable_by(|a, b| a.total_cmp(b));

    let mut unique_angles: Vec<f32> = Vec::with_capacity(angles.len());
    for a in angles {
        if let Some(&last) = unique_angles.last() {
            if (a - last).abs() < 1e-6 {
                continue;
            }
        }
        unique_angles.push(a);
    }
    if unique_angles.len() > 2 {
        let wrap_diff = (unique_angles[0] + std::f32::consts::TAU) - unique_angles[unique_angles.len() - 1];
        if wrap_diff < 1e-6 {
            unique_angles.pop();
        }
    }

    if unique_angles.len() < 3 {
        return;
    }

    let mut hits: Vec<RayHit> = Vec::with_capacity(unique_angles.len());
    for &angle in &unique_angles {
        let (ry, rx) = angle.sin_cos();
        let mut best_t = f32::INFINITY;
        let mut best_x = px;
        let mut best_y = py;
        let mut best_seg = 0usize;

        for (idx, s) in segs.iter().enumerate() {
            let denom = rx * s.dy - ry * s.dx;
            if denom.abs() < 1e-8 {
                continue;
            }
            let dx = s.x1 - px;
            let dy = s.y1 - py;
            let t = (dx * s.dy - dy * s.dx) / denom;
            if t <= 1e-5 || t >= best_t {
                continue;
            }
            let u = (dx * ry - dy * rx) / denom;
            if u >= -1e-7 && u <= 1.0 + 1e-7 {
                let uc = u.clamp(0.0, 1.0);
                best_t = t;
                best_x = s.x1 + uc * s.dx;
                best_y = s.y1 + uc * s.dy;
                best_seg = idx;
            }
        }

        if best_t.is_finite() {
            hits.push(RayHit {
                x: best_x,
                y: best_y,
                seg_idx: best_seg,
            });
        }
    }

    if hits.len() < 3 {
        return;
    }

    let p_px = (px - txf) * 32.0;
    let p_py = (py - tyf_anchor) * 32.0;
    let af_x = txf;
    let af_y = tyf_anchor;

    let mut next_key: u32 = 0;
    let mut active_wall: Option<(usize, f32, f32, f32, f32)> = None;

    let n = hits.len();
    for i in 0..n {
        let h1 = hits[i];
        let h2 = hits[(i + 1) % n];

        let h1_px = (h1.x - txf) * 32.0;
        let h1_py = (h1.y - tyf_anchor) * 32.0;
        let h2_px = (h2.x - txf) * 32.0;
        let h2_py = (h2.y - tyf_anchor) * 32.0;

        let cross = (h1_px - p_px) * (h2_py - p_py) - (h1_py - p_py) * (h2_px - p_px);
        if cross > 1e-3 {
            let vx = h2_px - p_px;
            let vy = h2_py - p_py;
            let vlen = (vx * vx + vy * vy).sqrt();
            let (h2x_ext, h2y_ext) = if vlen > 1.0 {
                (h2_px - (vy / vlen) * 0.4, h2_py + (vx / vlen) * 0.4)
            } else {
                (h2_px, h2_py)
            };

            next_key += 1;
            push_tri(
                out,
                af_x,
                af_y,
                next_key,
                calc_tri_matrix(p_px, p_py, h1_px, h1_py, h2x_ext, h2y_ext),
            );
        }

        let same_wall = h1.seg_idx == h2.seg_idx
            && matches!(
                segs[h1.seg_idx].kind,
                SegKind::WallSouth | SegKind::WallNorth | SegKind::WallWest | SegKind::WallEast
            );

        if same_wall {
            if let Some((w_seg, s_x, s_y, e_x, e_y)) = active_wall {
                if w_seg == h1.seg_idx && (e_x - h1.x).abs() < 1e-3 && (e_y - h1.y).abs() < 1e-3 {
                    active_wall = Some((w_seg, s_x, s_y, h2.x, h2.y));
                } else {
                    emit_wall_slice(out, &mut next_key, txf, tyf_anchor, segs[w_seg].kind, s_x, s_y, e_x, e_y, min_x, min_y, max_x, max_y);
                    active_wall = Some((h1.seg_idx, h1.x, h1.y, h2.x, h2.y));
                }
            } else {
                active_wall = Some((h1.seg_idx, h1.x, h1.y, h2.x, h2.y));
            }
        } else if let Some((w_seg, s_x, s_y, e_x, e_y)) = active_wall.take() {
            emit_wall_slice(out, &mut next_key, txf, tyf_anchor, segs[w_seg].kind, s_x, s_y, e_x, e_y, min_x, min_y, max_x, max_y);
        }
    }

    if let Some((w_seg, s_x, s_y, e_x, e_y)) = active_wall {
        emit_wall_slice(out, &mut next_key, txf, tyf_anchor, segs[w_seg].kind, s_x, s_y, e_x, e_y, min_x, min_y, max_x, max_y);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn calculate_shadows_step(argc: u32, argv: *const CByondValue) -> CByondValue {
    let result = std::panic::catch_unwind(|| {
        if argc < 6 || argv.is_null() {
            return ByondValue::null();
        }

        let args = unsafe { std::slice::from_raw_parts(argv, argc as usize) };
        let px: f32 = ByondValue(args[2]).get_number().unwrap_or(0.0);
        let py: f32 = ByondValue(args[3]).get_number().unwrap_or(0.0);
        let anchor_x: i32 = ByondValue(args[0]).get_number().unwrap_or(px).floor() as i32;
        let anchor_y: i32 = ByondValue(args[1]).get_number().unwrap_or(py).floor() as i32;
        let pz: i32 = ByondValue(args[4]).get_number().unwrap_or(1.0) as i32;
        let radius: f32 = ByondValue(args[5]).get_number().unwrap_or(8.0).clamp(1.0, MAX_LOCAL_R as f32);

        let map = match WORLD_MAP.read() {
            Ok(m) => m,
            Err(_) => return ByondValue::null(),
        };

        let r_i32 = radius.ceil() as i32;
        let center_x = px.floor() as i32;
        let center_y = py.floor() as i32;

        let grid = LocalGrid::from_map(&map, center_x, center_y, pz, r_i32);

        let box_r = radius + 1.5;
        let mut nearby_boxes: Vec<ShadowBox> = Vec::with_capacity(16);
        for sbox in map.boxes.values() {
            if sbox.z == pz
                && sbox.x2 >= (px - box_r)
                && sbox.x1 <= (px + box_r)
                && sbox.y2 >= (py - box_r)
                && sbox.y1 <= (py + box_r)
            {
                nearby_boxes.push(*sbox);
            }
        }

        let mut out = Vec::with_capacity(1024);
        build_visibility_polygon(anchor_x, anchor_y, px, py, radius, &grid, &nearby_boxes, &mut out);

        match ByondValue::new_list() {
            Ok(byond_list) => {
                let _ = byond_list.write_list(&out);
                byond_list
            }
            Err(_) => ByondValue::null(),
        }
    });

    match result {
        Ok(val) => val.0,
        Err(_) => ByondValue::null().0,
    }
}

#[inline(always)]
fn ray_hits_box_strict(px: f32, py: f32, dx: f32, dy: f32, dist: f32, bx1: f32, by1: f32, bx2: f32, by2: f32) -> bool {
    if dist < 0.0001 {
        return false;
    }

    let mut t_min = f32::NEG_INFINITY;
    let mut t_max = f32::INFINITY;

    if dx.abs() > 0.0001 {
        let mut tx1 = (bx1 - px) / dx;
        let mut tx2 = (bx2 - px) / dx;
        if tx1 > tx2 {
            std::mem::swap(&mut tx1, &mut tx2);
        }
        t_min = t_min.max(tx1);
        t_max = t_max.min(tx2);
    } else if px < bx1 || px > bx2 {
        return false;
    }

    if dy.abs() > 0.0001 {
        let mut ty1 = (by1 - py) / dy;
        let mut ty2 = (by2 - py) / dy;
        if ty1 > ty2 {
            std::mem::swap(&mut ty1, &mut ty2);
        }
        t_min = t_min.max(ty1);
        t_max = t_max.min(ty2);
    } else if py < by1 || py > by2 {
        return false;
    }

    if t_min <= 0.0 {
        return false;
    }

    let margin = (0.1_f32 / dist).min(0.49);
    t_min <= t_max && t_max > margin && t_min < (1.0 - margin)
}

#[inline(always)]
fn is_point_visible(px: f32, py: f32, tx: f32, ty: f32, walls: &[(f32, f32)]) -> bool {
    let dx = tx - px;
    let dy = ty - py;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 0.0001 {
        return true;
    }

    for &(bx1, by1) in walls {
        if ray_hits_box_strict(px, py, dx, dy, dist, bx1, by1, bx1 + 1.0, by1 + 1.0) {
            return false;
        }
    }
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_visible_boxes(argc: u32, argv: *const CByondValue) -> CByondValue {
    let result = std::panic::catch_unwind(|| {
        if argc < 4 || argv.is_null() {
            return ByondValue::null();
        }
        let args = unsafe { std::slice::from_raw_parts(argv, argc as usize) };
        let px = ByondValue(args[0]).get_number().unwrap_or(0.0);
        let py = ByondValue(args[1]).get_number().unwrap_or(0.0);
        let pz = ByondValue(args[2]).get_number().unwrap_or(1.0) as i32;
        let radius = ByondValue(args[3]).get_number().unwrap_or(8.0).clamp(1.0, MAX_LOCAL_R as f32);

        let map = match WORLD_MAP.read() {
            Ok(m) => m,
            Err(_) => return ByondValue::null(),
        };

        let r_i32 = radius.ceil() as i32;
        let center_x = px.floor() as i32;
        let center_y = py.floor() as i32;

        let mut walls: Vec<(f32, f32)> = Vec::with_capacity(96);
        for dy in -r_i32..=r_i32 {
            let ty = center_y + dy;
            for dx in -r_i32..=r_i32 {
                let tx = center_x + dx;
                if map.get(tx, ty, pz) == 1 {
                    walls.push((tx as f32, ty as f32));
                }
            }
        }

        let check_radius = radius + 2.0;
        let mut nearby_boxes = Vec::new();
        for sbox in map.boxes.values() {
            if sbox.z == pz
                && sbox.x2 >= (px - check_radius)
                && sbox.x1 <= (px + check_radius)
                && sbox.y2 >= (py - check_radius)
                && sbox.y1 <= (py + check_radius)
            {
                nearby_boxes.push(sbox);
            }
        }

        let mut visible_ids = Vec::new();

        for sbox in &nearby_boxes {
            let in_view_x = sbox.x2 >= (px - radius) && sbox.x1 <= (px + radius);
            let in_view_y = sbox.y2 >= (py - radius) && sbox.y1 <= (py + radius);
            if !in_view_x || !in_view_y {
                continue;
            }

            let cx = (sbox.x1 + sbox.x2) * 0.5;
            let cy = (sbox.y1 + sbox.y2) * 0.5;
            let tx1 = sbox.x1 + (sbox.x2 - sbox.x1) * 0.05;
            let tx2 = sbox.x2 - (sbox.x2 - sbox.x1) * 0.05;
            let ty1 = sbox.y1 + (sbox.y2 - sbox.y1) * 0.05;
            let ty2 = sbox.y2 - (sbox.y2 - sbox.y1) * 0.05;

            let targets = [(cx, cy), (cx, ty1), (cx, ty2), (tx1, cy), (tx2, cy)];
            let mut occluded = true;

            for &(target_x, target_y) in &targets {
                if !is_point_visible(px, py, target_x, target_y, &walls) {
                    continue;
                }

                let dx = target_x - px;
                let dy = target_y - py;
                let dist = (dx * dx + dy * dy).sqrt();

                let mut point_blocked = false;
                for other_box in &nearby_boxes {
                    if other_box.id == sbox.id {
                        continue;
                    }
                    if ray_hits_box_strict(px, py, dx, dy, dist, other_box.x1, other_box.y1, other_box.x2, other_box.y2) {
                        point_blocked = true;
                        break;
                    }
                }

                if !point_blocked {
                    occluded = false;
                    break;
                }
            }

            if !occluded {
                visible_ids.push(ByondValue::new_num(sbox.id as f32));
            }
        }

        match ByondValue::new_list() {
            Ok(byond_list) => {
                let _ = byond_list.write_list(&visible_ids);
                byond_list
            }
            Err(_) => ByondValue::null(),
        }
    });

    match result {
        Ok(val) => val.0,
        Err(_) => ByondValue::null().0,
    }
}