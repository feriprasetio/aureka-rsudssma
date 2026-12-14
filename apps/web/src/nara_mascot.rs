//! Local Tengkawang GLB projection with responsive, opt-in 3D and contextual motion.
use gloo_net::http::Request;
use leptos::leptos_dom::helpers::set_interval_with_handle;
use leptos::{prelude::*, task::spawn_local};
use serde_json::Value;
use std::{fmt::Write, time::Duration};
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
const CLIPS: [(&str, &str); 6] = [
    ("Idle_Breathing", "Siaga / bernapas"),
    ("Greet_Wave", "Menyapa"),
    ("Thinking_Analyze", "Menganalisis"),
    ("Talking_Explain", "Menjelaskan"),
    ("Alert_Warning", "Peringatan"),
    ("Celebrate_Target", "Target tercapai"),
];
struct Channel {
    node: usize,
    path: &'static str,
    times: Vec<f64>,
    values: Vec<Vec<f64>>,
}
struct Clip {
    duration: f64,
    channels: Vec<Channel>,
}
struct Model {
    document: Value,
    bin: Vec<u8>,
    clips: Vec<Clip>,
}
fn floats(bytes: &[u8]) -> Option<Vec<f64>> {
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| {
            let x = f32::from_le_bytes(*b) as f64;
            x.is_finite().then_some(x)
        })
        .collect()
}
fn read_clips(j: &Value, b: &[u8]) -> Option<Vec<Clip>> {
    let animations = j["animations"].as_array()?;
    let nodes = j["nodes"].as_array()?.len();
    if animations.len() != CLIPS.len() {
        return None;
    }
    let mut clips = Vec::new();
    for (name, _) in CLIPS {
        let a = animations.iter().find(|v| v["name"] == name)?;
        let mut channels = Vec::new();
        let mut duration = 0.0_f64;
        let mut seen = std::collections::BTreeSet::new();
        for c in a["channels"].as_array()? {
            let node = uv(&c["target"]["node"])?;
            if node >= nodes {
                return None;
            }
            let (path, kind, width) = match c["target"]["path"].as_str()? {
                "rotation" => ("rotation", "VEC4", 4),
                "translation" => ("translation", "VEC3", 3),
                "scale" => ("scale", "VEC3", 3),
                _ => return None,
            };
            if !seen.insert((node, path)) {
                return None;
            }
            let sampler = a["samplers"].get(uv(&c["sampler"])?)?;
            if sampler["interpolation"] != "LINEAR" {
                return None;
            }
            let times = floats(accessor(j, b, uv(&sampler["input"])?, 5126, "SCALAR", 4)?)?;
            let values = floats(accessor(
                j,
                b,
                uv(&sampler["output"])?,
                5126,
                kind,
                width * 4,
            )?)?;
            if times.is_empty()
                || times.len() > 1000
                || times[0] < 0.
                || times.windows(2).any(|w| w[0] >= w[1])
                || values.len() != times.len() * width
                || values.iter().any(|x| x.abs() > 100.)
            {
                return None;
            }
            duration = duration.max(*times.last()?);
            let values = values
                .chunks_exact(width)
                .map(|v| v.to_vec())
                .collect::<Vec<_>>();
            if path == "rotation"
                && values
                    .iter()
                    .any(|v| v.iter().map(|x| x * x).sum::<f64>() < 1e-10)
            {
                return None;
            }
            channels.push(Channel {
                node,
                path,
                times,
                values,
            });
        }
        if !(0.1..=30.).contains(&duration) || channels.is_empty() || channels.len() > 128 {
            return None;
        }
        clips.push(Clip { duration, channels });
    }
    Some(clips)
}
fn sample(c: &Channel, t: f64) -> Vec<f64> {
    let last = c.times.len() - 1;
    if t <= c.times[0] {
        return c.values[0].clone();
    }
    if t >= c.times[last] {
        return c.values[last].clone();
    }
    let hi = c.times.partition_point(|x| *x <= t);
    let lo = hi - 1;
    let f = (t - c.times[lo]) / (c.times[hi] - c.times[lo]);
    let a = &c.values[lo];
    let b = &c.values[hi];
    if c.path != "rotation" {
        return a.iter().zip(b).map(|(x, y)| x + (y - x) * f).collect();
    }
    // Shortest-path quaternion spherical interpolation, normalized at each frame.
    let normalize = |v: &[f64]| {
        let n = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        v.iter().map(|x| x / n).collect::<Vec<_>>()
    };
    let a = normalize(a);
    let mut b = normalize(b);
    let mut dot = a
        .iter()
        .zip(&b)
        .map(|(x, y)| x * y)
        .sum::<f64>()
        .clamp(-1., 1.);
    if dot < 0. {
        dot = -dot;
        b.iter_mut().for_each(|v| *v = -*v);
    }
    let result = if dot > 0.9995 {
        a.iter()
            .zip(&b)
            .map(|(x, y)| x + (y - x) * f)
            .collect::<Vec<_>>()
    } else {
        let theta = dot.acos();
        let s = theta.sin();
        let wa = ((1. - f) * theta).sin() / s;
        let wb = (f * theta).sin() / s;
        a.iter()
            .zip(&b)
            .map(|(x, y)| x * wa + y * wb)
            .collect::<Vec<_>>()
    };
    normalize(&result)
}
fn pose(model: &Model, clip: usize, progress: f64) -> Option<Vec<Tri>> {
    let mut j = model.document.clone();
    let a = model.clips.get(clip)?;
    let t = a.duration * progress.clamp(0., 1.);
    for c in &a.channels {
        j["nodes"][c.node][c.path] = serde_json::json!(sample(c, t));
    }
    let mut out = Vec::new();
    let scene = uv(&j["scene"]).unwrap_or(0);
    for id in j["scenes"].get(scene)?["nodes"].as_array()? {
        walk(&j, &model.bin, uv(id)?, identity(), 0, &mut out)?;
    }
    (!out.is_empty()).then_some(out)
}
fn decode(b: &[u8]) -> Option<Model> {
    if b.len() != 95_072 || b.get(..4)? != b"glTF" || u32at(b, 4)? != 2 || u32at(b, 8)? != b.len() {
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
    let clips = read_clips(&j, bin)?;
    let model = Model {
        document: j,
        bin: bin.to_vec(),
        clips,
    };
    pose(&model, 0, 0.)?;
    Some(model)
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
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NaraActivity {
    Ready,
    Reading,
    Drafting,
    Saved,
}
impl NaraActivity {
    fn id(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Reading => "reading",
            Self::Drafting => "drafting",
            Self::Saved => "saved",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Ready => "Siap membantu",
            Self::Reading => "Panduan mutu dipilih",
            Self::Drafting => "Menunggu pertanyaan selesai",
            Self::Saved => "Draf tersimpan di sesi lokal — belum dikirim",
        }
    }
    fn clip(self) -> usize {
        match self {
            Self::Ready => 0,
            Self::Reading => 3,
            Self::Drafting => 2,
            Self::Saved => 5,
        }
    }
}
fn motion_allowed() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Some(document) = window.document() else {
        return false;
    };
    if document.hidden()
        || document
            .query_selector(".shell[data-motion=off]")
            .ok()
            .flatten()
            .is_some()
    {
        return false;
    }
    !window
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|media| media.matches())
}

