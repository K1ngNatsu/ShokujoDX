// The moving tilt view on the graphics card (P35 Milestone 2, ADR 0371).
//
// This is the text of two functions of the engine for the card:
// `sheen::light` (light_fs: the light on a surface) and `tilt::project`
// (tilt_fs: the picture from an angle). The surface is the surface of the
// engine, pixel by pixel. `tilt_card/draw.rs` puts the numbers of the engine
// (`emb_render::tilt::card_constants`) before this text. After a change of
// one of the two functions, change it here too: the test
// `the_card_makes_the_picture_of_the_processor` compares them.
//
// Only what WebGL2 has: no compute, no storage buffer, no depth texture.

struct Light {
    // The direction of each light and its part.
    l0: vec4f,
    l1: vec4f,
    // The strength; 1: shadows, the lights are off, the light of the surface.
    how: vec4f,
    // The pixels for each mm, the highest point, 1: a fabric, 1: a picture of
    // a cloth.
    surface: vec4f,
    // The span of the light of the fabric, mm, and the place of the first
    // pixel in it.
    fabric: vec4f,
    // The direction of the light (cosine, sine), the zoom level of the light
    // of the fabric.
    turn: vec4f,
    // The two colors of the fabric and what is behind a hole (linear light).
    color: vec4f,
    mix: vec4f,
    behind: vec4f,
    // For each kind of thread: the strength and the sharpness of its
    // highlight, its mean highlight in each light.
    kinds: array<vec4f, 6>,
}

@group(0) @binding(0) var<uniform> u: Light;
// The color and the material.
@group(0) @binding(1) var colors: texture_2d<f32>;
// The normal and the plies.
@group(0) @binding(2) var normals: texture_2d<f32>;
// The axis (two bytes, 128 is 0), the diffuse light, the gloss.
@group(0) @binding(3) var sheens: texture_2d<f32>;
// The cover, the gaps, the holes, the shadow.
@group(0) @binding(4) var covers: texture_2d<f32>;
@group(0) @binding(5) var shades: texture_2d<f32>;
@group(0) @binding(6) var heights: texture_2d<f32>;
// The light of the fabric for the first and the second color: the mean, and
// the parts of the cosine, of the sine and of the cosine of two times the
// direction of the light.
@group(0) @binding(7) var fabric_a: texture_2d<f32>;
@group(0) @binding(8) var fabric_b: texture_2d<f32>;
@group(0) @binding(9) var cloth: texture_2d<f32>;
@group(0) @binding(10) var repeat_sampler: sampler;

@vertex
fn full_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4f(x, y, 0.0, 1.0);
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

// `sheen::tone`.
fn tone(c: vec3f) -> vec3f {
    let y = dot(c, vec3f(0.2126, 0.7152, 0.0722));
    var s = 1.0;
    if (y > KNEE) {
        let room = max(1.0 - KNEE, 1e-6);
        s = (KNEE + (1.0 - KNEE) * (1.0 - exp(-(y - KNEE) / room))) / y;
    }
    return clamp(c * s, vec3f(0.0), vec3f(1.0));
}

fn height_at(p: vec2i) -> f32 {
    return textureLoad(heights, p, 0).r;
}

// `surface::shadow_at`.
fn shadow(p: vec2i, z0: f32, v: vec3f) -> f32 {
    let flat = length(v.xy);
    if (flat < 1e-6 || u.how.x <= 0.0) {
        return 0.0;
    }
    let ppm = u.surface.x;
    let step = v.xy / flat;
    let rise = v.z / flat / ppm;
    let size = vec2f(textureDimensions(heights));
    let steps = i32(ceil(max(min((u.surface.y - z0) / rise, SHADOW_MAX_MM * ppm), 0.0)));
    var dark = 0.0;
    for (var k = 1; k <= steps; k++) {
        let q = vec2f(p) + 0.5 + step * f32(k);
        if (any(q < vec2f(0.0)) || any(q >= size)) {
            break;
        }
        dark = max(dark, (height_at(vec2i(q)) - (z0 + rise * f32(k))) / SHADOW_SOFT_MM);
        if (dark >= 1.0) {
            break;
        }
    }
    return clamp(dark, 0.0, 1.0);
}

// The highlight of a fiber (`sheen::lobe`).
fn lobe(angle: f32, l: vec3f, sharp: f32) -> f32 {
    let t = cos(angle) * l.x + sin(angle) * l.y;
    return pow(max(1.0 - t * t, 0.0), sharp * 0.5);
}

fn half_of(l: vec3f) -> vec3f {
    return normalize(l + vec3f(0.0, 0.0, 1.0));
}

fn lights(n: vec3f) -> f32 {
    return u.l0.w * max(dot(n, u.l0.xyz), 0.0) + u.l1.w * max(dot(n, u.l1.xyz), 0.0);
}

