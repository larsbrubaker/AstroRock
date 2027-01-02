// Required by the scene pipeline. Blast geometry uses fs_blast and fs_chip.
fn model_light(v: VOut, n: vec3<f32>, view: vec3<f32>, albedo: vec3<f32>,
               ao: f32, rough: f32, metal: f32) -> vec3<f32> { return albedo; }

fn random_cell(q:vec2<f32>)->f32 {
    var p=fract(q.xyx*vec3<f32>(0.1031,0.1030,0.0973));
    p+=dot(p,p.yzx+33.33);
    return fract((p.x+p.y)*p.z);
}

fn vapor(p:vec2<f32>)->f32{
    let cell=floor(p);
    let f=fract(p);
    let w=f*f*(3.0-2.0*f);
    return mix(mix(random_cell(cell),random_cell(cell+vec2<f32>(1,0)),w.x),
               mix(random_cell(cell+vec2<f32>(0,1)),random_cell(cell+1.0),w.x),w.y);
}

@fragment fn fs_blast(v:VOut)->@location(0) vec4<f32>{
    let p=v.local.xy;
    let t=v.color.r;

    if(v.color.g< -2.5){
        let flash=exp(-dot(p,p)*53.0-35.0*t);
        let glare=exp(-abs(p.y)*100.0-abs(p.x)*4.0-24.0*t);
        let halo=exp(-dot(p,p)*7.0-12.0*t);
        let r=length(p);
        let front=35.0*(r-0.13-2.6*t);
        let ripple=exp(-front*front-13.*t)*0.17;
        let color=vec3<f32>(1.,0.71,0.42)*flash*1.8+vec3<f32>(1.,0.33,0.055)*halo*0.26
          +vec3<f32>(0.66,0.8,1.)*(glare+0.48*ripple);
        return vec4<f32>(color*v.color.b,0.);
    }
    if(v.color.g<0.0){
        let a=t;
        let heat=(1.0-a)*smoothstep(0.0,0.06,a);
        let d=dot(p,p);
        let spark=(exp(-d*9.0)*2.15+0.16*exp(-d*3.0))*heat*sqrt(heat);
        let tint=select(vec3<f32>(1.0,0.08+heat*0.44,heat*heat*0.12),vec3<f32>(1.5,1.06,0.47),v.color.g< -1.5);
        return vec4<f32>(v.color.b*spark*tint,0.0);
    }
    // Three 48-frame simulations occupy four rows each. Never blend into the next one.
    let start=48.0*round(v.color.g);
    let time=min(t*47.0,47.0);
    let tile=start+floor(time);
    let next=min(tile+1.0,start+47.0);
    let uv=0.5+vec2<f32>(p.x,-p.y)*0.494;
    let cell=vec2<f32>(12.,12.);
    let a=(vec2<f32>(tile%12.,floor(tile/12.))+uv)/cell;
    let b=(vec2<f32>(next%12.,floor(next/12.))+uv)/cell;
    let gas=mix(textureSampleLevel(base_tex,samp,a,0.).rgb,textureSampleLevel(base_tex,samp,b,0.).rgb,fract(time));
    return vec4<f32>(v.color.b*gas*vec3<f32>(1.,0.86,0.76),0.);
}

@fragment fn fs_chip(v:VOut)->@location(0) vec4<f32>{
    let age=v.color.x;
    let n=normalize(v.normal);
    if(n.y>0.){discard;}
    let key=normalize(vec3<f32>(-v.color.y,-0.24,-v.color.z));
    let heat=exp(-4.3*age);
    let shade=max(0.,dot(n,key));
    let glint=pow(max(0.,dot(n,normalize(key+vec3<f32>(0.,-1.,0.)))),15.);
    let grain=0.67+0.43*vapor(v.local.xy*9.+v.local.z);
    let color=(vec3<f32>(0.23,0.21,0.19)*(0.24+0.63*max(0.,dot(n,vec3<f32>(-0.5,-0.58,0.63))))
        +heat*vec3<f32>(1.,0.31,0.045)*(0.25+1.8*shade)+heat*vec3<f32>(1.7,1.2,0.6)*glint)*grain;
    return vec4<f32>(v.color.a*color*smoothstep(0.,0.06,age)*(1.-smoothstep(0.53,1.,age)),0.);
}
