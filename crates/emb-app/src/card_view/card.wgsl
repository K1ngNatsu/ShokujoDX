// The 3D view on the graphics card (P35 Milestone 1, the trial, ADR 0370).
// `card_view.rs` puts the numbers of the engine (`surface::card`) before this
// text as constants, so a number has one place.
//
// The passes of a block: threads (the highest thread wins, by depth), cover
// (the part of each pixel that no thread covers), resolve (the heights),
// holes, means (the heights round a pixel), shade (the light, at the detail),
// smaller (the mean of the pixels of the detail). Then the picture: overlay
// (for the canvas) or tilt (from an angle).
//
// No compute shaders and no storage buffers: WebGL2 does not have them.

struct U {
    // The place of the first pixel of the block, mm from the corner of the
    // design, and the pixels of the detail for each mm.
    origin: vec2f,
    ppm: f32,
    // The pixels of the detail in a pixel of the picture, on a side.
    ss: f32,
    // The size of the detail, pixels.
    size: vec2f,
    // The means have one pixel for each `m` pixels of the detail.
    m: f32,
    top: f32,
    // The direction of each light and its part.
    l0: vec4f,
    l1: vec4f,
    strength: f32,
    shadows: f32,
    lights_off: f32,
    lace: f32,
    // The needle holes: radius, mm, and darkness.
    hole: vec2f,
    // The height of a pile, mm (0: no thread sinks in it).
    pile_mm: f32,
    loft_ppm: f32,
    // The pieces: pixels for each mm (0: no pieces).
    base_ppm: f32,
    // Heights go to the depth `(z + LOW) / z_range`.
    z_range: f32,
    // The corner of the design in the repeat of the fabric, mm.
    fabric_at: vec2f,
    // The size of the picture of the fabric, mm.
    fabric_span: vec2f,
    // The apron of the block, pixels of the detail.
    apron: vec2f,
    // The place of the block in the picture, pixels.
    place: vec2f,
    unused: vec2f,
    kinds: array<vec4f, 6>,
}

@group(0) @binding(0) var<uniform> u: U;

const LOW: f32 = 1.5;

fn to_depth(z: f32) -> f32 {
    return clamp((z + LOW) / u.z_range, 0.0, 1.0);
}

fn lin1(v: f32) -> f32 {
    return select(pow((v + 0.055) / 1.055, 2.4), v / 12.92, v <= 0.04045);
}
fn lin(c: vec3f) -> vec3f {
    return vec3f(lin1(c.x), lin1(c.y), lin1(c.z));
}
fn srgb1(v: f32) -> f32 {
    return select(1.055 * pow(max(v, 0.0), 1.0 / 2.4) - 0.055, 12.92 * v, v <= 0.0031308);
}
fn srgb(c: vec3f) -> vec3f {
    return vec3f(srgb1(c.x), srgb1(c.y), srgb1(c.z));
}
// The tone curve of `sheen::tone` (its knee is 1).
fn tone(c: vec3f) -> vec3f {
    let y = dot(c, vec3f(0.2126, 0.7152, 0.0722));
    return clamp(select(c / max(y, 1e-6), c, y <= 1.0), vec3f(0.0), vec3f(1.0));
}

// ---------------------------------------------------------------- full screen

@vertex
fn full_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4f(x, y, 0.0, 1.0);
}

// ---------------------------------------------------------------- the pieces

@group(1) @binding(0) var base_height: texture_2d<f32>;
@group(1) @binding(1) var base_color: texture_2d<f32>;
@group(1) @binding(2) var base_part: texture_2d<f32>;
@group(1) @binding(3) var heights: texture_2d<f32>;

fn base_pixel(pos: vec2f) -> vec2i {
    let mm = u.origin + pos / u.ppm;
    return vec2i(floor(mm * u.base_ppm));
}
fn in_base(p: vec2i) -> bool {
    let n = vec2i(textureDimensions(base_height));
    return u.base_ppm > 0.0 && all(p >= vec2i(0)) && all(p < n);
}