// `fabric::Shade::color` at the middle of the pixel `p`.
fn fabric_at(p: vec2i) -> vec3f {
    let at = ((vec2f(p) + 0.5) / u.surface.x + u.fabric.zw) / u.fabric.xy;
    let a = textureSampleLevel(fabric_a, repeat_sampler, at, u.turn.z);
    let b = textureSampleLevel(fabric_b, repeat_sampler, at, u.turn.z);
    let two = u.turn.x * u.turn.x - u.turn.y * u.turn.y;
    let f = max(a.xy + a.zw * u.turn.x + b.xy * u.turn.y + b.zw * two, vec2f(0.0));
    if (u.surface.w > 0.0) {
        return lin(textureLoad(cloth, p, 0).rgb) * (f.x + f.y);
    }
    return u.color.rgb * f.x + u.mix.rgb * f.y;
}

// `sheen::light`: the colors of the screen of the pixel, and its alpha.
@fragment
fn light_fs(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let p = vec2i(position.xy);
    let covered = textureLoad(covers, p, 0);
    let cover = covered.x;
    let open = covered.y;
    let k = u.how.x;
    let same = u.how.w > 0.0;
    var dark = 0.0;
    if (k > 0.0 && u.how.y > 0.0) {
        if (same) {
            dark = covered.w;
        } else {
            let z = height_at(p);
            dark = u.l0.w * shadow(p, z, u.l0.xyz);
            if (u.l1.w > 0.0) {
                dark += u.l1.w * shadow(p, z, u.l1.xyz);
            }
        }
    }
    let shaded = open * (1.0 - SHADOW_DARK * dark);
    let shade = 1.0 + (shaded - 1.0) * k;
    var under = shade;
    if (same) {
        under = 1.0 + (textureLoad(shades, p, 0).r - 1.0) * k;
    }
    var c = vec3f(0.0);
    if (cover > 0.0) {
        c = thread(p, k, same, shaded, shade);
    }
    if (u.surface.z > 0.0) {
        let bare = 1.0 - cover;
        c = c * cover + u.behind.rgb * bare * covered.z + fabric_at(p) * under * bare * (1.0 - covered.z);
        return vec4f(srgb(tone(c)), 1.0);
    }
    return vec4f(srgb(tone(c)), cover);
}

// The light of what covers a pixel (`sheen::Lit::at`).
fn thread(p: vec2i, k: f32, same: bool, shaded: f32, shade: f32) -> vec3f {
    let c4 = textureLoad(colors, p, 0);
    let material = i32(round(c4.a * 255.0));
    let base = lin(c4.rgb);
    let n4 = textureLoad(normals, p, 0);
    let n = n4.xyz;
    let ply = n4.w;
    let s4 = textureLoad(sheens, p, 0);
    var diffuse = s4.z * 2.0;
    if (!same) {
        if (material >= THREAD) {
            diffuse = AMBIENT * (1.0 + n.z) * 0.5 + DIFFUSE * lights(n);
        } else {
            diffuse = FLAT_AMBIENT + FLAT_DIFFUSE * lights(n);
        }
        diffuse *= shaded;
    }
    let factor = 1.0 + (diffuse * (1.0 + PLY_LIGHT * ply) - 1.0) * k;
    var c = base * factor;
    let h0 = half_of(u.l0.xyz);
    let h1 = half_of(u.l1.xyz);
    if (material == STONE) {
        let back = vec3f(-n.xy * FOIL, n.z);
        let len = max(length(back), 1e-9);
        let s0 = pow(max(dot(n, h0), 0.0), STONE_SHARP) + FOIL_SHINE * pow(max(dot(back, h0) / len, 0.0), STONE_SHARP);
        let s1 = pow(max(dot(n, h1), 0.0), STONE_SHARP) + FOIL_SHINE * pow(max(dot(back, h1) / len, 0.0), STONE_SHARP);
        let shine = STONE_SHINE * (u.l0.w * s0 + u.l1.w * s1) * shade * k;
        c = base * (STONE_DIFFUSE * shade + (1.0 - STONE_DIFFUSE) * factor) + shine;
    }
    if (material >= THREAD) {
        let kind = u.kinds[material - THREAD];
        let a = (round(s4.xy * 255.0) - 128.0) / 127.0;
        let one = min(length(a), 1.0);
        var angle = TWIST;
        if (one > 0.0) {
            angle += atan2(a.y, a.x) * 0.5;
        }
        let hl = u.l0.w * (one * lobe(angle, u.l0.xyz, kind.y) + (1.0 - one) * kind.z)
            + u.l1.w * (one * lobe(angle, u.l1.xyz, kind.y) + (1.0 - one) * kind.w);
        var gloss = s4.w;
        if (!same) {
            let len = length(n);
            gloss = 0.0;
            if (len > 1e-9) {
                gloss = min(
                    u.l0.w * pow(max(dot(n, h0) / len, 0.0), GLOSS_SHARP)
                        + u.l1.w * pow(max(dot(n, h1) / len, 0.0), GLOSS_SHARP),
                    1.0,
                ) * shaded;
            }
        }
        var shine = kind.x * GLOSS_GAIN * hl * gloss * (0.6 + 0.4 * ply) * k;
        var tint = vec3f(1.0);
        if (material == METALLIC) {
            let detail = clamp((u.surface.x - GLINT_FROM_PX) / GLINT_FROM_PX, 0.0, 1.0);
            let crest = GLINT_MEAN + (pow(max(ply, 0.0), GLINT_POWER) - GLINT_MEAN) * detail;
            let glint = u.l0.w * lobe(angle, u.l0.xyz, GLINT_SHARP) + u.l1.w * lobe(angle, u.l1.xyz, GLINT_SHARP);
            shine += GLINT * one * crest * glint * gloss * k;
            tint = 0.5 + 0.5 * base;
        }
        c += shine * tint;
    }
    if (u.how.z > 0.0) {
        c *= LIGHTS_OFF;
        if (material == GLOW) {
            c += GLOW_LIGHT * base / max(max(base.r, max(base.g, base.b)), 1e-6);
        }
    }
    return c;
}

