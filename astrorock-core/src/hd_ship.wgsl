// A four-beat pulse. The brightest channel of the bolt palette is 1.
// Move the light forward from the exported muzzle centers with the bolts.
fn shot_power() -> f32 {
    let c = u.model_params.yzw;
    return max(c.r, max(c.g, c.b));
}

fn to_bolt(p: vec3<f32>, side: f32, power: f32) -> vec3<f32> {
    let travel = 36.0 * (1.0 - power);
    return vec3<f32>(side * 4.941, 21.954 + travel, 3.818) - p;
}

fn hull_flash(delta: vec3<f32>, normal: vec3<f32>, reflected: vec3<f32>) -> f32 {
    let d2 = dot(delta, delta);
    let ray = delta * inverseSqrt(max(0.001, d2));
    let wrap = max(0.0, 0.35 + 0.65 * dot(normal, ray));
    let glint = pow(max(0.0, dot(reflected, ray)), 14.0);
    return (0.15 + 0.85 * wrap + 1.8 * glint) * exp(-0.008 * d2);
}

// The red lacquer reflects a broad light above the screen and a smaller
// glint from the sun. The canopy and grille reflect a bright strip of sky.
// All directions are world-space so the reflections sweep over a turning ship.
fn model_light(v: VOut, n: vec3<f32>, view: vec3<f32>, albedo: vec3<f32>,
               ao: f32, rough: f32, metal: f32) -> vec3<f32> {
    let l = u.sun_dir.xyz;
    let ndl = max(dot(n, l), 0.0);
    let sky = mix(u.ground.rgb, u.sky.rgb, n.z * 0.5 + 0.5);
    let coat = 1.0 - smoothstep(0.39, 0.62, rough);
    let key = normalize(vec3<f32>(-0.50, 1.04, 0.42) + view);
    let broad = pow(max(dot(n, key), 0.0), 64.0);
    let glint = pow(max(dot(n, normalize(l + view)), 0.0), 95.0);
    // The long outer fins catch a second, weaker light when seen side-on.
    let fin = smoothstep(2.0, 5.0, abs(v.local.x)) * (1.0 - smoothstep(-2.0, 1.0, v.local.y));
    let fill = normalize(vec3<f32>(0.53, 0.76, 0.57) + view);
    let fill_angle = max(dot(n, fill), 0.0);
    let flash = pow(fill_angle, 32.0) * fin * smoothstep(0.62, 0.98, v.axis_y.x);
    let shine = (0.29 * broad + 0.035 * glint + 0.38 * flash) * smoothstep(0.0, 0.4, ndl);

    // The nose falls into shade as the wings come between it and the sun.
    let nose = smoothstep(6.0, 15.0, v.local.y);
    let facing = dot(v.axis_y, l);
    let direct = ndl * mix(1.0, 0.38 + 0.92 * smoothstep(-0.67, 0.54, facing), nose);
    let body = albedo * (1.0 - metal) * (u.sun.rgb * direct + sky * ao * 0.76);

    let r = reflect(-view, n);
    let strip = smoothstep(0.12, 0.36, r.z) * (1.0 - smoothstep(0.42, 0.72, r.z));
    let side = smoothstep(-0.45, 0.6, dot(r.xy, vec2<f32>(-0.85, 0.53)));
    let env = strip * side + 0.075 * smoothstep(0.0, 0.8, r.z);
    let edge = pow(1.0 - clamp(dot(n, view), 0.0, 1.0), 4.0);
    let polished = smoothstep(0.12, 0.42, metal);
    let mirror = mix(vec3<f32>(0.002 + 0.03 * edge), vec3<f32>(0.88, 0.92, 1.0), polished);
    // Second, high reflection on the curved glass, clear of the rough frame.
    let glass = polished * (1.0 - smoothstep(0.24, 0.35, rough)) * (1.0 - smoothstep(0.52, 0.75, metal));
    let streak = pow(max(dot(r, normalize(vec3<f32>(-0.65, 0.4, 0.7))), 0.0), 9.0);
    // The raised back of the cockpit shades the glass when turning away.
    let exposure = smoothstep(-0.92, 0.62, dot(v.axis_y.xy, vec2<f32>(-0.85, 0.53)));
    let reflection = mix(env, env * (0.49 + 0.54 * exposure) + streak * (0.2 + exposure) + 0.18 * edge, glass);
    let tint = mix(vec3<f32>(1.0), vec3<f32>(0.55, 0.68, 1.0), glass);
    let spec = mirror * reflection * ao;
    let f0 = mix(vec3<f32>(0.04), albedo, metal);
    var lit = body * tint + u.sun.rgb * coat * (shine + spec) + f0 * sky * ao * 0.36;
    if (u.model_params.x >= 0.0) {
        // Sample the same moving band on the hull and the field. Polished
        // surfaces pick up its reflection farther along the reflected ray.
        let wave = shield_wave(v.local);
        let reflected = shield_wave(v.local + vec3<f32>(0.0, dot(r, v.axis_y), r.z) * 4.0);
        let grazing = 1.0 - clamp(dot(n, view), 0.0, 1.0);
        let strength = 0.004 + 0.22 * grazing * grazing + 0.035 * wave
            + (0.016 + 0.29 * polished) * reflected * coat;
        lit += u.sun.rgb * vec3<f32>(0.025, 0.52, 1.0) * strength * ao;
    }
    let power = shot_power();
    if (power > 0.0) {
        let right = cross(v.axis_y, vec3<f32>(0.0, 0.0, 1.0));
        let local_n = vec3<f32>(dot(n, right), dot(n, v.axis_y), n.z);
        let local_r = vec3<f32>(dot(r, right), dot(r, v.axis_y), r.z);
        let energy = hull_flash(to_bolt(v.local, -1.0, power), local_n, local_r)
                   + hull_flash(to_bolt(v.local, 1.0, power), local_n, local_r);
        let color = u.model_params.yzw;
        lit += u.sun.rgb * color * color * (energy * ao * 0.88);
    }
    return lit+u.sun.rgb*blast_light(v,n,view,vec2<f32>(36.),true);
}

