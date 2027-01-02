// Default linear lighting for a textured model. n and view are unit world vectors.
fn model_light(v: VOut, n: vec3<f32>, view: vec3<f32>, albedo: vec3<f32>,
               ao: f32, rough: f32, metal: f32) -> vec3<f32> {
    let l = u.sun_dir.xyz;
    let ndl = max(dot(n, l), 0.0);
    let h = normalize(l + view);
    let ndh = max(dot(n, h), 0.0);
    let a = rough * rough;
    let power = clamp(2.0 / max(a * a, 1e-4) - 2.0, 1.0, 2048.0);
    let f0 = mix(vec3<f32>(0.04), albedo, metal);
    let spec = f0 * ((power + 8.0) / 8.0) * pow(ndh, power) * ndl;
    let diffuse = albedo * (1.0 - metal);
    let sky = mix(u.ground.rgb, u.sky.rgb, n.z * 0.5 + 0.5);
    let r = reflect(-view, n);
    let sky_seen = mix(u.ground.rgb, u.sky.rgb, r.z * 0.5 + 0.5);
    return u.sun.rgb*blast_light(v,n,view,vec2<f32>(320.,240.),false) + diffuse * (u.sun.rgb * ndl + sky * ao) + u.sun.rgb * spec
        + f0 * sky_seen * ao * (1.0 - 0.5 * rough);
}