struct Solid {
    @location(0) color: vec4f,
    @location(1) aux: vec4f,
    // The height again as a color: WebGL2 cannot read a depth pixel by pixel.
    @location(2) height: vec4f,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn base_fs(@builtin(position) pos: vec4f) -> Solid {
    let p = base_pixel(pos.xy);
    if (!in_base(p)) {
        discard;
    }
    var out: Solid;
    out.color = textureLoad(base_color, p, 0);
    out.aux = vec4f(0.5, 0.5, 0.5, 0.0);
    let z = textureLoad(base_height, p, 0).r;
    out.height = vec4f(z, 0.0, 0.0, 1.0);
    out.depth = to_depth(z);
    return out;
}

@fragment
fn base_cover_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = base_pixel(pos.xy);
    if (!in_base(p)) {
        discard;
    }
    return vec4f(1.0 - textureLoad(base_part, p, 0).r);
}

// ---------------------------------------------------------------- the threads

struct Thread {
    // The first needle point and the direction.
    @location(0) at: vec4f,
    // The length, half the width, the length before, the turn of the plies.
    @location(1) shape: vec4f,
    // The first height, the number of heights, the color with the material,
    // the direction (two bytes) with 1 for a cord.
    @location(2) data: vec4u,
}

struct Along {
    @builtin(position) pos: vec4f,
    // Along and across the thread, mm.
    @location(0) q: vec2f,
    @location(1) @interpolate(flat) shape: vec4f,
    @location(2) @interpolate(flat) data: vec4u,
}

fn on_block(mm: vec2f) -> vec4f {
    let px = (mm - u.origin) * u.ppm / u.size;
    return vec4f(px.x * 2.0 - 1.0, 1.0 - px.y * 2.0, 0.0, 1.0);
}

@vertex
fn thread_vs(@builtin(vertex_index) i: u32, t: Thread) -> Along {
    let reach = t.shape.y + 1.0 / u.ppm;
    let q = vec2f(select(-reach, t.shape.x + reach, (i & 1u) == 1u), select(-reach, reach, (i & 2u) == 2u));
    let d = t.at.zw;
    var out: Along;
    out.pos = on_block(t.at.xy + d * q.x + vec2f(-d.y, d.x) * q.y);
    out.q = q;
    out.shape = t.shape;
    out.data = t.data;
    return out;
}

// The distance from the middle line, and the part of the pixel that the
// thread covers.
fn near(a: Along) -> vec2f {
    let half = a.shape.y;
    let cord = (a.data.w >> 16u) != 0u;
    let cap = select(min(half, a.shape.x * 0.5), 0.0, cord);
    let e = vec2f(a.q.x - clamp(a.q.x, cap, max(a.shape.x - cap, cap)), a.q.y);
    let d = length(e);
    return vec2f(d, clamp((half - d) * u.ppm + 0.5, 0.0, 1.0));
}

@fragment
fn cover_fs(a: Along) -> @location(0) vec4f {
    let c = near(a).y;
    if (c <= 0.0) {
        discard;
    }
    return vec4f(1.0 - c);
}

@group(1) @binding(4) var lines: texture_2d<f32>;

fn line_height(k: u32) -> f32 {
    let w = textureDimensions(lines).x;
    return textureLoad(lines, vec2u(k % w, k / w), 0).r;
}

// A wave with one turn for each 1 of `t`, from -1 to 1 (`surface::wave`).
fn wave(t: f32) -> f32 {
    let f = fract(t);
    return select(-16.0 * (f - 0.5) * (1.0 - f), 16.0 * f * (0.5 - f), f < 0.5);
}