// Local origin at the bell lip, aft along -Y. An intense white-cyan
// core gives way to a wider, turbulent blue plume. Integrate the light
// from each half-pixel slice without obscuring the star field.
@fragment fn fs_thrust(v: VOut) -> @location(0) vec4<f32> {
    // A flash instance is aimed forward with its intensity in red only.
    if (v.color.g == 0.0) {
        let d = max(0.0, -v.local.y);
        let r2 = dot(v.local.xz, v.local.xz);
        let core = exp(-1.4 * r2 - 0.23 * d);
        let glow = exp(-0.42 * r2 - 0.54 * d);
        let tint = u.model_params.yzw / max(shot_power(), 0.001);
        let light = mix(tint, vec3<f32>(1.0), 0.46) * core + tint * glow;
        return vec4<f32>(light * v.color.r * (1.0 - smoothstep(7.0, 14.0, d)), 0.0);
    }
    let phase = 6.2831853 * v.color.a;
    let d = -v.local.y;
    let t = max(0.0, d) / (13.2 + 1.5 * sin(phase));
    let drift = vec2<f32>(sin(phase + d * 0.75), cos(phase - d * 0.55));
    let offset = v.local.xz - 0.5 * t * drift;
    let radius = 0.84 + 1.15 * smoothstep(0.0, 0.62, t);
    let r2 = dot(offset, offset) / (radius * radius);
    let pulse = 0.91 + 0.09 * cos(phase - d * 1.9);
    let envelope = smoothstep(-1.4, -0.5, d) * (1.0 - smoothstep(0.12, 1.0, t));
    let hot = exp(-1.95 * r2 - 6.0 * t);
    let jet = exp(-1.3 * r2) * pulse;
    let haze = exp(-0.48 * r2);
    let light = vec3<f32>(1.1, 1.28, 1.3) * hot
              + vec3<f32>(0.01, 0.66, 0.82) * jet
              + vec3<f32>(0.0, 0.10, 0.18) * haze;
    let fade = select(v.color.r, pow(v.color.r, 1.0 / 2.2), u.sun.w > 0.5);
    return vec4<f32>(light * (0.28 * fade * envelope / radius), 0.0);
}

// A wave sweeps from the nose toward the four engines. Its curved front
// reaches the wing tips a little later than the center of the hull.
fn shield_wave(p: vec3<f32>) -> f32 {
    let radial = length(p.xz - vec2<f32>(0.0, 3.3));
    let cycle = (p.y - 0.32 * radial) / 33.0 + u.model_params.x;
    return pow(0.5 + 0.5 * cos(6.2831853 * cycle), 9.0);
}