// ------------------------------------------------------- the picture

struct Tilt {
    // The middle of the picture from the corner of the relief, mm, and the
    // size of the picture, pixels.
    place: vec4f,
    // The cosine and the sine of the turn, the cosine of the tilt, the
    // heights are this many times larger (with the sine of the tilt).
    turn: vec4f,
    // The pixels of the picture and of the relief for each mm, the highest
    // point, mm, and the rays for each pixel (1 or 4).
    scale: vec4f,
    // The size of the relief, mm.
    size: vec4f,
    back: vec4f,
}

@group(0) @binding(0) var<uniform> v: Tilt;
@group(0) @binding(1) var relief: texture_2d<f32>;
@group(0) @binding(2) var tops: texture_2d<f32>;

// `tilt::column` for one place of the picture: the first pixel of the
// relief, from the front to the back, whose top is at this row or over it.
fn ray(px: vec2f) -> vec3f {
    let s = v.scale.x;
    let ppm = v.scale.y;
    let ct = v.turn.x;
    let st = v.turn.y;
    let cv = v.turn.z;
    let lift = v.turn.w;
    let q = (px - v.place.zw * 0.5) / s;
    // The front end of the relief on this line.
    let a = -v.place.xy;
    let b = a + v.size.xy;
    let front = max(
        max(-a.x * st + a.y * ct, -b.x * st + a.y * ct),
        max(-b.x * st + b.y * ct, -a.x * st + b.y * ct),
    );
    // The places of the steps are those of the processor.
    let top = v.scale.z * lift;
    let hi = min(front, (v.place.w * 0.5 + top * s) / (s * cv) + 1.0 / s);
    let step = min(1.0 / (s * cv), 1.0 / ppm);
    // A point at `yr` is in this row if its height is at least `yr * cv -
    // q.y`, and if the fabric under it is not over the row.
    let near = (q.y + top) / cv;
    let far = (q.y - 1.0 / s) / cv;
    let k0 = max(floor((hi - near) / step), 0.0);
    let n = i32(ceil((hi - k0 * step - far) / step));
    let size = vec2i(textureDimensions(relief));
    for (var i = 0; i <= n; i++) {
        let yr = hi - step * (k0 + f32(i));
        if (yr <= far) {
            break;
        }
        let at = (v.place.xy + q.x * vec2f(ct, st) + yr * vec2f(-st, ct)) * ppm;
        let p = vec2i(floor(at));
        if (any(p < vec2i(0)) || any(p >= size)) {
            continue;
        }
        let over = q.y - (yr * cv - textureLoad(tops, p, 0).r * lift);
        if (over < 0.0) {
            continue;
        }
        let c = textureLoad(relief, p, 0);
        if (c.a < 0.5) {
            continue;
        }
        // The rows under the first one are the front face.
        let face = select(1.0, FACE, over * s >= 1.0 && px.y >= 1.0);
        // A thread with no fabric under it covers a part of the pixel.
        return mix(v.back.rgb, c.rgb * face, c.a);
    }
    return v.back.rgb;
}

@fragment
fn tilt_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    if (v.scale.w < 2.0) {
        return vec4f(ray(pos.xy), 1.0);
    }
    // The mean of the light, so the picture is as light as the one at rest.
    let c = lin(ray(pos.xy + vec2f(-0.125, -0.375))) + lin(ray(pos.xy + vec2f(0.375, -0.125)))
        + lin(ray(pos.xy + vec2f(0.125, 0.375))) + lin(ray(pos.xy + vec2f(-0.375, 0.125)));
    return vec4f(srgb(c * 0.25), 1.0);
}
