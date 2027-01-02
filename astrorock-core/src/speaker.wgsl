// Least squares fit to the mouth corners and keel tip over all 30 frames.
// The cabinet rocks once per cycle, while the four horns pulse four times.
fn speaker_pose(p: vec3<f32>, piece: u32, f: f32) -> vec3<f32> {
    let a = f*0.20943951;
    let roll = 0.0711 + 0.054*cos(a) + 0.0345*sin(a);
    let pitch = -0.9877 - 0.0269*cos(a) + 0.0333*sin(a);
    let yaw = -0.6714 - 0.032*cos(a) - 0.0182*sin(a);
    var q = p;
    if (piece==5u) {
        q = rz(p,2.0*a);
    } else if ((piece>=1u && piece<=13u) || piece>=21u) {
        var horn=(piece-1u)%5u;
        if(piece>=25u){horn=piece-25u;}
        if(piece>=10u && piece<=13u){horn=piece-10u;}
        let direction=rz(vec3<f32>(1.0,0.0,0.0),1.57079633*f32(horn));
        let extension = 0.73 - 0.22*cos(a) + 0.15*sin(a) - 0.64*cos(4.0*a);
        q += direction * extension;
    }
    return rz(rx(rz(q,yaw),pitch),roll);
}

fn speaker_project(p: vec3<f32>,f: f32) -> vec3<f32> {
    let a=f*0.20943951;
    let scale=1.0016+0.00393*cos(a)-0.00287*sin(a)-0.00148*cos(4.0*a);
    let origin=vec3<f32>(-0.506-0.4*cos(a),-2.635+0.284*cos(a)-0.052*sin(a),0.0);
    return p*scale/(1.0-p.z/197.16)+origin;
}

fn speaker_light(v: VOut,n: vec3<f32>,r: vec3<f32>,ndl: f32,spec: f32,part: u32) -> vec3<f32>{
    let pulse = sin(v.color.g*0.418879);
    let p=v.local;
    let metal = vec3<f32>(0.98,0.98,1.0);
    if (part==5u) {
        let tile=pow(abs(cos(5.3*r.z+2.9*r.x)),4.0);
        return metal*(0.15+0.93*tile+0.27*ndl+0.42*spec);
    }
    if(part>=21u && part<=24u){
        return vec3<f32>(0.018,0.42+0.48*pulse*pulse,0.048);
    }
    if(part==20u){return vec3<f32>(0.52,0.087,0.47)*(0.52+ndl);}
    if(part==19u){return metal*(0.15+0.58*ndl+spec);}
    if(part==18u){return metal*(0.052+0.14*ndl+0.92*pow(max(0.0,n.x*0.56+n.z*0.83),6.0)+0.13*pow(abs(r.y),8.0));}
    if(part==17u){
        let stripe=pow(abs(cos(6.8*r.x-0.055*p.z)),6.0);
        return metal*(0.1+stripe*1.14+spec);
    }
    if(part==16u){return metal*(0.051+0.05*ndl+spec*0.5);}
    if(part==15u){
        let light=exp(-0.011*dot(p.xy-vec2<f32>(-6.0,-8.0),p.xy-vec2<f32>(-6.0,-8.0)));
        return vec3<f32>(0.009,0.009,0.016)+light*vec3<f32>(0.56,0.31,0.69);
    }
    if(part==14u){
        let sheen=pow(abs(sin(3.0*r.z+3.4*r.x+1.42)),9.0);
        return metal*(0.036+0.21*ndl+spec+0.09*pow(abs(cos(7.0*r.x)),5.0)+0.81*sheen*smoothstep(0.08,0.68,n.z));
    }
    if(part>=10u && part<=13u){
        let ambient=select(0.017,0.12,part==13u);
        return metal*(ambient+0.11*ndl+0.58*spec);
    }
    // The phase plug shades the floor of the bell toward the throat.
    let depth=31.45-max(abs(p.x),abs(p.y));
    let shadow=smoothstep(2.6,5.8,depth)*(1.0-smoothstep(1.9,4.5,abs(p.x-4.0)));
    let exposure=(1.0-shadow)*(1.0-smoothstep(4.5,9.5,depth));
    if(part>=6u && part<=9u){
        if(part==6u){return vec3<f32>(0.001,0.10,0.21);}
        let floor_light=smoothstep(0.18,0.58,n.z)*exposure;
        return mix(vec3<f32>(0.001,0.17,0.39),vec3<f32>(0.016,0.58,1.0),floor_light);
    }
    if(part>=25u){
        if(part==25u){return vec3<f32>(0.002,0.002,0.003);}
        return metal*(0.003+0.18*exposure*smoothstep(0.19,0.54,n.z));
    }
    let cap = smoothstep(0.05,0.57,n.z);
    let bright = select(select(0.068,0.135,part==3u),0.52,part==2u);
    let lip=step(31.47,max(abs(p.x),abs(p.y)));
    let key=select(0.0,0.118,part==4u);
    let glint=exp(-0.12*pow(abs(depth-5.75),2.0))*exp(-0.045*pow(min(abs(p.x),abs(p.y)),2.0));
    return metal*(0.052+0.05*ndl+0.18*spec+cap*bright+key*lip+0.38*glint*select(0.02,1.0,part==1u || part==2u)+0.07*lip*pow(abs(cos(0.4*p.x+0.7*p.z)),6.0));
}