@fragment fn fs_shield(v: VOut) -> @location(0) vec4<f32> {
    // The far surface is hidden behind the ship. Keep the near surface
    // nearly transparent head-on and concentrate light along the rim.
    let view = normalize(u.eye.xyz - v.world);
    let facing = dot(normalize(v.normal), view);
    let rim = 1.0 - min(abs(facing), 1.0);
    let fade = select(v.color.r, pow(v.color.r, 1.0 / 2.2), u.sun.w > 0.5);
    let contact = v.uv.x;
    let layer = v.uv.y;
    let skin = 1.0 - step(0.1, layer);
    let edge = rim * rim;
    let back = smoothstep(0.0, 0.45, -facing);
    let wave = shield_wave(v.local);
    let t = 6.2831853 * u.model_params.x;
    let p = v.local;

    // Two counter-traveling ripples interfere. The narrower crests branch
    // and flare where they coincide. Soften subpixel filaments at game scale.
    let a = dot(p, vec3<f32>(0.42, 0.67, -0.39)) + 2.0*t + layer;
    let b = dot(p, vec3<f32>(-0.73, 0.26, 0.61)) - 3.0*t - 1.4*layer;
    let ripple = sin(a + 1.7*sin(b)) + 0.76*sin(b + 0.6*sin(2.3*a - 0.6*t));
    let crest = ripple + 0.13*sin(5.0*b + 2.0*sin(3.0*a));
    let width = max(0.085, fwidth(crest));
    let thread = (1.0 - smoothstep(0.0, width, abs(crest))) * (0.085 / width);
    let spark = smoothstep(0.24, 1.0, cos(0.6*a + 0.4*b + 6.0*t));
    let arc = thread * (0.36 + 2.1*spark) * (0.035 + 0.46*edge + 0.12*back);
    let weight = exp(-1.24*layer) * mix(1.0, skin, contact);
    let haze = (0.008 + 0.066*back + 0.065*edge) * (1.0 + 0.5*wave + 0.19*ripple);
    let line = pow(rim, 4.0) * (0.18 + 0.18*wave + 0.074*ripple);
    // Short flares where both ripples crest. Offset the pulses in the
    // outer layers to keep the edge moving even when the ship is still.
    let beat = sin(1.5*a + b + 7.0*t + 2.2*layer);
    let flare = smoothstep(0.63, 1.0, beat) * smoothstep(0.80, 1.65, ripple)
              * (0.05 + 0.56*edge + 0.18*back);
    let lip = contact*contact*(0.19 + 0.08*sin(4.0*t + b));
    var light = vec3<f32>(0.01, 0.45, 1.0) * haze
              + vec3<f32>(0.18, 0.88, 1.0) * (line + lip)
              + vec3<f32>(0.46, 0.94, 1.0) * (arc + flare);
    let power = shot_power();
    if (power > 0.0) {
        let left = to_bolt(p, -1.0, power);
        let right = to_bolt(p, 1.0, power);
        let energy = exp(-0.009 * dot(left, left)) + exp(-0.009 * dot(right, right));
        // Let the local filaments take on the shot color before adding
        // scattered light, so a red bolt does not turn the blue rim white.
        let tint = u.model_params.yzw / power;
        let hit = min(1.0, energy * power);
        light = mix(light, tint * (haze + line + lip + arc + flare), hit);
        light += tint * hit * (0.16 + 0.42*edge + 0.75*contact + 0.6*thread);
    }
    light+=0.32*blast_light(v,normalize(v.normal),view,vec2<f32>(36.),true);
    // Contact locations stay in ship space as the player turns.
    for(var i=4u;i<8u;i++){
        let pulse=u.model_effects[i];
        if(pulse.w<=0.0){break;}
        let distance=length(p-pulse.xyz);
        let front=distance-1.62*pulse.w;
        let energy=1.0-pulse.w/7.01;
        light+=energy*energy*(vec3<f32>(0.28,0.83,1.4)*exp(-front*front*0.88)
            +vec3<f32>(1.8,0.95,0.43)*exp(-0.22*distance*distance));
    }
    return vec4<f32>(light * weight * fade, 0.0);
}