@fragment
fn thread_fs(a: Along) -> Solid {
    let n = near(a);
    if (n.y <= 0.0) {
        discard;
    }
    let half = a.shape.y;
    let across = min(n.x / half, 1.0);
    let f = clamp(a.q.x / a.shape.x, 0.0, 1.0) * f32(a.data.y - 1u);
    let k = min(u32(f), a.data.y - 2u);
    let z0 = line_height(a.data.x + k);
    let z1 = line_height(a.data.x + k + 1u);
    let zc = z0 + (z1 - z0) * clamp(f - f32(k), 0.0, 1.0);
    var floor_z = 0.0;
    let p = base_pixel(a.pos.xy);
    if (in_base(p)) {
        floor_z = textureLoad(base_height, p, 0).r;
    }
    var z = floor_z + max(zc - floor_z, 0.0) * sqrt(max(1.0 - across * across, 0.0));
    let ply = wave((a.shape.z + a.q.x) / a.shape.w + 0.6 * a.q.y / half);
    if ((a.data.w >> 16u) != 0u) {
        z *= 1.0 - CORD_TWIST * (0.5 - 0.5 * ply);
    }
    var out: Solid;
    out.color = unpack4x8unorm(a.data.z);
    let axis = unpack4x8unorm(a.data.w).xy;
    out.aux = vec4f(axis, ply * 0.5 + 0.5, 0.0);
    out.height = vec4f(z, 0.0, 0.0, 1.0);
    out.depth = to_depth(z);
    return out;
}

// ---------------------------------------------------------------- the heights

@group(1) @binding(5) var tops: texture_2d<f32>;
@group(1) @binding(6) var colors: texture_2d<f32>;
@group(1) @binding(7) var opens: texture_2d<f32>;
@group(1) @binding(8) var loft: texture_2d<f32>;

fn behind_at(pos: vec2f) -> f32 {
    let p = base_pixel(pos);
    if (!in_base(p)) {
        return 0.0;
    }
    return textureLoad(base_part, p, 0).g;
}

@fragment
fn resolve_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = vec2i(pos.xy);
    var z = textureLoad(tops, p, 0).r;
    // The batting of a quilt lifts the fabric far from the stitches.
    if (u.loft_ppm > 0.0 && round(textureLoad(colors, p, 0).a * 255.0) == 0.0 && behind_at(pos.xy) == 0.0) {
        let at = (u.origin + pos.xy / u.ppm) * u.loft_ppm - 0.5;
        let i = vec2i(floor(at));
        let t = at - floor(at);
        let n = vec2i(textureDimensions(loft)) - 1;
        let a = textureLoad(loft, clamp(i, vec2i(0), n), 0).r;
        let b = textureLoad(loft, clamp(i + vec2i(1, 0), vec2i(0), n), 0).r;
        let c = textureLoad(loft, clamp(i + vec2i(0, 1), vec2i(0), n), 0).r;
        let d = textureLoad(loft, clamp(i + vec2i(1, 1), vec2i(0), n), 0).r;
        z += mix(mix(a, b, t.x), mix(c, d, t.x), t.y);
    }
    return vec4f(z, 0.0, 0.0, 1.0);
}

// The needle holes: a dent at each needle point.
struct Hole {
    @builtin(position) pos: vec4f,
    @location(0) q: vec2f,
}

@vertex
fn hole_vs(@builtin(vertex_index) i: u32, t: Thread) -> Hole {
    var corner = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
        vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
    );
    let q = corner[i % 6u];
    // No needle goes through a cord.
    let r = select(u.hole.x, 0.0, (t.data.w >> 16u) != 0u);
    let at = t.at.xy + t.at.zw * select(0.0, t.shape.x, i >= 6u);
    var out: Hole;
    out.pos = on_block(at + q * r);
    out.q = q;
    return out;
}

@fragment
fn hole_fs(h: Hole) -> @location(0) vec4f {
    let q = dot(h.q, h.q);
    if (q >= 1.0) {
        discard;
    }
    // A thread that lies over a hole does not go into it.
    let z = textureLoad(heights, vec2i(h.pos.xy), 0).r;
    let low = clamp(1.0 - z / HOLE_DEPTH_MM, 0.0, 1.0);
    return vec4f(1.0 - u.hole.y * (1.0 - q) * low);
}

// ---------------------------------------------------------------- the means

@group(1) @binding(9) var means: texture_2d<f32>;

