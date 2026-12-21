// THROWAWAY PROTOTYPE — WGSL blend-mode per-key RGB glow shader for Husky Hailstorm 65% ABNT2.
// Evaluates exact normalized (0..1) 69-key SDFs (including seamless 2-rect union for L-shaped ISO Enter),
// blending LED light directly with `assets/husky-hailstorm.png` so white PBT keycaps and dark-gray
// ABNT2 stock legends stay crisp and legible.

struct Uniforms {
    // Photo fitted rect inside widget UV space: (ox, oy, sw, sh)
    stage_uv: vec4<f32>,
    // (variant_id: 0/1/2, brightness: 0..1, output_is_srgb: 0/1, aspect: w/h)
    params: vec4<f32>,
    // (hovered_key_idx or -1, selected_key_idx or -1, photo_width, photo_height)
    extra: vec4<f32>,
};

struct GpuKey {
    // Normalized photo bounds (x0, y0, x1, y1)
    rect: vec4<f32>,
    // (r, g, b, intensity 0..1) in sRGB 0..1
    color: vec4<f32>,
};

// 68 rectangular keys + 2 seamlessly merged lobes for ISO Enter (indices 68 & 69) = 70 entries
struct KeyBuffer {
    keys: array<GpuKey, 70>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<uniform> key_buf: KeyBuffer;
@group(0) @binding(2) var photo_tex: texture_2d<f32>;
@group(0) @binding(3) var photo_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    // Fullscreen triangle covering [0..1] widget viewport
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0, -3.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(2.0, 0.0),
        vec2<f32>(0.0, 2.0),
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let safe_c = max(c, vec3<f32>(0.0));
    let lo = safe_c / 12.92;
    let hi = pow((safe_c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, safe_c <= vec3<f32>(0.04045));
}

// Signed distance to axis-aligned box in aspect-corrected units (x scaled by photo aspect).
// Negative inside, 0 on border, positive outside.
fn sd_box_aspect(p: vec2<f32>, r: vec4<f32>, aspect: f32) -> f32 {
    let c = vec2<f32>((r.x + r.z) * 0.5, (r.y + r.w) * 0.5);
    let half_ext = vec2<f32>((r.z - r.x) * 0.5, (r.w - r.y) * 0.5);
    let d = (abs(p - c) - half_ext) * vec2<f32>(aspect, 1.0);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let bg_srgb = vec3<f32>(8.0 / 255.0, 8.0 / 255.0, 10.0 / 255.0); // #08080A ag-panel

    // Subtle Stitch radial studio backdrop glow centered behind the keyboard
    let center_d = length((in.uv - vec2<f32>(0.5, 0.54)) * vec2<f32>(1.15, 1.85));
    let studio_aura = smoothstep(0.95, 0.0, center_d) * 0.055;
    var out_rgb = bg_srgb + vec3<f32>(studio_aura);

    // Map widget UV -> normalized photo UV (0..1)
    let puv = (in.uv - u.stage_uv.xy) / u.stage_uv.zw;
    let in_photo = puv.x >= 0.0 && puv.x <= 1.0 && puv.y >= 0.0 && puv.y <= 1.0;

    // Sample textures unconditionally in uniform control flow (WGSL uniformity requirement)
    let clamped_puv = clamp(puv, vec2<f32>(0.0), vec2<f32>(1.0));
    let photo = textureSample(photo_tex, photo_sampler, clamped_puv);
    let shadow_uv = puv - vec2<f32>(0.0, 0.016);
    let in_shadow = shadow_uv.x >= 0.0 && shadow_uv.x <= 1.0 && shadow_uv.y >= 0.0 && shadow_uv.y <= 1.0;
    let shadow_sample = textureSample(photo_tex, photo_sampler, clamp(shadow_uv, vec2<f32>(0.0), vec2<f32>(1.0)));

    if (!in_photo) {
        let final_rgb = select(out_rgb, srgb_to_linear(out_rgb), u.params.z > 0.5);
        return vec4<f32>(final_rgb, 1.0);
    }

    let alpha = photo.a;
    let shadow_a = select(0.0, shadow_sample.a * 0.45, in_shadow);
    out_rgb = mix(out_rgb, vec3<f32>(0.0), shadow_a * (1.0 - alpha));

    if (alpha < 0.004) {
        let final_rgb = select(out_rgb, srgb_to_linear(out_rgb), u.params.z > 0.5);
        return vec4<f32>(final_rgb, 1.0);
    }

    let variant = u32(u.params.x + 0.5);
    let brightness = u.params.y;
    let aspect = u.params.w;

    // Photo luminance in sRGB: white keycap tops ~0.92..0.98, gray legends ~0.55..0.72, dark inter-key crevices ~0.12..0.48
    let lum = dot(photo.rgb, vec3<f32>(0.299, 0.587, 0.114));
    // Restrict RGB glow to the recessed key-well interior so chassis bezel stays clean studio white
    let in_well =
        puv.x > 0.106 && puv.x < 0.938 &&
        puv.y > 0.350 && puv.y < 0.822;

    var key_rgb = photo.rgb;

    if (in_well && brightness > 0.001) {
        var face_color = vec3<f32>(0.0);
        var face_weight = 0.0;
        var halo_color = vec3<f32>(0.0);
        var halo_weight = 0.0;
        var rim_color = vec3<f32>(0.0);
        var rim_weight = 0.0;

        // Evaluate 68 rectangular keys
        for (var i: u32 = 0u; i < 68u; i = i + 1u) {
            let k = key_buf.keys[i];
            let inten = k.color.w;
            if (inten <= 0.001) {
                continue;
            }
            let d = sd_box_aspect(puv, k.rect, aspect);
            // Fast bounding reject
            if (d > 0.048) {
                continue;
            }
            let col = k.color.rgb;
            let inside = 1.0 - smoothstep(-0.0025, 0.0025, d);
            face_color = face_color + col * (inside * inten);
            face_weight = face_weight + inside * inten;

            // Outward crevice underglow halo
            let halo = exp(-max(d, 0.0) * 62.0) * inten;
            halo_color = halo_color + col * halo;
            halo_weight = halo_weight + halo;

            // Keycap skirt perimeter rim (peaks right inside/along beveled edge of keycap)
            let rim = exp(-abs(d + 0.0055) * 140.0) * inten;
            rim_color = rim_color + col * rim;
            rim_weight = rim_weight + rim;
        }

        // Evaluate L-shaped ISO Enter as exact SDF union min(d_top, d_bot) of slots 68 and 69
        {
            let kt = key_buf.keys[68u];
            let kb = key_buf.keys[69u];
            let inten = kt.color.w;
            if (inten > 0.001) {
                let d_top = sd_box_aspect(puv, kt.rect, aspect);
                let d_bot = sd_box_aspect(puv, kb.rect, aspect);
                let d = min(d_top, d_bot);
                if (d <= 0.048) {
                    let col = kt.color.rgb;
                    let inside = 1.0 - smoothstep(-0.0025, 0.0025, d);
                    face_color = face_color + col * (inside * inten);
                    face_weight = face_weight + inside * inten;

                    let halo = exp(-max(d, 0.0) * 62.0) * inten;
                    halo_color = halo_color + col * halo;
                    halo_weight = halo_weight + halo;

                    let rim = exp(-abs(d + 0.0055) * 140.0) * inten;
                    rim_color = rim_color + col * rim;
                    rim_weight = rim_weight + rim;
                }
            }
        }

        // Crevice mask: high in dark recessed plate gaps (lum < 0.72), low on bright keycap tops
        let crevice = smoothstep(0.84, 0.30, lum);

        if (variant == 0u) {
            // VARIANT A — Studio Underglow + Multiply Tint
            // Soft multiply tint keeps dark-gray ABNT2 legends sharp; vivid LED bloom rises from crevices.
            if (face_weight > 0.001) {
                let c = clamp(face_color / max(face_weight, 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
                let w = clamp(face_weight, 0.0, 1.0) * brightness;
                // Multiply tint over PBT keycap face (preserves legend contrast!)
                let mult = key_rgb * mix(vec3<f32>(1.0), mix(vec3<f32>(1.0), c, 0.42), w);
                // Subtle upward ambient bounce on keycap bevels
                let bounce = 1.0 - (1.0 - mult) * (1.0 - c * (0.12 * w));
                key_rgb = bounce;
            }
            if (halo_weight > 0.001) {
                let hc = clamp(halo_color / max(halo_weight, 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
                let hw = clamp(halo_weight, 0.0, 1.35) * brightness;
                // Screen/Additive glow in dark keyplate crevices
                let underglow = hc * (crevice * hw * 0.92);
                key_rgb = 1.0 - (1.0 - key_rgb) * (1.0 - clamp(underglow, vec3<f32>(0.0), vec3<f32>(0.95)));
            }
        } else if (variant == 1u) {
            // VARIANT B — Vivid Skirt Halo + Pure White Keycap
            // Keeps the flat white keycap top almost pure studio white; concentrates neon LED glow in
            // the skirt bevel and recessed plate gaps like real under-cap SMD RGB.
            if (face_weight > 0.001) {
                let c = clamp(face_color / max(face_weight, 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
                let w = clamp(face_weight, 0.0, 1.0) * brightness;
                // Whisper-light 12% multiply tint on flat top so white PBT reads crisp
                key_rgb = key_rgb * mix(vec3<f32>(1.0), mix(vec3<f32>(1.0), c, 0.14), w);
            }
            if (rim_weight > 0.001) {
                let rc = clamp(rim_color / max(rim_weight, 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
                let rw = clamp(rim_weight, 0.0, 1.2) * brightness;
                // Saturated color ring hugging the beveled skirt
                key_rgb = mix(key_rgb, rc, rw * (0.28 + 0.48 * crevice));
            }
            if (halo_weight > 0.001) {
                let hc = clamp(halo_color / max(halo_weight, 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
                let hw = clamp(halo_weight, 0.0, 1.5) * brightness;
                let underglow = hc * (crevice * hw * 1.15);
                key_rgb = 1.0 - (1.0 - key_rgb) * (1.0 - clamp(underglow, vec3<f32>(0.0), vec3<f32>(0.98)));
            }
        } else {
            // VARIANT C — Pudding Full-Key Color Wash (Tactile Map)
            // High-legibility per-key color fill with tight separation (minimal bleed) for fast Per-Key Map editing.
            if (face_weight > 0.001) {
                let c = clamp(face_color / max(face_weight, 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
                let w = clamp(face_weight, 0.0, 1.0) * brightness;
                // Strong Multiply preserves dark legends while clearly tinting the whole keycap
                let mult = key_rgb * mix(vec3<f32>(1.0), mix(vec3<f32>(0.88), c, 0.72), w);
                // Slight self-luminous screen lift so dark/saturated hues don't muddy
                key_rgb = 1.0 - (1.0 - mult) * (1.0 - c * (0.18 * w));
            }
            if (halo_weight > 0.001) {
                let hc = clamp(halo_color / max(halo_weight, 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
                let hw = clamp(halo_weight, 0.0, 1.0) * brightness;
                key_rgb = 1.0 - (1.0 - key_rgb) * (1.0 - clamp(hc * (crevice * hw * 0.45), vec3<f32>(0.0), vec3<f32>(0.85)));
            }
        }
    }

    let composited = mix(out_rgb, clamp(key_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
    let final_rgb = select(composited, srgb_to_linear(composited), u.params.z > 0.5);
    return vec4<f32>(final_rgb, 1.0);
}
