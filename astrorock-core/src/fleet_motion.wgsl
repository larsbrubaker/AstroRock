// Local units are 1997 pixels. UV.x identifies a moving assembly in Blender.
fn rx(p:vec3<f32>,a:f32)->vec3<f32>{
    return vec3<f32>(p.x,p.y*cos(a)-p.z*sin(a),p.y*sin(a)+p.z*cos(a));
}
fn ry(p:vec3<f32>,a:f32)->vec3<f32>{
    return vec3<f32>(p.x*cos(a)+p.z*sin(a),p.y,p.z*cos(a)-p.x*sin(a));
}
fn rz(p:vec3<f32>,a:f32)->vec3<f32>{
    return vec3<f32>(p.x*cos(a)-p.y*sin(a),p.x*sin(a)+p.y*cos(a),p.z);
}
fn cage(p:vec3<f32>,piece:u32,f:f32,spread:bool)->vec3<f32>{
    if (piece == 0u) {
        var q = rapid_key(u32(f));
        if (spread) { q=spred_key(u32(f)); }
        let r = p+2.0*cross(q.xyz,cross(q.xyz,p)+q.w*p);
        return r/(1.0-r.z/116.0)+vec3<f32>(-0.2,0.2,0.0);
    }
    let j = piece-1u;
    let phase = (f-1.5*f32(j%3u))*0.41887902;
    if (!spread) {
        let a=phase+1.327;
        return p+vec3<f32>(10.35*cos(a)-0.25,8.62*sin(a),-5.1*sin(a));
    }
    // Three trains. The outer two share an X track, one above the other.
    let a=(f-1.22*f32(j%3u))*0.41887902;
    if (j<3u) {
        return p+vec3<f32>(10.8*cos(a-0.17)+0.27,7.1*sin(a+0.31)-0.87-0.62*cos(2.0*a),-6.4*sin(a));
    }
    let side=select(-1.0,1.0,j<6u);
    let x=0.33-8.67*cos(a-0.59)+0.35*sin(2.0*a);
    let y=-1.4+2.0*cos(a)-0.4*sin(a)+side*10.25*abs(sin(a-0.16));
    return p+vec3<f32>(x,y,6.0*side*cos(a));
}

// SpikeBalls::update chooses a roll at 0/20/40/60, in either direction.
// Each quarter turn maps the octants back onto the same closed shell.
fn spike_pose(p:vec3<f32>, piece:u32, f:f32)->vec3<f32>{
    var q=p;
    if(piece==0u){
        // The reactor stays centered while the shell twists.
        q*=1.0+0.19*smoothstep(60.0,69.0,f);
    } else {
        // Blender assigns each shell plate, socket and spike the same
        // octant ID, with X, Y and Z signs in bits 2, 1 and 0 respectively.
        let bits=piece-1u;
        let side=vec3<f32>(f32(bits>>2u),f32((bits>>1u)&1u),f32(bits&1u))*2.0-1.0;
        if(f>=60.0){
            q+=side*4.4*smoothstep(60.0,69.0,f);
        } else {
            let segment=floor(f/20.0);
            let t=min(1.0,(f-segment*20.0)/19.0);
            // Timing and handedness fitted to long spike tips in frames 0–59.
            let angle=1.57079633*t-0.14*sin(6.28318531*t);
            if(segment==0.0){q=rx(p,side.x*angle);}
            else if(segment==1.0){q=ry(p,-side.y*angle);}
            else {q=rz(p,side.z*angle);}
        }
    }
    return vec3<f32>(0.707107*(q.y-q.z)-0.24,0.408248*(2.0*q.x-q.y-q.z)+0.37,-0.57735*(q.x+q.y+q.z));
}