// The first mean, across: the heights in the radius of the gaps, in half the
// radius of the room, and the cover in the radius of a pile.
@fragment
fn mean_first_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let n = vec2i(textureDimensions(heights)) - 1;
    let c = vec2i(floor(pos.xy) * u.m + floor(u.m * 0.5));
    let bppm = u.ppm / u.m;
    let r = vec3i(max(vec3f(1.0), round(vec3f(GAP_RADIUS_MM, ROOM_RADIUS_MM * 0.5, PILE_RADIUS_MM) * bppm)));
    let far = select(max(r.x, r.y), max(max(r.x, r.y), r.z), u.pile_mm > 0.0);
    var sum = vec3f(0.0);
    for (var k = -far; k <= far; k++) {
        let p = clamp(c + vec2i(k * i32(u.m), 0), vec2i(0), n);
        let z = textureLoad(heights, p, 0).r;
        let w = vec3f(vec3i(abs(k)) <= r);
        var cover = 0.0;
        if (u.pile_mm > 0.0) {
            cover = 1.0 - textureLoad(opens, p, 0).r;
        }
        sum += w * vec3f(z, z, cover);
    }
    return vec4f(sum / vec3f(r * 2 + 1), 1.0);
}

fn mean_line(pos: vec2f, step: vec2i, all_of_them: bool) -> vec4f {
    let n = vec2i(textureDimensions(means)) - 1;
    let c = vec2i(pos);
    let bppm = u.ppm / u.m;
    let r = vec3i(max(vec3f(1.0), round(vec3f(GAP_RADIUS_MM, ROOM_RADIUS_MM * 0.5, PILE_RADIUS_MM) * bppm)));
    var far = r.y;
    if (all_of_them) {
        far = select(max(r.x, r.y), max(max(r.x, r.y), r.z), u.pile_mm > 0.0);
    }
    var sum = vec3f(0.0);
    for (var k = -far; k <= far; k++) {
        let v = textureLoad(means, clamp(c + step * k, vec2i(0), n), 0).xyz;
        sum += vec3f(vec3i(abs(k)) <= r) * v;
    }
    let mean = sum / vec3f(r * 2 + 1);
    if (all_of_them) {
        return vec4f(mean, 1.0);
    }
    // The second mean of the room only.
    let own = textureLoad(means, c, 0);
    return vec4f(own.x, mean.y, own.z, 1.0);
}

@fragment
fn mean_down_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    return mean_line(pos.xy, vec2i(0, 1), true);
}
@fragment
fn room_across_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    return mean_line(pos.xy, vec2i(1, 0), false);
}
@fragment
fn room_down_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    return mean_line(pos.xy, vec2i(0, 1), false);
}

// ---------------------------------------------------------------- the light

@group(1) @binding(10) var aux: texture_2d<f32>;
@group(1) @binding(11) var holes: texture_2d<f32>;
@group(1) @binding(12) var smooth_sampler: sampler;
@group(1) @binding(13) var pile: texture_2d<f32>;
@group(1) @binding(14) var repeat_sampler: sampler;

fn z_at(p: vec2i) -> f32 {
    return textureLoad(heights, clamp(p, vec2i(0), vec2i(u.size) - 1), 0).r;
}

fn mean_at(pos: vec2f) -> vec3f {
    let n = vec2f(textureDimensions(means));
    return textureSampleLevel(means, smooth_sampler, pos / u.m / n, 0.0).xyz;
}

// The shadow at a pixel in the light `v` (`surface::shadow_with`).
fn shadow(pos: vec2f, z0: f32, v: vec3f) -> f32 {
    let flat = length(v.xy);
    if (flat < 1e-6 || u.strength <= 0.0 || u.shadows == 0.0) {
        return 0.0;
    }
    let step = v.xy / flat;
    let rise = v.z / flat / u.ppm;
    let n = i32(ceil(max(min((u.top - z0) / rise, SHADOW_MAX_MM * u.ppm), 0.0)));
    var dark = 0.0;
    for (var k = 1; k <= n; k++) {
        let p = pos + step * f32(k);
        if (any(p < vec2f(0.0)) || any(p >= u.size)) {
            break;
        }
        let over = textureLoad(heights, vec2i(p), 0).r - (z0 + rise * f32(k));
        dark = max(dark, over / SHADOW_SOFT_MM);
        if (dark >= 1.0) {
            break;
        }
    }
    return clamp(dark, 0.0, 1.0);
}

