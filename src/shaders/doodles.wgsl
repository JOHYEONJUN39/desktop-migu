// Local +Y points up. Mirror the drawing before orienting it to the pose.
// A mark and a silhouette share the same ink radius in screen pixels.
struct Stroke {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) style: vec2<f32>,
    @location(2) @interpolate(flat) params: vec2<f32>,
};
@vertex fn sticker(@builtin(vertex_index) i: u32,
    @location(0) rect: vec4<f32>, @location(1) info: vec4<f32>,
    @location(2) params: vec2<f32>) -> Stroke {
    let corners = array(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),
                        vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
    let local=corners[i]*1.58;
    let p=local*vec2(sign(rect.z),1.);
    let rotation=mat2x2<f32>(info.xy,vec2(-info.y,info.x));
    return Stroke(vec4(rect.xy+(rotation*p)*abs(rect.zw),0.,1.),local,info.zw,params);
}
fn line(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>) -> f32 {
    let v=b-a;
    return length(p-a-v*clamp(dot(p-a,v)/max(0.0000001,dot(v,v)),0.,1.));
}
fn crosses_ray(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>)->bool {
    if (p.y<a.y)==(p.y<b.y) {return false;}
    return p.x<a.x+(b.x-a.x)*(p.y-a.y)/(b.y-a.y);
}
fn curve_point(a:vec2<f32>,b:vec2<f32>,c:vec2<f32>,i:i32)->vec2<f32> {
    let t=f32(i)/9.;
    return mix(mix(a,b,t),mix(b,c,t),t);
}
fn pen(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>,c:vec2<f32>)->f32 {
    var prev=a;
    var dist=100000.;
    for(var i=1;i<=9;i++){
        let v=curve_point(a,b,c,i);
        dist=min(dist,line(p,prev,v));
        prev=v;
    }
    return dist;
}
fn star(p:vec2<f32>) -> f32 {
    let step=1.256637;
    let angle=atan2(p.x,p.y);
    let a=abs(angle-step*round(angle/step));
    let q=length(p)*vec2(sin(a),cos(a));
    let v=vec2(0.257,0.354);
    return line(q,vec2(0.,0.773),v)*sign(0.419*q.x+v.x*(q.y-0.773))-0.105;
}
// Reflect a single eighth of the sparkle. The small tip circle and the
// concave flank share a tangent, including on the outside of the ink.
fn sparkle(p:vec2<f32>)->f32 {
    let a=abs(p);
    let q=vec2(min(a.x,a.y),max(a.x,a.y));
    let tip=vec2(0.,0.739);
    let center=vec2(0.836);
    let delta=tip-center;
    let v=q-center;
    let roundness=0.111;
    if delta.x*v.y < delta.y*v.x {
        return length(q-tip)-roundness;
    }
    return length(delta)-roundness-length(v);
}
fn paint_mark(in:Stroke)->vec4<f32> {
    let p=in.local;
    let px=length(dpdx(p));
    let aa=0.67;
    let honey=vec3(1.,0.827,0.445);
    var paint=ink;
    var fill=honey;
    var solid=false;
    var white_alpha=0.;
    var d=4.;
    switch u32(in.style.x) {
        case 0u: { // a slightly lop-sided heart, pinched at the bottom
            let q=vec2(abs(p.x-0.065*p.y),p.y+0.807-0.079*p.x)/1.53;
            if q.y+q.x>1. {
                d=(length(q-vec2(0.25,0.75))-0.35355)*1.53;
            }else{
                // Below the lobes: the nearer of the top cleft and the V's side.
                d=min(length(q-vec2(0.,1.)),length(q-0.5*max(q.x+q.y,0.)))*sign(q.x-q.y)*1.53;
            }
            fill=vec3(1.,0.582,0.668);
        }
        case 1u: { d=sparkle(p); }
        case 2u: { // a single bead flicking away from the temple
            d=length(p+vec2(0.,0.29))-0.494;
            if p.y> -0.088 { d=abs(p.x)*0.903+(p.y-0.88)*0.428; }
            d=max(d,p.y-0.86);
            fill=vec3(0.64,0.895,0.944);
        }
        case 3u: { // one handwritten quaver
            d=pen(p,vec2(0.007,-0.46),vec2(0.05,0.2),vec2(0.12,0.835));
            d=min(d,pen(p,vec2(0.12,0.835),vec2(0.69,0.57),vec2(0.52,0.112)));
            d=min(d,line(p,vec2(-0.42,-0.62),vec2(-0.143,-0.52))-0.115);
            solid=true;
        }
        case 4u: {
            d=line(p,vec2(-0.056,-0.167),vec2(0.04,0.711))-0.076*max(0.,p.y);
            d=min(d,length(p-vec2(-0.1,-0.657))-0.042);
            solid=true;
        }
        case 5u: { // four pinched arcs, no sticker border
            let q=abs(p);
            d=pen(q,vec2(0.207,0.83),vec2(0.147,0.150),vec2(0.824,0.209));
            paint=vec3(0.845,0.206,0.303);
            solid=true;
        }
        case 6u: { // one open, trailing puff
            let path=array(vec2(-0.95,-0.28),vec2(-0.5,-0.145),vec2(-0.32,0.236),
                vec2(0.057,1.03),vec2(0.454,0.31),vec2(1.14,0.37),vec2(0.84,-0.3),
                vec2(0.612,-0.644),vec2(-0.32,-0.44));
            // Close the tail for the white interior only. Leave the ink open.
            var prev=path[0];
            var inside=crosses_ray(p,path[8],prev);
            for(var k=0;k<8;k+=2){
                for(var i=1;i<=9;i++){
                    let v=curve_point(path[k],path[k+1],path[k+2],i);
                    d=min(d,line(p,prev,v));
                    if crosses_ray(p,prev,v) {inside=!inside;}
                    prev=v;
                }
            }
            let edge=min(d,line(p,path[8],path[0]));
            white_alpha=smoothstep(-aa*px,aa*px,select(-edge,edge,inside));
            solid=true;
        }
        case 7u: {
            d=pen(p,vec2(-0.19,0.88),vec2(0.355,0.21),vec2(-0.112,-0.76));
            solid=true;
        }
        case 8u: { d=star(p); }
        case 9u: { // a sulky knot, one continuous stroke
            d=pen(p,vec2(-0.94,0.164),vec2(-0.64,0.824),vec2(-0.22,-0.29));
            d=min(d,pen(p,vec2(-0.22,-0.29),vec2(-0.20,-0.70),vec2(-0.546,-0.29)));
            d=min(d,pen(p,vec2(-0.546,-0.29),vec2(-0.79,1.03),vec2(0.186,0.12)));
            d=min(d,pen(p,vec2(0.186,0.12),vec2(0.69,-0.775),vec2(-0.022,-0.25)));
            d=min(d,pen(p,vec2(-0.022,-0.25),vec2(-0.48,1.26),vec2(0.816,-0.17)));
            solid=true;
        }
        case 10u: {
            d=pen(p,vec2(-0.57,0.53),vec2(-0.04,0.63),vec2(0.5,0.54));
            d=min(d,line(p,vec2(0.5,0.54),vec2(-0.48,-0.54)));
            d=min(d,pen(p,vec2(-0.48,-0.54),vec2(0.223,-0.438),vec2(0.61,-0.572)));
            solid=true;
        }
        case 11u: {
            d=line(p,vec2(0.,-0.71),vec2(0.,0.87));
            solid=true;
        }
        case 12u: { // rays point along local +X
            let gap=in.params;
            d=line(p,vec2(-0.42,0.),vec2(0.91,0.074));
            d=min(d,line(p,vec2(-0.58,0.37+gap.x),vec2(0.107,0.921+gap.y)));
            d=min(d,line(p,vec2(-0.51,-0.331-gap.x),vec2(0.261,-0.734-gap.y)));
            solid=true;
        }
        case 13u: {
            // Start under each star, then trace backwards on its ellipse.
            let phase=in.params.x;
            let axes=vec2(1.,in.params.y);
            var q=vec2(cos(phase),sin(phase))*axes;
            for(var i=1;i<=12;i++){
                let a=phase-f32(i)*0.116;
                let next=vec2(cos(a),sin(a))*axes;
                d=min(d,min(line(p,q,next),line(-p,q,next)));
                q=next;
            }
            solid=true;
        }
        case 15u: { // Each footfall curls up and breaks apart a little differently.
            let age=in.params.x;
            let phase=in.params.y;
            let curl=sin(phase+1.9*age);
            let drift=cos(phase-1.4*age);
            let puff=smoothstep(0.,0.57,age);
            let split=smoothstep(0.37,0.91,age);
            let low=length(p-vec2(-0.29,-0.072+0.086*split))-0.284-0.059*drift+0.12*split;
            let high=length(p-vec2(0.056+0.14*drift,0.084+0.19*puff+0.112*curl))
                     -0.374-0.069*curl+0.14*split;
            let back=length(p-vec2(0.45+0.14*puff,0.06+0.114*drift+0.14*split))
                     -0.325+0.069*curl+0.1*split;
            let a=vec2(-0.91+0.37*age,-0.221+0.06*drift);
            let ab=vec2(-0.18,-0.18)-a;
            let u=clamp(dot(p-a,ab)/dot(ab,ab),0.,1.);
            let toe=length(p-a-u*ab)-mix(0.012,0.215,u)+0.26*split;
            d=min(min(low,high),min(back,toe));
            if age>0.15 && sin(phase)>-0.68 {
                let mote=length(p-vec2(0.86+0.31*age,0.44+0.18*age+0.16*cos(phase)))
                         -0.139-0.029*curl;
                d=min(d,mote);
            }
            fill=vec3(1.,0.996,0.982);
        }
        default: { // The little crown of a head bump, before the stars.
            let burst=array(vec2(-0.45,-0.55),vec2(-0.94,0.36),vec2(-0.33,0.14),
                vec2(-0.12,0.94),vec2(0.23,0.09),vec2(0.96,0.52),vec2(0.5,-0.52));
            var a=burst[6];
            var inside=false;
            for(var i=0u;i<7u;i++){
                let b=burst[i];
                d=min(d,line(p,a,b));
                if crosses_ray(p,a,b) {inside=!inside;}
                a=b;
            }
            d=select(d,-d,inside)-0.035;
        }
    }
    // Work in pixels after the local transform. The same radius is used
    // for a single pen line and for both sides of a filled shape's contour.
    let radius=ink_radius(tile_position(in.position.xy))*frame.size.x;
    let dist=d/max(0.00001,px);
    let color=select(mix(fill,paint,smoothstep(-aa,aa,dist+radius)),paint,solid);
    let stroke=1.-smoothstep(radius-aa,radius+aa,dist);
    if white_alpha>0. {
        // Fade the ink and its white backing as one mark.
        let opacity=stroke+(1.-stroke)*white_alpha;
        return vec4(mix(vec3(1.),color,stroke/opacity),opacity*in.style.y);
    }
    return vec4(color,stroke*in.style.y);
}
@fragment fn doodle(in:Stroke)->@location(0) vec4<f32> {return paint_mark(in);}
@fragment fn doodle_srgb(in:Stroke)->@location(0) vec4<f32> {
    let c=paint_mark(in);
    return vec4(pow((c.rgb+0.055)/1.055,vec3(2.4)),c.a);
}