// Two satellites share an orbit. The third sweeps across it in reverse.
fn orbit_key(index:u32,id:u32)->vec3<f32>{
    let i=index%8u;
    if (id==2u){
        var cross_orbit=array<vec3<f32>,8>(
            vec3<f32>(10,1,-11),vec3<f32>(3,-1,-15),vec3<f32>(-5,-2,-14),vec3<f32>(-15,-4,-4),
            vec3<f32>(-15,-1,3),vec3<f32>(0,4,14),vec3<f32>(14,7,6),vec3<f32>(12,3,-8));
        return cross_orbit[i];
    }
    var orbit=array<vec3<f32>,16>(
        vec3<f32>(-7,11,-7),vec3<f32>(-13,10,1),vec3<f32>(-15,1,3),vec3<f32>(-5,-13,7),
        vec3<f32>(6,-15,3),vec3<f32>(9,-8,-9),vec3<f32>(7,-1,-13),vec3<f32>(1,7,-14),
        vec3<f32>(-5,-15,3),vec3<f32>(7,-13,6),vec3<f32>(15,-2,3),vec3<f32>(11,11,0),
        vec3<f32>(3,14,2),vec3<f32>(-2,6,13),vec3<f32>(-9,1,12),vec3<f32>(-9,-8,9));
    return orbit[i+8u*id];
}
fn shield_pose(p:vec3<f32>,piece:u32,f:f32)->vec3<f32>{
    if(piece==0u){return p;}
    if(piece==1u){return rz(ry(rz(p,-f*0.78539816),(f-2.25)*0.39269908),-0.26);}
    // Sample the same periodic cubic B-spline for the head and every
    // wake ring. Local X is distance down the taper, hence time in the past.
    let wake=piece>=5u;
    let id=(piece-2u)%3u;
    let time=f-select(0.0,p.x*0.095,wake);
    let i=u32(floor(time)+8.0);
    let t=fract(time);
    let a=orbit_key(i-1u,id);
    let b=orbit_key(i,id);
    let c=orbit_key(i+1u,id);
    let d=orbit_key(i+2u,id);
    let v=3.0*(c-a);
    let w=3.0*(a-2.0*b+c);
    let h=d-a+3.0*(b-c);
    let radial=normalize(a+4.0*b+c+t*(v+t*(w+t*h)));
    let center=15.5*radial;
    if(!wake){return center+p;}

    // Orient the taper perpendicular to the velocity on the sphere.
    let velocity=v+t*(2.0*w+3.0*t*h);
    let side=normalize(cross(radial,velocity));
    return center+p.y*radial+p.z*side;
}
fn pose(p:vec3<f32>,piece:u32,f:f32,code:u32)->vec3<f32>{
    let a=f*0.20943951;
    if(code==13u || code==14u){return cage(p,piece,f,code==14u);}
    if(code==15u){return shield_pose(p,piece,f);}
    if(code==16u){return speaker_pose(p,piece,f);}
    if(code==17u){
        // Fit to the 30 Flying V silhouettes. The neck rocks while the
        // body rolls, exposing the back at frame 15 and the edges at 7/23.
        let c=cos(a);
        let s=sin(a);
        let c2=cos(2.0*a);
        let s2=sin(2.0*a);
        let offset=vec3<f32>(-0.37+0.247*c-0.029*s-0.15*c2+0.036*s2,
                            2.052-0.606*c-0.461*s-0.094*c2+0.048*s2,0.0);
        let yaw=0.499+0.177*c+0.015*s+0.003*c2;
        let pitch=-0.105+0.004*c-0.142*s+0.05*c2+0.006*s2;
        return offset+rz(ry(rx(p,a-0.01+0.01*c-0.065*s2),pitch),yaw);
    }
    if(code==18u || code==19u){
        let upgraded=code==19u;
        let angle=select(0.30+0.21*cos(a),0.033+0.514*cos(a),upgraded);
        return rz(rx(p,a)+vec3<f32>(select(1.1,0.47,upgraded),1.05+1.38*cos(a),0.0),angle);
    }
    if(code==20u){return spike_pose(p,piece,f);}
    // One cutter. The pickup flips about a fixed oblique axle. Only
    // the fired blade spins about its own normal, one tooth every 3 beats.
    if(code==22u){
        let blade=rx(rz(p,0.798+f*0.23271057),-0.304)*0.652;
        return blade+vec3<f32>(-0.45,0.14,0.0);
    }
    let blade=rz(ry(rx(rz(p,0.103),a-0.605),-0.531),-0.1665);
    return blade/(1.0-blade.z/111.5)+vec3<f32>(-0.484,0.285,0.0);
}

// The fleet is one scene, but each miniature was filmed through its own lens.
fn lens(code: f32) -> f32 {
    if (code < 10.5) { return 207.0; }
    if (code < 11.5) { return 163.0; }
    if (code < 12.5) { return 144.0; }
    return 116.0;
}

fn model_vertex(v:VIn,vertex:VOut)->VOut{
    var result=vertex;
    let code=u32(round(v.color.r));
    if(code>=10u && code<=12u){
        let q=vertex.world-v.m3.xyz;
        let factor=1.0/(1.0+q.y/(lens(v.color.r)*length(v.m1.xyz)));
        result.clip=u.view_proj*(v.m3+vec4<f32>(q*factor,0.0));
    } else if(code>=13u && code<=22u){
        var count=30.0;
        if(code==15u){count=8.0;}
        if(code==22u){count=3.0;}
        var f=fract(v.color.g/count)*count;
        if (code==20u){count=70.0; f=clamp(v.color.g,0.0,69.0);}
        let part=u32(round(v.uv.x));
        var p=pose(v.pos,part,f,code);
        var normal=pose(v.pos+v.normal,part,f,code)-p;
        // Only the cage orientation needs linear interpolation.
        if((code==13u || code==14u) && part==0u){
            let i=floor(f);
            let j=(i+1.0)%count;
            let b=pose(v.pos,part,j,code);
            normal=mix(normal,pose(v.pos+v.normal,part,j,code)-b,fract(f));
            p=mix(p,b,fract(f));
        }
        let basis=mat3x3<f32>(v.m0.xyz,v.m1.xyz,v.m2.xyz);
        if(code==16u){
            p=speaker_project(p,f);
        }
        result.world=v.m3.xyz+basis*p;
        result.clip=u.view_proj*vec4<f32>(result.world,1.0);
        result.normal=normalize(basis*normal);
        result.color.g=f;
    }
    return result;
}