fn lobe(angle: f32, l: vec3f, sharp: f32) -> f32 {
    let t = dot(vec2f(cos(angle), sin(angle)), l.xy);
    return pow(max(1.0 - t * t, 0.0), sharp * 0.5);
}

fn half_of(l: vec3f) -> vec3f {
    return normalize(l + vec3f(0.0, 0.0, 1.0));
}

fn sum_of_lights(n: vec3f) -> f32 {
    return u.l0.w * max(dot(n, u.l0.xyz), 0.0) + u.l1.w * max(dot(n, u.l1.xyz), 0.0);
}

struct Lit {
    // The light of the threads (linear) times the part that they cover, and
    // that part.
    @location(0) thread: vec4f,
    // The light of the fabric times the part that is open, and the part that
    // is a hole.
    @location(1) ground: vec4f,
}

@fragment
fn shade_fs(@builtin(position) position: vec4f) -> Lit {
    let pos = position.xy;
    let p = vec2i(pos);
    let z = z_at(p);
    let d = 2.0 / u.ppm;
    let slope = vec2f(z_at(p + vec2i(1, 0)) - z_at(p - vec2i(1, 0)), z_at(p + vec2i(0, 1)) - z_at(p - vec2i(0, 1))) / d;
    let n = normalize(vec3f(-slope, 1.0));
    let c4 = textureLoad(colors, p, 0);
    let material = i32(round(c4.a * 255.0));
    let mean = mean_at(pos);
    var cover = 1.0 - textureLoad(opens, p, 0).r;
    let behind = behind_at(pos);
    let depth = max(mean.x - z, 0.0);
    let open = (1.0 - GAP_DARK * min(depth / GAP_DEPTH_MM, 1.0)) * textureLoad(holes, p, 0).r;
    let mm = u.origin + pos / u.ppm;
    // The pile hides the threads where it is higher than them.
    if (u.pile_mm > 0.0 && cover > 0.0) {
        let press = clamp((mean.z - PILE_PRESS_FROM) / (1.0 - PILE_PRESS_FROM), 0.0, 1.0);
        let high = textureSampleLevel(pile, repeat_sampler, (mm + u.fabric_at) / u.fabric_span, 0.0).r;
        let top = high * u.pile_mm * (1.0 - PILE_PRESS * press);
        cover *= 1.0 - clamp((top - z) / PILE_SOFT_MM, 0.0, 1.0) * PILE_HIDE;
    }
    var dark = u.l0.w * shadow(pos, z, u.l0.xyz);
    if (u.l1.w > 0.0) {
        dark += u.l1.w * shadow(pos, z, u.l1.xyz);
    }
    var shade = open * (1.0 - SHADOW_DARK * dark);
    var on_thread = shade;
    if (material >= THREAD) {
        // The round sides of a raised area get less light.
        let s = vec2f(
            mean_at(pos + vec2f(1.0, 0.0)).y - mean_at(pos - vec2f(1.0, 0.0)).y,
            mean_at(pos + vec2f(0.0, 1.0)).y - mean_at(pos - vec2f(0.0, 1.0)).y,
        ) / d;
        let up = 1.0 / sqrt(dot(s, s) + 1.0);
        on_thread *= max(1.0 - ROOM_DARK * (1.0 - up), ROOM_MIN);
    }
    // The slope of the fabric (padding, batting).
    if ((u.loft_ppm > 0.0 || u.base_ppm > 0.0) && material == 0 && cover == 0.0 && behind == 0.0) {
        var g = vec4f(z);
        let around = array<vec2i, 4>(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1));
        for (var k = 0; k < 4; k++) {
            let q = p + around[k];
            if (textureLoad(colors, q, 0).a == 0.0 && textureLoad(opens, q, 0).r == 1.0 && behind_at(vec2f(q) + 0.5) == 0.0) {
                g[k] = z_at(q);
            }
        }
        let fn_ = normalize(vec3f(-(g.x - g.y) / d, -(g.z - g.w) / d, 1.0));
        let flat = FLAT_AMBIENT + FLAT_DIFFUSE * sum_of_lights(vec3f(0.0, 0.0, 1.0));
        shade *= min((FLAT_AMBIENT + FLAT_DIFFUSE * sum_of_lights(fn_)) / flat, 1.0);
    }
    if (u.lace > 0.0) {
        shade = 1.0;
    }
    let k = clamp(u.strength, 0.0, 1.0);
    var out: Lit;
    out.ground = vec4f((1.0 + (shade - 1.0) * k) * (1.0 - cover), behind, 0.0, 1.0);
    out.thread = vec4f(0.0, 0.0, 0.0, cover);
    if (cover <= 0.0) {
        return out;
    }
    let x = textureLoad(aux, p, 0);
    let ply = x.z * 2.0 - 1.0;
    var diffuse = FLAT_AMBIENT + FLAT_DIFFUSE * sum_of_lights(n);
    if (material >= THREAD) {
        diffuse = AMBIENT * (1.0 + n.z) * 0.5 + DIFFUSE * sum_of_lights(n);
    }
    let factor = 1.0 + (min(diffuse * on_thread, 2.0) * (1.0 + PLY_LIGHT * ply) - 1.0) * k;
    let color = lin(c4.rgb);
    var c = color * factor;
    let h0 = half_of(u.l0.xyz);
    let h1 = half_of(u.l1.xyz);
    if (material == STONE) {
        // Glass: a sharp highlight on each facet that faces the light, and
        // the light that the foil at its back sends through it.
        let back = normalize(vec3f(-n.xy * FOIL, n.z));
        let s0 = pow(max(dot(n, h0), 0.0), STONE_SHARP) + FOIL_SHINE * pow(max(dot(back, h0), 0.0), STONE_SHARP);
        let s1 = pow(max(dot(n, h1), 0.0), STONE_SHARP) + FOIL_SHINE * pow(max(dot(back, h1), 0.0), STONE_SHARP);
        let lit = 1.0 + (open * (1.0 - SHADOW_DARK * dark) - 1.0) * k;
        let shine = STONE_SHINE * (u.l0.w * s0 + u.l1.w * s1) * lit * k;
        c = color * (STONE_DIFFUSE * lit + (1.0 - STONE_DIFFUSE) * factor) + shine;
    }
    if (material >= THREAD) {
        let kind = u.kinds[material - THREAD];
        let a = x.xy * 2.0 - 1.0;
        let one = min(length(a), 1.0);
        let angle = atan2(a.y, a.x) * 0.5 + TWIST;
        let hl = u.l0.w * (one * lobe(angle, u.l0.xyz, kind.y) + (1.0 - one) * kind.z)
            + u.l1.w * (one * lobe(angle, u.l1.xyz, kind.y) + (1.0 - one) * kind.w);
        let gloss = min(
            u.l0.w * pow(max(dot(n, h0), 0.0), GLOSS_SHARP) + u.l1.w * pow(max(dot(n, h1), 0.0), GLOSS_SHARP),
            1.0,
        ) * on_thread;
        var shine = kind.x * GLOSS_GAIN * hl * gloss * (0.6 + 0.4 * ply) * k;
        var tint = vec3f(1.0);
        if (material == METALLIC) {
            let detail = clamp((u.ppm - GLINT_FROM_PX) / GLINT_FROM_PX, 0.0, 1.0);
            let crest = GLINT_MEAN + (pow(max(ply, 0.0), GLINT_POWER) - GLINT_MEAN) * detail;
            let glint = u.l0.w * lobe(angle, u.l0.xyz, GLINT_SHARP) + u.l1.w * lobe(angle, u.l1.xyz, GLINT_SHARP);
            shine += GLINT * one * crest * glint * gloss * k;
            tint = 0.5 + 0.5 * color;
        }
        c += shine * tint;
    }
    if (u.lights_off > 0.0) {
        c *= LIGHTS_OFF;
        if (material == GLOW) {
            c += GLOW_LIGHT * color / max(max(color.r, max(color.g, color.b)), 1e-6);
        }
    }
    out.thread = vec4f(c * cover, cover);
    return out;
}

