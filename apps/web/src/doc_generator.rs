//! Client-side official document bridge for RSUD SSMA SK Pemimpin BLUD & SPO.
//! Zero binary storage in database: builds OOXML .docx and print-PDF HTML directly in WASM.
use std::cell::Cell;
use std::rc::Rc;

pub use aureka_engine::official_docs::{
    SkDocModel, SpoDocModel, build_sk_docx, build_spo_docx, extract_year_from_date,
    format_tanggal_id, normalize_sk_number_body, parse_nara_sk_draft, sk_number_dedup_key,
};
use aureka_engine::official_docs::{
    render_sk_body_html, render_sk_print_html, render_spo_body_html, render_spo_print_html,
    strip_alpha_prefix, strip_diktum_prefix, strip_numeric_prefix,
};
use serde_json::{Value, json};
use web_sys::wasm_bindgen::closure::Closure;
use web_sys::wasm_bindgen::{JsCast, JsValue};

const PEMKOT_LOGO: &str = "logo-pemkot-pontianak-bw.png";
const RSUD_LOGO: &str = "logo-rsud-ssma-clean.png";

thread_local! {
    static LOGO_CACHE: std::cell::RefCell<std::collections::HashMap<&'static str, Rc<Vec<u8>>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

async fn logo_bytes(name: &'static str) -> Vec<u8> {
    if let Some(hit) = LOGO_CACHE.with(|c| c.borrow().get(name).cloned()) {
        return hit.as_ref().clone();
    }
    let bytes = fetch_bytes(&resolve_asset_url(name))
        .await
        .unwrap_or_default();
    if !bytes.is_empty() {
        LOGO_CACHE.with(|c| c.borrow_mut().insert(name, Rc::new(bytes.clone())));
    }
    bytes
}

async fn fetch_bytes(url: &str) -> Option<Vec<u8>> {
    use web_sys::wasm_bindgen::JsCast;
    let win = web_sys::window()?;
    let resp = wasm_bindgen_futures::JsFuture::from(win.fetch_with_str(url))
        .await
        .ok()?;
    if js_sys::Reflect::get(&resp, &JsValue::from_str("ok"))
        .ok()?
        .as_bool()
        != Some(true)
    {
        return None;
    }
    let method = js_sys::Reflect::get(&resp, &JsValue::from_str("arrayBuffer"))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let promise = method
        .call0(&resp)
        .ok()?
        .dyn_into::<js_sys::Promise>()
        .ok()?;
    let buffer = wasm_bindgen_futures::JsFuture::from(promise).await.ok()?;
    Some(js_sys::Uint8Array::new(&buffer).to_vec())
}

fn pemkot_logo_data_uri() -> String {
    resolve_asset_url(PEMKOT_LOGO)
}

fn rsud_logo_data_uri() -> String {
    resolve_asset_url(RSUD_LOGO)
}

fn resolve_asset_url(filename: &str) -> String {
    let href = web_sys::window()
        .and_then(|w| w.location().href().ok())
        .unwrap_or_default();
    let without_hash = href.split('#').next().unwrap_or(&href);
    let without_query = without_hash.split('?').next().unwrap_or(without_hash);
    let base = if without_query.ends_with('/') {
        without_query.to_string()
    } else if let Some((dir, _)) = without_query.rsplit_once('/') {
        format!("{dir}/")
    } else {
        "/".to_string()
    };
    format!("{base}{filename}")
}

pub fn render_sk_preview_body_html(doc: &Value, director_raw: &str) -> String {
    let model = SkDocModel::from_value(doc, director_raw);
    render_sk_body_html(&model, &pemkot_logo_data_uri())
}

pub fn render_sk_print_document(doc: &Value, director_raw: &str) -> String {
    let model = SkDocModel::from_value(doc, director_raw);
    let css_href = resolve_asset_url("doc-print-sk.css");
    render_sk_print_html(&model, &pemkot_logo_data_uri(), &css_href)
}

pub async fn build_sk_docx_bytes(doc: &Value, director_raw: &str) -> Vec<u8> {
    let logo = logo_bytes(PEMKOT_LOGO).await;
    let model = SkDocModel::from_value(doc, director_raw);
    build_sk_docx(&model, &logo)
}

pub fn render_spo_preview_body_html(
    doc: &Value,
    director_name: &str,
    director_nip: &str,
) -> String {
    let model = SpoDocModel::from_value(doc, director_name, director_nip);
    render_spo_body_html(&model, &rsud_logo_data_uri())
}

pub fn render_spo_print_document(doc: &Value, director_name: &str, director_nip: &str) -> String {
    let model = SpoDocModel::from_value(doc, director_name, director_nip);
    let css_href = resolve_asset_url("doc-print-spo.css");
    render_spo_print_html(&model, &rsud_logo_data_uri(), &css_href)
}

pub async fn build_spo_docx_bytes(doc: &Value, director_name: &str, director_nip: &str) -> Vec<u8> {
    let logo = logo_bytes(RSUD_LOGO).await;
    let model = SpoDocModel::from_value(doc, director_name, director_nip);
    build_spo_docx(&model, &logo)
}

pub fn parse_docx_paragraphs(bytes: &[u8]) -> Result<Vec<String>, String> {
    let text = String::from_utf8_lossy(bytes);
    if text.contains("<w:t") {
        let mut paragraphs = Vec::new();
        for para in text.split("</w:p>") {
            let mut line = String::new();
            for seg in para.split("<w:t") {
                if let Some((_, rest)) = seg.split_once('>')
                    && let Some((txt, _)) = rest.split_once("</w:t>")
                {
                    line.push_str(
                        &txt.replace("&amp;", "&")
                            .replace("&lt;", "<")
                            .replace("&gt;", ">")
                            .replace("&quot;", "\"")
                            .replace("&apos;", "'"),
                    );
                }
            }
            let cleaned = line.trim();
            if !cleaned.is_empty() {
                paragraphs.push(cleaned.to_string());
            }
        }
        if !paragraphs.is_empty() {
            return Ok(paragraphs);
        }
    }
    if text.contains("<html") || text.contains("<table") || text.contains("<td") {
        let mut paragraphs = Vec::new();
        let mut cur = String::new();
        let mut in_tag = false;
        for ch in text.chars() {
            match ch {
                '<' => {
                    in_tag = true;
                    let trimmed = cur.trim();
                    if !trimmed.is_empty() {
                        paragraphs.push(trimmed.to_string());
                    }
                    cur.clear();
                }
                '>' => in_tag = false,
                _ if !in_tag => cur.push(ch),
                _ => {}
            }
        }
        if !paragraphs.is_empty() {
            return Ok(paragraphs);
        }
    }
    Err("Format .docx terkompresi: simpan sebagai Word XML (.xml) atau tempel teks langsung ke form.".to_string())
}

pub fn extract_spo_from_docx(bytes: &[u8]) -> Result<Value, String> {
    let lines = parse_docx_paragraphs(bytes)?;
    if lines.is_empty() {
        return Err("Dokumen .docx tidak memiliki teks yang dapat dibaca.".to_string());
    }
    let mut judul = lines.first().cloned().unwrap_or_default();
    let mut pengertian = String::new();
    let mut tujuan = String::new();
    let mut kebijakan = String::new();
    let mut prosedur: Vec<String> = Vec::new();
    let mut unit_terkait = String::new();
    let mut section = "";

    for l in &lines {
        let up = l.to_uppercase();
        if up.contains("PENGERTIAN") && l.len() < 30 {
            section = "pengertian";
            continue;
        }
        if up.contains("TUJUAN") && l.len() < 30 {
            section = "tujuan";
            continue;
        }
        if up.contains("KEBIJAKAN") && l.len() < 30 {
            section = "kebijakan";
            continue;
        }
        if up.contains("PROSEDUR") && l.len() < 30 {
            section = "prosedur";
            continue;
        }
        if up.contains("UNIT TERKAIT") && l.len() < 30 {
            section = "unit";
            continue;
        }
        match section {
            "pengertian" => {
                if !pengertian.is_empty() {
                    pengertian.push(' ');
                }
                pengertian.push_str(l);
            }
            "tujuan" => {
                if !tujuan.is_empty() {
                    tujuan.push(' ');
                }
                tujuan.push_str(l);
            }
            "kebijakan" => {
                if !kebijakan.is_empty() {
                    kebijakan.push(' ');
                }
                kebijakan.push_str(l);
            }
            "prosedur" => prosedur.push(strip_numeric_prefix(l)),
            "unit" => {
                if !unit_terkait.is_empty() {
                    unit_terkait.push_str(", ");
                }
                unit_terkait.push_str(l);
            }
            _ => {
                if judul.to_uppercase().contains("RSUD") && l.len() > 8 {
                    judul = l.clone();
                }
            }
        }
    }
    Ok(json!({
        "judul": judul,
        "pengertian": pengertian,
        "tujuan": tujuan,
        "kebijakan": kebijakan,
        "prosedur": prosedur.join("\n"),
        "unit_terkait": unit_terkait
    }))
}

pub fn extract_sk_from_docx(bytes: &[u8]) -> Result<Value, String> {
    let lines = parse_docx_paragraphs(bytes)?;
    if lines.is_empty() {
        return Err("Dokumen .docx tidak memiliki teks yang dapat dibaca.".to_string());
    }
    let mut tentang = String::new();
    let mut menimbang: Vec<String> = Vec::new();
    let mut mengingat: Vec<String> = Vec::new();
    let mut diktum: Vec<String> = Vec::new();
    let mut section = "";

    for l in &lines {
        let up = l.to_uppercase();
        if up == "TENTANG" {
            section = "tentang";
            continue;
        }
        if up.starts_with("MENIMBANG") {
            section = "menimbang";
            continue;
        }
        if up.starts_with("MENGINGAT") {
            section = "mengingat";
            continue;
        }
        if up.starts_with("MEMUTUSKAN") || up.starts_with("MENETAPKAN") {
            section = "diktum";
            continue;
        }
        if up.starts_with("KESATU") {
            section = "diktum";
            let cleaned = strip_diktum_prefix(l);
            if !cleaned.is_empty() && cleaned != ":" {
                diktum.push(cleaned);
            }
            continue;
        }
        if up.starts_with("DITETAPKAN DI") {
            break;
        }
        let trimmed = l.trim();
        if trimmed == ":" || trimmed.len() <= 2 {
            continue;
        }
        match section {
            "tentang" => {
                if tentang.is_empty() {
                    tentang = trimmed.to_string();
                }
            }
            "menimbang" => {
                let item = strip_alpha_prefix(trimmed);
                if !item.is_empty() {
                    menimbang.push(item);
                }
            }
            "mengingat" => {
                let item = strip_numeric_prefix(trimmed);
                if !item.is_empty() {
                    mengingat.push(item);
                }
            }
            "diktum" => {
                let item = strip_diktum_prefix(trimmed);
                if !item.is_empty()
                    && !item
                        .to_uppercase()
                        .starts_with("KEPUTUSAN PEMIMPIN BADAN LAYANAN")
                {
                    diktum.push(item);
                }
            }
            _ => {}
        }
    }
    Ok(json!({
        "tentang": tentang,
        "menimbang": menimbang.join("\n"),
        "mengingat": mengingat.join("\n"),
        "diktum": diktum.join("\n")
    }))
}

fn create_typed_blob(win: &web_sys::Window, part: &JsValue, mime: &str) -> Option<web_sys::Blob> {
    let win_val: JsValue = win.clone().into();
    let blob_ctor = js_sys::Reflect::get(&win_val, &JsValue::from_str("Blob"))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let parts = js_sys::Array::of1(part);
    let opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&opts, &JsValue::from_str("type"), &JsValue::from_str(mime));
    let args = js_sys::Array::of2(&parts, &opts);
    js_sys::Reflect::construct(&blob_ctor, &args)
        .ok()?
        .dyn_into::<web_sys::Blob>()
        .ok()
}

