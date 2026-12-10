//! Local GLB triangle projection; only loads the pinned original when requested.
use gloo_net::http::Request;
use leptos::{prelude::*, task::spawn_local};
use serde_json::Value;
use std::fmt::Write;
type P = [f64; 3];
type Mat = [[f64; 4]; 4];
#[derive(Clone, Copy)]
struct Tri {
    p: [P; 3],
    c: P,
}
fn identity() -> Mat {
    [
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
        [0., 0., 0., 1.],
    ]
}
fn mul(a: Mat, b: Mat) -> Mat {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| a[i][k] * b[k][j]).sum()))
}
fn point(m: Mat, p: P) -> P {
    std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}
fn vecn<const N: usize>(v: &Value, default: [f64; N]) -> Option<[f64; N]> {
    if v.is_null() {
        return Some(default);
    }
    let a = v.as_array()?;
    if a.len() != N {
        return None;
    }
    let mut out = default;
    for i in 0..N {
        out[i] = a[i].as_f64().filter(|x| x.is_finite() && x.abs() <= 100.)?;
    }
    Some(out)
}
fn matrix(v: &Value) -> Option<Mat> {
    if !v["matrix"].is_null() {
        return None;
    }
    let [x, y, z, w] = vecn(&v["rotation"], [0., 0., 0., 1.])?;
    let s = vecn(&v["scale"], [1., 1., 1.])?;
    let t = vecn(&v["translation"], [0., 0., 0.])?;
    let mut m = identity();
    let r = [
        [
            1. - 2. * (y * y + z * z),
            2. * (x * y - z * w),
            2. * (x * z + y * w),
        ],
        [
            2. * (x * y + z * w),
            1. - 2. * (x * x + z * z),
            2. * (y * z - x * w),
        ],
        [
            2. * (x * z - y * w),
            2. * (y * z + x * w),
            1. - 2. * (x * x + y * y),
        ],
    ];
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = r[i][j] * s[j];
        }
        m[i][3] = t[i];
    }
    Some(m)
}
fn u32at(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize)
}
fn uv(v: &Value) -> Option<usize> {
    usize::try_from(v.as_u64()?).ok()
}
fn offset(v: &Value) -> Option<usize> {
    if v.is_null() { Some(0) } else { uv(v) }
}
fn accessor<'a>(
    j: &Value,
    b: &'a [u8],
    id: usize,
    component: u64,
    kind: &str,
    width: usize,
) -> Option<&'a [u8]> {
    let a = j["accessors"].get(id)?;
    if a["componentType"].as_u64() != Some(component) || a["type"] != kind || !a["sparse"].is_null()
    {
        return None;
    }
    let v = j["bufferViews"].get(uv(&a["bufferView"])?)?;
    if v["buffer"].as_u64() != Some(0)
        || (!v["byteStride"].is_null() && uv(&v["byteStride"]) != Some(width))
    {
        return None;
    }
    let local = offset(&a["byteOffset"])?;
    let count = uv(&a["count"])?;
    if count > 100_000 {
        return None;
    }
    let len = count.checked_mul(width)?;
    if local.checked_add(len)? > uv(&v["byteLength"])? {
        return None;
    }
    let start = offset(&v["byteOffset"])?.checked_add(local)?;
    b.get(start..start.checked_add(len)?)
}
fn walk(j: &Value, b: &[u8], id: usize, parent: Mat, depth: u8, out: &mut Vec<Tri>) -> Option<()> {
    if depth > 32 || out.len() > 80_000 {
        return None;
    }
    let n = j["nodes"].get(id)?;
    let m = mul(parent, matrix(n)?);
    if let Some(mesh) = uv(&n["mesh"]) {
        for p in j["meshes"].get(mesh)?["primitives"].as_array()? {
            if !p["mode"].is_null() && p["mode"].as_u64() != Some(4) {
                return None;
            }
            let pos = accessor(j, b, uv(&p["attributes"]["POSITION"])?, 5126, "VEC3", 12)?;
            let idx = accessor(j, b, uv(&p["indices"])?, 5123, "SCALAR", 2)?;
            if idx.len() % 6 != 0 || out.len().checked_add(idx.len() / 6)? > 80_000 {
                return None;
            }
            let c = vecn(
                &j["materials"].get(uv(&p["material"])?)?["pbrMetallicRoughness"]["baseColorFactor"],
                [1., 1., 1., 1.],
            )?;
            let color = [c[0], c[1], c[2]];
            let mut vs = Vec::new();
            for a in pos.as_chunks::<12>().0 {
                let p = point(
                    m,
                    [
                        f32::from_le_bytes(a[0..4].try_into().ok()?) as f64,
                        f32::from_le_bytes(a[4..8].try_into().ok()?) as f64,
                        f32::from_le_bytes(a[8..12].try_into().ok()?) as f64,
                    ],
                );
                if !p.iter().all(|x| x.is_finite() && x.abs() < 100.) {
                    return None;
                }
                vs.push(p);
            }
            for a in idx.as_chunks::<6>().0 {
                let get = |i: usize| {
                    vs.get(u16::from_le_bytes([a[i], a[i + 1]]) as usize)
                        .copied()
                };
                out.push(Tri {
                    p: [get(0)?, get(2)?, get(4)?],
                    c: color,
                });
            }
        }
    }
    if let Some(children) = n["children"].as_array() {
        for child in children {
            walk(j, b, uv(child)?, m, depth + 1, out)?;
        }
    }
    Some(())
}
fn decode(b: &[u8]) -> Option<Vec<Tri>> {
    if b.len() != 93_216 || b.get(..4)? != b"glTF" || u32at(b, 4)? != 2 || u32at(b, 8)? != b.len() {
        return None;
    }
    let end = 20usize.checked_add(u32at(b, 12)?)?;
    if b.get(16..20)? != b"JSON" {
        return None;
    }
    let j: Value = serde_json::from_slice(b.get(20..end)?).ok()?;
    let bin_start = end.checked_add(8)?;
    if b.get(end + 4..bin_start)? != b"BIN\0" {
        return None;
    }
    let bin = b.get(bin_start..bin_start.checked_add(u32at(b, end)?)?)?;
    let mut out = Vec::new();
    let scene = uv(&j["scene"]).unwrap_or(0);
    for id in j["scenes"].get(scene)?["nodes"].as_array()? {
        walk(&j, bin, uv(id)?, identity(), 0, &mut out)?;
    }
    (!out.is_empty()).then_some(out)
}
fn render(tris: &[Tri], angle: i32) -> String {
    let (sin, cos) = f64::from(angle).to_radians().sin_cos();
    let rotate = |p: P| [p[0] * cos + p[2] * sin, p[1], -p[0] * sin + p[2] * cos];
    let mut faces = Vec::new();
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for t in tris {
        let p = t.p.map(rotate);
        for v in p {
            for i in 0..2 {
                min[i] = min[i].min(v[i]);
                max[i] = max[i].max(v[i]);
            }
        }
        let a: P = std::array::from_fn(|i| p[1][i] - p[0][i]);
        let b: P = std::array::from_fn(|i| p[2][i] - p[0][i]);
        let n = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let len = n.iter().map(|x| x * x).sum::<f64>().sqrt();
        if len <= 1e-10 || n[2] < 0. {
            continue;
        }
        let light = (0.55 + 0.45 * (0.3 * n[0] + 0.5 * n[1] + 0.8 * n[2]) / len).clamp(0.28, 1.);
        let c =
            t.c.map(|x| (255. * (x.clamp(0., 1.) * light).powf(1. / 2.2)).round() as u8);
        faces.push(((p[0][2] + p[1][2] + p[2][2]) / 3., p, c));
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let scale = 280. / (max[0] - min[0]).max(max[1] - min[1]).max(0.01);
    let cx = (max[0] + min[0]) / 2.;
    let cy = (max[1] + min[1]) / 2.;
    let mut svg = String::from("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 320 320'>");
    for (_, p, c) in faces {
        let p = p.map(|v| [(v[0] - cx) * scale + 160., 160. - (v[1] - cy) * scale]);
        let _ = write!(
            svg,
            "<path d='M{:.1},{:.1}L{:.1},{:.1}L{:.1},{:.1}Z' fill='rgb({},{},{})'/>",
            p[0][0], p[0][1], p[1][0], p[1][1], p[2][0], p[2][1], c[0], c[1], c[2]
        );
    }
    svg.push_str("</svg>");
    let mut url = String::from("data:image/svg+xml,");
    for b in svg.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            url.push(b as char);
        } else {
            let _ = write!(url, "%{b:02X}");
        }
    }
    url
}
#[component]
pub fn Mascot() -> impl IntoView {
    let opened = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let model = RwSignal::new(None::<Vec<Tri>>);
    let angle = RwSignal::new(0i32);
    let status = RwSignal::new(String::new());
    view! {<article class="portal-card nara-mascot-card"><h3>"NARA · Maskot medis"</h3><p>"Siap membantu dalam mode contoh."</p>
        <button type="button" class="secondary" disabled=move||busy.get() aria-expanded=move||opened.get().to_string() on:click=move|_|{
            if opened.get_untracked(){opened.set(false);return;}opened.set(true);if model.with_untracked(|v|v.is_some()){return;}busy.set(true);status.set("Memuat model lokal…".into());
            spawn_local(async move {
                let loaded = async {
                    let response = Request::get("./models/nara-mascot.glb").send().await.ok()?;
                    if !response.ok() || busy.try_get_untracked().is_none() {
                        return None;
                    }
                    let bytes = response.binary().await.ok()?;
                    decode(&bytes)
                }.await;
                if busy.try_get_untracked().is_none() {
                    return;
                }
                match loaded {
                    Some(mesh) => {
                        model.set(Some(mesh));
                        status.set("Model lokal dimuat; pose statis, orbit manual.".into());
                    }
                    None => status.set("Model tidak tersedia; fallback digunakan.".into()),
                }
                busy.set(false);
            });
        }>{move||if opened.get(){"Tutup maskot 3D"}else{"Buka maskot 3D"}}</button>
        <div hidden=move||!opened.get()><p role="status">{move||status.get()}</p>
            {move||model.with(|m|m.as_ref().map(|tris|{let url=render(tris,angle.get());view!{<img class="nara-mascot-render" src=url alt="NARA, maskot orangutan medis, tampak orbit"/>}}))}
            <div class="actions"><button type="button" disabled=move||!model.with(|m|m.is_some()) on:click=move|_|angle.update(|a|*a=(*a-30).rem_euclid(360))>"Putar kiri"</button><button type="button" disabled=move||!model.with(|m|m.is_some()) on:click=move|_|angle.update(|a|*a=(*a+30).rem_euclid(360))>"Putar kanan"</button><button type="button" class="secondary" on:click=move|_|angle.set(0)>"Reset"</button></div>
        </div>
        <div hidden=move||opened.get()&&model.with(|m|m.is_some())><svg viewBox="0 0 100 100" width="100" height="100" role="img" aria-label="Avatar fallback NARA"><circle cx="18" cy="47" r="12" fill="#a64d27"/><circle cx="82" cy="47" r="12" fill="#a64d27"/><ellipse cx="50" cy="43" rx="35" ry="36" fill="#ad522b"/><ellipse cx="50" cy="48" rx="26" ry="27" fill="#deb08a"/><circle cx="39" cy="42" r="4" fill="#30221d"/><circle cx="61" cy="42" r="4" fill="#30221d"/><path d="M40 59 Q50 67 60 59" fill="none" stroke="#523328"/><path d="M20 100 V85 Q50 65 80 85 V100" fill="#f8fafc" stroke="#94a3b8"/></svg></div>
    </article>}
}