#[component]
pub fn Mascot() -> impl IntoView {
    let activity = use_context::<RwSignal<NaraActivity>>()
        .unwrap_or_else(|| RwSignal::new(NaraActivity::Ready));
    let opened = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let model = RwSignal::new(None::<Model>);
    let angle = RwSignal::new(0i32);
    let status = RwSignal::new(String::new());
    let clip = RwSignal::new(0usize);
    let progress = RwSignal::new(0.0_f64);
    let playing = RwSignal::new(false);
    let follow_activity = RwSignal::new(true);
    Effect::new(move |_| {
        let state = activity.get();
        if follow_activity.get() {
            clip.set(state.clip());
            progress.set(0.);
            if opened.get() && model.with(|m| m.is_some()) {
                playing.set(motion_allowed());
            }
        }
    });
    // Only animate expanded 3D while visible; cleanup cancels on pause, close and unmount.
    Effect::new(move |_| {
        if !opened.get() || !playing.get() || !model.with(|m| m.is_some()) {
            return;
        }
        match set_interval_with_handle(
            move || {
                if opened.try_get_untracked() != Some(true)
                    || playing.try_get_untracked() != Some(true)
                {
                    return;
                }
                if !motion_allowed() {
                    playing.set(false);
                    return;
                }
                let duration = model.with_untracked(|m| {
                    m.as_ref()
                        .and_then(|m| m.clips.get(clip.get_untracked()))
                        .map(|c| c.duration)
                });
                if let Some(d) = duration {
                    let next = (progress.get_untracked() + 0.2 / d).min(1.);
                    progress.set(next);
                    if next >= 1. {
                        playing.set(false);
                    }
                }
            },
            Duration::from_millis(200),
        ) {
            Ok(handle) => on_cleanup(move || handle.clear()),
            Err(_) => {
                playing.set(false);
                status.set("Pemutaran tidak tersedia pada browser ini.".into());
            }
        }
    });
    view! {<article class="portal-card nara-mascot-card" data-nara-activity=move||activity.get().id()>
        <div class="nara-companion-header"><div class="nara-companion-copy"><h3>"NARA AI"</h3><p class="nara-companion-subtitle">"Asisten mutu rumah sakit · Tengkawang"</p><p class="nara-activity" role="status">{move||activity.get().label()}</p></div></div>
        <button type="button" class="secondary" disabled=move||busy.get() aria-expanded=move||opened.get().to_string() on:click=move|_|{
            if opened.get_untracked(){playing.set(false);opened.set(false);return;}opened.set(true);follow_activity.set(true);if model.with_untracked(|v|v.is_some()){playing.set(motion_allowed());return;}busy.set(true);status.set("Memuat NARA…".into());
            spawn_local(async move{let loaded=async{let response=Request::get("./models/nara-mascot.glb").send().await.ok()?;if !response.ok()||busy.try_get_untracked().is_none(){return None;}let bytes=response.binary().await.ok()?;busy.try_get_untracked()?;decode(&bytes)}.await;if busy.try_get_untracked().is_none(){return;}match loaded{Some(m)=>{let _=model.try_set(Some(m));let _=status.try_set("NARA siap ditampilkan.".into());},None=>{let _=status.try_set("Animasi tidak tersedia. Avatar NARA ditampilkan.".into());}}let _=busy.try_set(false);});
        }>{move||if opened.get(){"Tutup maskot 3D"}else{"Buka maskot 3D"}}</button>
        <div hidden=move||!opened.get()><p role="status">{move||status.get()}</p>
            {move||if opened.get(){model.with(|m|m.as_ref().and_then(|m|pose(m,clip.get(),progress.get())).map(|tris|{let url=render(&tris,angle.get());view!{<img class="nara-mascot-render" src=url alt="NARA AI Tengkawang, berjas dokter dan ID card AUREKA, pose animasi"/>}}))}else{None}}
            <label>"Animasi asli"<select disabled=move||!model.with(|m|m.is_some()) prop:value=move||clip.get().to_string() on:change=move|ev|{if let Ok(i)=event_target_value(&ev).parse::<usize>()&&i<CLIPS.len(){follow_activity.set(false);playing.set(false);clip.set(i);progress.set(0.);}}>{CLIPS.into_iter().enumerate().map(|(i,(_,label))|view!{<option value=i.to_string()>{label}</option>}).collect_view()}</select></label>
            <label>"Posisi animasi"<input type="range" min="0" max="100" step="1" disabled=move||!model.with(|m|m.is_some()) prop:value=move||(progress.get()*100.).round().to_string() on:input=move|ev|{if let Ok(v)=event_target_value(&ev).parse::<f64>()&&v.is_finite(){follow_activity.set(false);playing.set(false);progress.set(v.clamp(0.,100.)/100.);}}/><output>{move||format!("{:.0}%",progress.get()*100.)}</output></label>
            <div class="actions"><button type="button" disabled=move||!model.with(|m|m.is_some()) aria-pressed=move||playing.get().to_string() on:click=move|_|{follow_activity.set(false);if motion_allowed(){if !playing.get_untracked()&&progress.get_untracked()>=1.{progress.set(0.);}playing.update(|p|*p = !*p);}else{playing.set(false);status.set("Animasi dibatasi oleh preferensi gerak.".into());}}>{move||if playing.get(){"Jeda"}else{"Putar animasi"}}</button><button type="button" class="secondary" on:click=move|_|{follow_activity.set(false);playing.set(false);progress.set(0.);}>"Kembali ke awal"</button></div>
            <button type="button" class="secondary" aria-pressed=move||follow_activity.get().to_string() on:click=move|_|follow_activity.set(true)>"Ikuti aktivitas NARA"</button>
            <p class="hint">"3D aktif hanya saat dibuka. Animasi berjalan satu siklus per aktivitas lalu berhenti, sesuai preferensi gerak."</p>
            <div class="actions"><button type="button" disabled=move||!model.with(|m|m.is_some()) on:click=move|_|angle.update(|a|*a=(*a-30).rem_euclid(360))>"Putar kiri"</button><button type="button" disabled=move||!model.with(|m|m.is_some()) on:click=move|_|angle.update(|a|*a=(*a+30).rem_euclid(360))>"Putar kanan"</button><button type="button" class="secondary" on:click=move|_|angle.set(0)>"Reset"</button></div>
        </div>
        <div class="nara-avatar-frame" hidden=move||opened.get()&&model.with(|m|m.is_some())><img class="nara-avatar" src="./models/nara-tengkawang-avatar.svg" alt="Avatar NARA" width="160" height="160"/></div>
    </article>}
}