pub fn download_docx_bytes(filename: &str, bytes: &[u8]) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let Some(doc) = win.document() else {
        return;
    };
    let u8_arr = js_sys::Uint8Array::from(bytes);
    let blob = create_typed_blob(
        &win,
        &u8_arr.clone().into(),
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    )
    .or_else(|| web_sys::Blob::new_with_u8_array_sequence(&js_sys::Array::of1(&u8_arr)).ok());
    let Some(blob) = blob else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    if let Ok(el) = doc.create_element("a")
        && let Ok(a) = el.dyn_into::<web_sys::HtmlAnchorElement>()
    {
        a.set_href(&url);
        a.set_download(filename);
        a.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

pub fn download_word_doc(filename: &str, content: &str) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let Some(doc) = win.document() else {
        return;
    };
    let parts = js_sys::Array::of1(&JsValue::from_str(content));
    let Ok(blob) = web_sys::Blob::new_with_str_sequence(&parts) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    if let Ok(el) = doc.create_element("a")
        && let Ok(a) = el.dyn_into::<web_sys::HtmlAnchorElement>()
    {
        a.set_href(&url);
        a.set_download(filename);
        a.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

fn call_js_method(target: &JsValue, name: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let prop = js_sys::Reflect::get(target, &JsValue::from_str(name))?;
    let func = prop
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str("missing method"))?;
    match args.len() {
        0 => func.call0(target),
        1 => func.call1(target, &args[0]),
        2 => func.call2(target, &args[0], &args[1]),
        _ => Err(JsValue::from_str("too many args")),
    }
}

pub fn open_print_pdf(html: &str) -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    let Some(blob) = create_typed_blob(&win, &JsValue::from_str(html), "text/html;charset=utf-8")
    else {
        return false;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return false;
    };
    let Ok(Some(popup)) = win.open_with_url_and_target(&url, "_blank") else {
        let _ = web_sys::Url::revoke_object_url(&url);
        return false;
    };
    let popup_val: JsValue = popup.into();

    let printed = Rc::new(Cell::new(false));
    let on_load_printed = Rc::clone(&printed);
    let on_load_popup = popup_val.clone();
    let on_load = Closure::once_into_js(move |_ev: JsValue| {
        if !on_load_printed.get() {
            on_load_printed.set(true);
            let _ = call_js_method(&on_load_popup, "focus", &[]);
            let _ = call_js_method(&on_load_popup, "print", &[]);
        }
    });
    let _ = call_js_method(
        &popup_val,
        "addEventListener",
        &[JsValue::from_str("load"), on_load],
    );

    let on_timer = Closure::once_into_js(move || {
        if !printed.get() {
            printed.set(true);
            let _ = call_js_method(&popup_val, "focus", &[]);
            let _ = call_js_method(&popup_val, "print", &[]);
        }
    });
    if let Some(cb) = on_timer.dyn_ref::<js_sys::Function>() {
        let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(cb, 450);
    }

    let revoke_url = url.clone();
    let on_revoke = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&revoke_url);
    });
    if let Some(cb) = on_revoke.dyn_ref::<js_sys::Function>() {
        let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(cb, 60_000);
    }
    true
}

pub fn download_csv(filename: &str, headers: &[&str], rows: &[Vec<String>]) {
    let mut out = String::new();
    out.push_str(&headers.join(","));
    out.push('\n');
    for row in rows {
        let escaped: Vec<String> = row
            .iter()
            .map(|c| format!("\"{}\"", c.replace('"', "\"\"")))
            .collect();
        out.push_str(&escaped.join(","));
        out.push('\n');
    }
    download_word_doc(filename, &out);
}