// ------------------------------------------------- the pixels of the picture

@group(1) @binding(15) var lit_thread: texture_2d<f32>;
@group(1) @binding(16) var lit_ground: texture_2d<f32>;

struct Smaller {
    @location(0) thread: vec4f,
    @location(1) ground: vec4f,
    @location(2) height: vec4f,
}

fn first_pixel(pos: vec2f) -> vec2i {
    return vec2i((floor(pos) - u.place) * u.ss + u.apron);
}

@fragment
fn smaller_fs(@builtin(position) pos: vec4f) -> Smaller {
    let o = first_pixel(pos.xy);
    let n = i32(u.ss);
    var out = Smaller(vec4f(0.0), vec4f(0.0), vec4f(0.0));
    for (var y = 0; y < n; y++) {
        for (var x = 0; x < n; x++) {
            let p = o + vec2i(x, y);
            out.thread += textureLoad(lit_thread, p, 0);
            out.ground += textureLoad(lit_ground, p, 0);
            out.height += vec4f(textureLoad(heights, p, 0).r);
        }
    }
    let f = 1.0 / f32(n * n);
    out.thread *= f;
    out.ground *= f;
    out.height *= f;
    return out;
}

// The picture to put over the fabric (`sheen::overlay`): the colors of the
// screen with the alpha multiplied in.
@fragment
fn overlay_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = vec2i(pos.xy);
    let t = textureLoad(lit_thread, p, 0);
    let g = textureLoad(lit_ground, p, 0);
    let open = max(1.0 - t.a, 0.0);
    let light = clamp(g.x / max(open, 1e-4), 0.0, 1.0);
    let keep = open * (1.0 - g.y) * pow(light, 1.0 / 2.2);
    let thread = srgb(tone(t.rgb / max(t.a, 1e-4))) * t.a;
    let hole = srgb(vec3f(BEHIND_R, BEHIND_G, BEHIND_B) * select(1.0, LIGHTS_OFF, u.lights_off > 0.0));
    return vec4f(thread + hole * open * g.y, 1.0 - keep);
}

