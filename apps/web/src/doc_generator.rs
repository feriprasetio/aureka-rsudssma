//! On-Demand Document Generator & Client-Side DOCX Parser for RSUD SSMA SPO & SK BLUD.
//! Zero binary storage in Neon: builds official A4 Word/Print-PDF on-the-fly and parses .docx in WASM.
use serde_json::{Value, json};
use web_sys::wasm_bindgen::{JsCast, JsValue};

const RSUD_GREEN_LOGO_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 80" width="68" height="68" aria-label="Logo RSUD SSMA"><circle cx="40" cy="40" r="37" fill="#1E6B63" stroke="#D4AF37" stroke-width="3"/><circle cx="40" cy="40" r="30" fill="none" stroke="#FFFFFF" stroke-width="1.5" opacity="0.85"/><path d="M34 20h12v14h14v12H46v14H34V46H20V34h14z" fill="#FFFFFF"/><circle cx="40" cy="40" r="5" fill="#D4AF37"/></svg>"##;

const PEMKOT_PONTIANAK_LOGO_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 92" width="70" height="80" aria-label="Logo Pemerintah Kota Pontianak"><path d="M40 4 L72 16 V48 C72 68 56 82 40 88 C24 82 8 68 8 48 V16 Z" fill="#1E56A0" stroke="#D4AF37" stroke-width="3.5"/><path d="M40 10 L66 20 V47 C66 64 53 76 40 81 C27 76 14 64 14 47 V20 Z" fill="#0F3D7A" stroke="#F8FAFC" stroke-width="1"/><polygon points="40,15 43,23 51,23 44.5,28 47,36 40,31 33,36 35.5,28 29,23 37,23" fill="#FACC15"/><rect x="37" y="38" width="6" height="22" fill="#FFFFFF"/><circle cx="40" cy="46" r="7" fill="none" stroke="#FACC15" stroke-width="2"/><path d="M20 63 Q30 57 40 63 T60 63" fill="none" stroke="#38BDF8" stroke-width="2.5"/><path d="M22 69 Q31 64 40 69 T58 69" fill="none" stroke="#FACC15" stroke-width="2"/></svg>"##;

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn format_tanggal_id(raw: &str) -> String {
    let trimmed = raw.trim();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() == 3 {
        let year = parts[0];
        let month_idx: usize = parts[1].parse().unwrap_or(0);
        let day: u32 = parts[2].parse().unwrap_or(0);
        let months = [
            "",
            "Januari",
            "Februari",
            "Maret",
            "April",
            "Mei",
            "Juni",
            "Juli",
            "Agustus",
            "September",
            "Oktober",
            "November",
            "Desember",
        ];
        if (1..=12).contains(&month_idx) && (1..=31).contains(&day) {
            return format!("{day} {} {year}", months[month_idx]);
        }
    }
    if trimmed.is_empty() {
        "—".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn render_spo_a4_html(doc: &Value, director_name: &str, director_nip: &str) -> String {
    let judul = esc_html(
        doc["judul"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("JUDUL STANDAR PROSEDUR OPERASIONAL"),
    );
    let nomor = esc_html(
        doc["nomor_dokumen"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("XX / UPT RSUD-SSMA / SPO / 2026"),
    );
    let revisi = esc_html(doc["no_revisi"].as_str().unwrap_or("00"));
    let terbit = esc_html(&format_tanggal_id(
        doc["tanggal_terbit"].as_str().unwrap_or(""),
    ));
    let pengertian = esc_html(
        doc["pengertian"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("—"),
    );
    let tujuan = esc_html(
        doc["tujuan"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("—"),
    );
    let kebijakan = esc_html(
        doc["kebijakan"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("—"),
    );
    let steps = doc["prosedur_steps"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    v.as_str().map(|s| {
                        format!(
                            "<tr><td style=\"border:0;padding:2px 6px 2px 0;width:24px;vertical-align:top\">{}.</td><td style=\"border:0;padding:2px 0;text-align:justify\">{}</td></tr>",
                            i + 1,
                            esc_html(s)
                        )
                    })
                })
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();
    let steps_html = if steps.is_empty() {
        "—".to_string()
    } else {
        format!("<table style=\"width:100%;border-collapse:collapse\">{steps}</table>")
    };
    let units = doc["unit_terkait"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(esc_html)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Seluruh Unit Terkait".to_string());

    format!(
        r#"<!DOCTYPE html><html lang="id"><head><meta charset="utf-8"><title>SPO - {judul}</title>
<style>
@page {{ size: A4 portrait; margin: 15mm; }}
body {{ font-family: Calibri, Arial, Helvetica, sans-serif; font-size: 11pt; line-height: 1.4; color: #000000; background: #ffffff; margin: 0; padding: 28px 32px; }}
</style></head><body>
<table style="width:100%;border-collapse:collapse;table-layout:fixed;border:1px solid #000">
  <tr>
    <td rowspan="2" style="width:26%;border:1px solid #000;padding:8px;text-align:center;vertical-align:middle;font-size:9pt">
      <div style="font-weight:bold;margin-bottom:4px">UPT RSUD Sultan Syarif Mohamad Alkadrie</div>
      <div style="margin:4px 0">{logo}</div>
      <div style="font-style:italic;font-size:8.5pt;margin-top:4px">Kepuasan anda Prioritas kami</div>
    </td>
    <td colspan="3" style="border:1px solid #000;padding:10px 8px;text-align:center;vertical-align:middle;font-weight:bold;font-size:12pt">{judul}</td>
  </tr>
  <tr>
    <td style="width:32%;border:1px solid #000;padding:6px 8px;vertical-align:top">No. Dokumentasi :<br><strong>{nomor}</strong></td>
    <td style="width:20%;border:1px solid #000;padding:6px 8px;vertical-align:top">No. Revisi :<br><strong>{revisi}</strong></td>
    <td style="width:22%;border:1px solid #000;padding:6px 8px;vertical-align:top">Halaman :<br><strong>1 / 1</strong></td>
  </tr>
  <tr>
    <td style="border:1px solid #000;padding:8px;text-align:center;vertical-align:middle;font-weight:bold">STANDAR PROSEDUR<br>OPERASIONAL</td>
    <td style="border:1px solid #000;padding:8px;text-align:center;vertical-align:middle">Tanggal terbit :<br><strong>{terbit}</strong></td>
    <td colspan="2" style="border:1px solid #000;padding:8px;text-align:center;vertical-align:top">
      <div>Direktur,</div>
      <div style="height:56px"></div>
      <div style="font-weight:bold;text-decoration:underline">{dir_name}</div>
      <div>NIP. {dir_nip}</div>
    </td>
  </tr>
  <tr>
    <td style="border:1px solid #000;padding:8px;text-align:center;vertical-align:top;font-weight:bold">PENGERTIAN</td>
    <td colspan="3" style="border:1px solid #000;padding:8px;text-align:justify;vertical-align:top">{pengertian}</td>
  </tr>
  <tr>
    <td style="border:1px solid #000;padding:8px;text-align:center;vertical-align:top;font-weight:bold">TUJUAN</td>
    <td colspan="3" style="border:1px solid #000;padding:8px;text-align:justify;vertical-align:top">{tujuan}</td>
  </tr>
  <tr>
    <td style="border:1px solid #000;padding:8px;text-align:center;vertical-align:top;font-weight:bold">KEBIJAKAN</td>
    <td colspan="3" style="border:1px solid #000;padding:8px;text-align:justify;vertical-align:top">{kebijakan}</td>
  </tr>
  <tr>
    <td style="border:1px solid #000;padding:8px;text-align:center;vertical-align:top;font-weight:bold">PROSEDUR</td>
    <td colspan="3" style="border:1px solid #000;padding:8px;vertical-align:top">{steps_html}</td>
  </tr>
  <tr>
    <td style="border:1px solid #000;padding:8px;text-align:center;vertical-align:top;font-weight:bold">UNIT TERKAIT</td>
    <td colspan="3" style="border:1px solid #000;padding:8px;vertical-align:top">{units}</td>
  </tr>
</table>
</body></html>"#,
        logo = RSUD_GREEN_LOGO_SVG,
        judul = judul,
        nomor = nomor,
        revisi = revisi,
        terbit = terbit,
        dir_name = esc_html(director_name),
        dir_nip = esc_html(director_nip),
        pengertian = pengertian,
        tujuan = tujuan,
        kebijakan = kebijakan,
        steps_html = steps_html,
        units = units,
    )
}

pub fn render_sk_blud_html(doc: &Value, director_plain: &str) -> String {
    let nomor = esc_html(
        doc["nomor_sk"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("XX / UPT RSUD-PTK / TAHUN 2026"),
    );
    let tentang = esc_html(
        &doc["tentang"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("JUDUL SURAT KEPUTUSAN")
            .to_uppercase(),
    );
    let tanggal = esc_html(&format_tanggal_id(
        doc["tanggal_penetapan"].as_str().unwrap_or(""),
    ));
    let menimbang = doc["menimbang"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    let letter = (b'a' + (i as u8 % 26)) as char;
                    v.as_str().map(|s| {
                        format!(
                            "<tr><td style=\"width:24px;vertical-align:top;padding-bottom:4px\">{letter}.</td><td style=\"text-align:justify;padding-bottom:4px\">{}</td></tr>",
                            esc_html(s)
                        )
                    })
                })
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();

    let mengingat = doc["mengingat"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    v.as_str().map(|s| {
                        format!(
                            "<tr><td style=\"width:24px;vertical-align:top;padding-bottom:4px\">{}.</td><td style=\"text-align:justify;padding-bottom:4px\">{}</td></tr>",
                            i + 1,
                            esc_html(s)
                        )
                    })
                })
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();

    let diktum_labels = [
        "KESATU",
        "KEDUA",
        "KETIGA",
        "KEEMPAT",
        "KELIMA",
        "KEENAM",
        "KETUJUH",
        "KEDELAPAN",
    ];
    let diktum = doc["diktum"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    let lbl = diktum_labels.get(i).copied().unwrap_or("DIKTUM");
                    v.as_str().map(|s| {
                        format!(
                            "<tr><td style=\"width:120px;vertical-align:top;font-weight:bold;padding-top:6px\">{lbl}</td><td style=\"width:14px;vertical-align:top;padding-top:6px\">:</td><td style=\"text-align:justify;padding-top:6px\">{}</td></tr>",
                            esc_html(s)
                        )
                    })
                })
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();

    let has_lamp = doc["has_lampiran"].as_bool().unwrap_or(false);
    let lamp_rows = doc["lampiran_rows"].as_array().cloned().unwrap_or_default();
    let lampiran_html = if has_lamp && !lamp_rows.is_empty() {
        let ljudul = esc_html(doc["lampiran_judul"].as_str().unwrap_or("SUSUNAN TIM"));
        let trs = lamp_rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                format!(
                    "<tr><td style=\"border:1px solid #000;padding:6px;text-align:center\">{}</td><td style=\"border:1px solid #000;padding:6px\">{}</td><td style=\"border:1px solid #000;padding:6px\">{}</td></tr>",
                    i + 1,
                    esc_html(r["peran"].as_str().unwrap_or("—")),
                    esc_html(r["nama"].as_str().unwrap_or("—"))
                )
            })
            .collect::<Vec<_>>()
            .join("");
        format!(
            r#"<div style="page-break-before:always;margin-top:32px;padding-top:20px;border-top:1px dashed #cbd5e1">
  <div style="margin-left:46%;font-size:10.5pt;margin-bottom:18px">
    <div><strong>LAMPIRAN</strong></div>
    <div>KEPUTUSAN PEMIMPIN BADAN LAYANAN UMUM DAERAH</div>
    <div>UPT RSUD SULTAN SYARIF MOHAMAD ALKADRIE KOTA PONTIANAK</div>
    <div>NOMOR {nomor}</div>
    <div>TENTANG {tentang}</div>
  </div>
  <div style="text-align:center;font-weight:bold;margin:14px 0">{ljudul}</div>
  <table style="width:100%;border-collapse:collapse;font-size:10.5pt">
    <thead><tr><th style="border:1px solid #000;padding:6px;width:44px">No</th><th style="border:1px solid #000;padding:6px">Jabatan / Peran</th><th style="border:1px solid #000;padding:6px">Nama</th></tr></thead>
    <tbody>{trs}</tbody>
  </table>
</div>"#
        )
    } else {
        String::new()
    };

    format!(
        r#"<!DOCTYPE html><html lang="id"><head><meta charset="utf-8"><title>SK - {tentang}</title>
<style>
@page {{ size: A4 portrait; margin: 20mm; }}
body {{ font-family: "Bookman Old Style", Georgia, serif; font-size: 11pt; line-height: 1.38; color: #000000; background: #ffffff; margin: 0; padding: 32px 36px; }}
</style></head><body>
<table style="width:100%;border-collapse:collapse;margin-bottom:4px">
  <tr>
    <td style="width:82px;vertical-align:middle;text-align:center">{logo}</td>
    <td style="text-align:center;vertical-align:middle">
      <div style="font-size:13pt;font-weight:bold">PEMERINTAH KOTA PONTIANAK</div>
      <div style="font-size:15pt;font-weight:bold">DINAS KESEHATAN</div>
      <div style="font-size:13pt;font-weight:bold">UPT RSUD SULTAN SYARIF MOHAMAD ALKADRIE</div>
      <div style="font-size:9pt">Jalan Komodor Yos Sudarso Pontianak, Kalimantan Barat 78113 · Telp. (0561) 8128963</div>
      <div style="font-size:9pt">Laman https://rsudssma.pontianak.go.id E-mail : rsud.ssma@pontianak.go.id</div>
    </td>
  </tr>
</table>
<div style="border-bottom:3px solid #000;margin-bottom:2px"></div>
<div style="border-bottom:1px solid #000;margin-bottom:16px"></div>

<div style="text-align:center;font-weight:bold;margin-bottom:14px">
  <div>KEPUTUSAN PEMIMPIN BADAN LAYANAN UMUM DAERAH</div>
  <div>UNIT PELAKSANA TEKNIS RUMAH SAKIT UMUM DAERAH</div>
  <div>SULTAN SYARIF MOHAMAD ALKADRIE KOTA PONTIANAK</div>
  <div style="margin-top:8px">NOMOR {nomor}</div>
  <div style="margin-top:8px">TENTANG</div>
  <div style="margin-top:4px">{tentang}</div>
</div>
<p style="text-align:center;font-weight:bold;margin-bottom:14px">PEMIMPIN BADAN LAYANAN UMUM DAERAH UNIT PELAKSANA TEKNIS RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE KOTA PONTIANAK,</p>
<table style="width:100%;border-collapse:collapse;margin-bottom:10px">
  <tr><td style="width:120px;vertical-align:top;font-weight:bold">Menimbang</td><td style="width:14px;vertical-align:top">:</td><td><table style="width:100%;border-collapse:collapse">{menimbang}</table></td></tr>
</table>
<table style="width:100%;border-collapse:collapse;margin-bottom:10px">
  <tr><td style="width:120px;vertical-align:top;font-weight:bold">Mengingat</td><td style="width:14px;vertical-align:top">:</td><td><table style="width:100%;border-collapse:collapse">{mengingat}</table></td></tr>
</table>
<div style="text-align:center;font-weight:bold;margin:12px 0">MEMUTUSKAN</div>
<table style="width:100%;border-collapse:collapse;margin-bottom:12px">
  <tr><td style="width:120px;vertical-align:top;font-weight:bold">Menetapkan</td><td style="width:14px;vertical-align:top">:</td><td style="font-weight:bold;text-align:justify">{tentang}</td></tr>
  {diktum}
</table>
<div style="margin-left:50%;margin-top:24px">
  <div>Ditetapkan di Pontianak</div>
  <div>Pada tanggal {tanggal}</div>
  <div style="font-weight:bold;margin-top:8px">PEMIMPIN BADAN LAYANAN UMUM DAERAH UNIT PELAKSANA TEKNIS RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE KOTA PONTIANAK,</div>
  <div style="height:64px"></div>
  <div style="font-weight:bold">{dir_plain}</div>
</div>
{lampiran_html}
</body></html>"#,
        logo = PEMKOT_PONTIANAK_LOGO_SVG,
        nomor = nomor,
        tentang = tentang,
        menimbang = menimbang,
        mengingat = mengingat,
        diktum = diktum,
        tanggal = tanggal,
        dir_plain = esc_html(&director_plain.to_uppercase()),
        lampiran_html = lampiran_html,
    )
}

/// Client-side `.docx` / Word-XML text extractor (zero external crate, zero binary stored in Neon).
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
                            .replace("&quot;", "\""),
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
            "prosedur" => prosedur.push(l.clone()),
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
        if up.starts_with("MEMUTUSKAN") || up.starts_with("KESATU") {
            section = "diktum";
            if up.starts_with("KESATU") {
                diktum.push(l.clone());
            }
            continue;
        }
        if up.starts_with("DITETAPKAN DI") {
            break;
        }
        match section {
            "tentang" => {
                if tentang.is_empty() {
                    tentang = l.clone();
                }
            }
            "menimbang" => menimbang.push(l.clone()),
            "mengingat" => mengingat.push(l.clone()),
            "diktum" => diktum.push(l.clone()),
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

pub fn download_word_doc(filename: &str, html: &str) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let Some(doc) = win.document() else {
        return;
    };
    let parts = js_sys::Array::of1(&JsValue::from_str(html));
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

pub fn open_print_pdf(html: &str) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let printable = format!(
        "{html}<script>window.addEventListener('load',()=>setTimeout(()=>window.print(),180));</script>"
    );
    let parts = js_sys::Array::of1(&JsValue::from_str(&printable));
    let Ok(blob) = web_sys::Blob::new_with_str_sequence(&parts) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    let _ = win.open_with_url_and_target(&url, "_blank");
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
