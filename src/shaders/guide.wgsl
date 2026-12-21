// Flat shapes for the tutorial, in window pixels with Y down.
// Everything is written premultiplied, in the same sRGB palette as the print.
struct Screen { size: vec4<f32> };
@group(0) @binding(0) var<uniform> screen: Screen;
@group(0) @binding(1) var captions: texture_2d<f32>;

struct Shape {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) rect: vec4<f32>,
    @location(1) @interpolate(flat) fill: vec4<f32>,
    @location(2) @interpolate(flat) line: vec4<f32>,
    // radius, stroke width, kind, pointer scale
    @location(3) @interpolate(flat) style: vec4<f32>,
    // segment ends, texel origin or pointer tip
    @location(4) @interpolate(flat) extra: vec4<f32>,
};

@vertex fn shape(@builtin(vertex_index) i: u32,
    @location(0) rect: vec4<f32>, @location(1) fill: vec4<f32>,
    @location(2) line: vec4<f32>, @location(3) style: vec4<f32>,
    @location(4) extra: vec4<f32>) -> Shape {
    let corner=vec2(f32(i&1u),f32((i>>1u)&1u));
    let p=mix(rect.xy-1.,rect.zw+1.,corner);
    var out: Shape;
    out.pos=vec4(p/screen.size.xy*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);
    out.rect=rect;
    out.fill=fill;
    out.line=line;
    out.style=style;
    out.extra=extra;
    return out;
}

fn cover(d:f32)->f32 {return clamp(0.5-d,0.,1.);}
fn over(top:vec4<f32>,under:vec4<f32>)->vec4<f32> {return top+under*(1.-top.a);}
fn ink(c:vec4<f32>,amount:f32)->vec4<f32> {
    let a=c.a*amount;
    return vec4(c.rgb*a,a);
}
fn segment(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>)->f32 {
    let d=b-a;
    return distance(p,a+d*clamp(dot(p-a,d)/max(dot(d,d),1e-6),0.,1.));
}
// The everyday arrow, tail included, with its hot spot at the origin.
fn arrow(p:vec2<f32>)->f32 {
    var v=array<vec2<f32>,7>(vec2(0.,0.),vec2(0.,16.2),vec2(3.7,12.7),vec2(6.1,18.4),
        vec2(8.5,17.4),vec2(6.1,11.8),vec2(11.4,11.4));
    var d=1e6;
    var inside=false;
    for(var i=0;i<7;i++) {
        let a=v[i];
        let b=v[(i+6)%7];
        d=min(d,segment(p,a,b));
        if (a.y>p.y)!=(b.y>p.y) && p.x<(b.x-a.x)*(p.y-a.y)/(b.y-a.y)+a.x {inside=!inside;}
    }
    return select(d,-d,inside);
}

fn paint(in:Shape)->vec4<f32> {
    let p=in.pos.xy;
    let width=in.style.y;
    let kind=u32(in.style.z);
    if kind==1u {
        // Captions are placed on whole pixels, one texel to each.
        let k=vec2<i32>(floor(p-in.rect.xy));
        let size=vec2<i32>(in.rect.zw-in.rect.xy);
        if any(k<vec2(0)) || any(k>=size) {return vec4(0.);}
        return ink(in.fill,textureLoad(captions,k+vec2<i32>(in.extra.xy),0).r);
    }
    if kind==2u {
        return ink(in.fill,cover(segment(p,in.extra.xy,in.extra.zw)-width*0.5));
    }
    if kind==3u {
        let scale=in.style.w;
        let d=arrow((p-in.extra.xy)/scale)*scale;
        // Fade the finished arrow, or its outline would show through it.
        return over(ink(vec4(in.fill.rgb,1.),cover(d)),ink(in.line,cover(d-width)))*in.fill.a;
    }
    let half=(in.rect.zw-in.rect.xy)*0.5;
    let q=abs(p-in.rect.xy-half)-half+in.style.x;
    let d=length(max(q,vec2(0.)))+min(max(q.x,q.y),0.)-in.style.x;
    return over(ink(in.line,cover(d)*(1.-cover(d+width))),ink(in.fill,cover(d+width)));
}
@fragment fn flat_shape(in:Shape)->@location(0) vec4<f32> {return paint(in);}
@fragment fn flat_shape_srgb(in:Shape)->@location(0) vec4<f32> {
    let c=paint(in);
    return vec4(pow((c.rgb+0.055)/1.055,vec3(2.4)),c.a);
}