// ---------------------------------------------------------------- the tilt

struct Tilt {
    // The middle of the picture, mm from the corner of the relief.
    center: vec2f,
    // The size of the picture, pixels.
    size: vec2f,
    turn: vec2f,
    tilt: vec2f,
    // Pixels for each mm, the heights are this many times larger, the
    // highest and the lowest point, mm.
    scale: f32,
    lift: f32,
    top: f32,
    low: f32,
    relief_ppm: f32,
    // Rays for each pixel: 1 or 4.
    rays: f32,
    // The light of the fabric: its corner in the repeat, and its span, mm.
    fabric_at: vec2f,
    fabric_span: vec2f,
    has_fabric: f32,
    lights_off: f32,
    // The direction of the light on the design (cosine and sine), for the
    // light of the fabric, and the zoom level of the picture of the fabric.
    azimuth: vec4f,
    back: vec4f,
}

@group(0) @binding(2) var<uniform> v: Tilt;
@group(1) @binding(17) var relief: texture_2d<f32>;
// The light of the fabric in all directions of the light: the mean, and the
// parts of the cosine and of the sine of the direction, for each channel.
@group(1) @binding(18) var fabric_mean: texture_2d<f32>;
@group(1) @binding(19) var fabric_cos: texture_2d<f32>;
@group(1) @binding(20) var fabric_sin: texture_2d<f32>;

fn ray(px: vec2f) -> vec3f {
    let q = (px - v.size * 0.5) / v.scale;
    let n = vec2f(textureDimensions(relief));
    let mm = n / v.relief_ppm;
    let lift = v.lift * v.tilt.x / v.tilt.y;
    // The place of the ray on the design at the height `z`.
    let across = v.center + q.x * v.turn;
    let up = vec2f(-v.turn.y, v.turn.x);
    let y0 = q.y / v.tilt.y;
    let span = (v.top - v.low) * lift * v.relief_ppm;
    let steps = i32(clamp(ceil(span), 1.0, 768.0));
    var z = v.top;
    var before = v.top;
    var hit = false;
    var inside = false;
    let back = lin(v.back.rgb);
    let dz = (v.top - v.low) / f32(steps);
    for (var k = 0; k <= steps; k++) {
        z = v.top - dz * f32(k);
        let uv = (across + up * (y0 + z * lift)) / mm;
        if (all(uv >= vec2f(0.0)) && all(uv < vec2f(1.0))) {
            if (textureSampleLevel(relief, smooth_sampler, uv, 0.0).r >= z - 1e-4) {
                // A ray that comes in under the edge of the fabric: the fabric
                // is thin, so it has no side.
                if (!inside && z < -0.01) {
                    return back;
                }
                hit = true;
                break;
            }
            inside = true;
        }
        before = z;
    }
    if (!hit) {
        z = v.low;
    } else {
        var hi = before;
        for (var k = 0; k < 4; k++) {
            let mid = (hi + z) * 0.5;
            let uv = (across + up * (y0 + mid * lift)) / mm;
            if (textureSampleLevel(relief, smooth_sampler, uv, 0.0).r >= mid) {
                z = mid;
            } else {
                hi = mid;
            }
        }
    }
    let at = across + up * (y0 + z * lift);
    var uv = at / mm;
    if (any(uv < vec2f(0.0)) || any(uv >= vec2f(1.0))) {
        return back;
    }
    // The front of a high part (the rows under its top) is darker, and it has
    // the color of the high part, not of what is in front of it.
    let high = textureSampleLevel(relief, smooth_sampler, uv, 0.0).r;
    let front = clamp((high - z) * v.lift * v.tilt.x * v.scale - 0.5, 0.0, 1.0);
    var t = textureSampleLevel(lit_thread, smooth_sampler, uv, 0.0);
    var g = textureSampleLevel(lit_ground, smooth_sampler, uv, 0.0);
    if (front > 0.0) {
        for (var k = 1; k <= 3; k++) {
            uv = clamp((at - up * front * f32(k) / v.relief_ppm) / mm, vec2f(0.0), vec2f(1.0));
            let more = textureSampleLevel(lit_thread, smooth_sampler, uv, 0.0);
            if (more.a > t.a + 0.02) {
                t = more;
                g = textureSampleLevel(lit_ground, smooth_sampler, uv, 0.0);
            }
        }
    }
    let open = max(1.0 - t.a, 0.0);
    var under = back;
    if (v.has_fabric > 0.0) {
        let f = (at + v.fabric_at) / v.fabric_span;
        under = textureSampleLevel(fabric_mean, repeat_sampler, f, v.azimuth.z).rgb
            + textureSampleLevel(fabric_cos, repeat_sampler, f, v.azimuth.z).rgb * v.azimuth.x
            + textureSampleLevel(fabric_sin, repeat_sampler, f, v.azimuth.z).rgb * v.azimuth.y;
        under = max(under, vec3f(0.0)) * g.x / max(open, 1e-4);
    }
    let hole = vec3f(BEHIND_R, BEHIND_G, BEHIND_B) * select(1.0, LIGHTS_OFF, v.lights_off > 0.0);
    return tone(t.rgb + hole * open * g.y + under * open * (1.0 - g.y)) * (1.0 - (1.0 - lin1(FACE)) * front);
}

@fragment
fn tilt_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    if (v.rays < 2.0) {
        return vec4f(srgb(ray(pos.xy)), 1.0);
    }
    let c = ray(pos.xy + vec2f(-0.125, -0.375)) + ray(pos.xy + vec2f(0.375, -0.125))
        + ray(pos.xy + vec2f(0.125, 0.375)) + ray(pos.xy + vec2f(-0.375, 0.125));
    return vec4f(srgb(c * 0.25), 1.0);
}
