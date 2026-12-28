//! On-Demand Document Generator Engine for RSUD SSMA SPO & SK BLUD.
//! Zero binary storage in Neon: builds official A4 DOCX (Word-compatible) & Print-PDF on-the-fly.
use serde_json::Value;
use web_sys::wasm_bindgen::{JsCast, JsValue};

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn render_spo_a4_html(doc: &Value, director_name: &str, director_nip: &str) -> String {
    let judul = esc_html(doc["judul"].as_str().unwrap_or("JUDUL SPO"));
    let nomor = esc_html(
        doc["nomor_dokumen"]
            .as_str()
            .unwrap_or("XX / UPT RSUD-SSMA / SPO / 2026"),
    );
    let revisi = esc_html(doc["no_revisi"].as_str().unwrap_or("00"));
    let terbit = esc_html(doc["tanggal_terbit"].as_str().unwrap_or("—"));
    let pengertian = esc_html(doc["pengertian"].as_str().unwrap_or("—"));
    let tujuan = esc_html(doc["tujuan"].as_str().unwrap_or("—"));
    let kebijakan = esc_html(doc["kebijakan"].as_str().unwrap_or("—"));
    let steps = doc["prosedur_steps"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    v.as_str()
                        .map(|s| format!("<li>{}. {}</li>", i + 1, esc_html(s)))
                })
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();
    let units = doc["unit_terkait"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(esc_html)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_else(|| "Seluruh Unit Terkait".to_string());

    format!(
        r#"<!DOCTYPE html><html lang="id"><head><meta charset="utf-8"><title>SPO - {judul}</title>
<style>
@page {{ size: A4 portrait; margin: 15mm; }}
body {{ font-family: Arial, Helvetica, sans-serif; font-size: 11pt; color: #000; margin: 0; }}
table {{ width: 100%; border-collapse: collapse; table-layout: fixed; }}
td, th {{ border: 1px solid #000; padding: 6px 8px; vertical-align: top; }}
</style></head><body>
<table>
  <tr>
    <td rowspan="2" style="width:28%;text-align:center;font-size:9pt">
      <div style="font-weight:bold">UPT RSUD Sultan Syarif Mohamad Alkadrie</div>
      <div style="display:inline-block;width:44px;height:44px;border-radius:50%;background:#1E6B63;color:#fff;line-height:44px;font-weight:bold;font-size:14px;margin:4px 0">RSUD</div>
      <div style="font-style:italic;font-size:8.5pt">Kepuasan anda Prioritas kami</div>
    </td>
    <td colspan="3" style="text-align:center;vertical-align:middle;font-weight:bold;font-size:12pt">{judul}</td>
  </tr>
  <tr>
    <td style="width:30%">No. Dokumentasi :<br><strong>{nomor}</strong></td>
    <td style="width:20%">No. Revisi :<br><strong>{revisi}</strong></td>
    <td style="width:22%">Halaman :<br><strong>1 / 1</strong></td>
  </tr>
  <tr>
    <td style="text-align:center;vertical-align:middle;font-weight:bold">STANDAR PROSEDUR<br>OPERASIONAL</td>
    <td>Tanggal terbit :<br><strong>{terbit}</strong></td>
    <td colspan="2" style="text-align:center">
      <div>Direktur,</div>
      <div style="height:54px"></div>
      <div style="font-weight:bold;text-decoration:underline">{dir_name}</div>
      <div>NIP. {dir_nip}</div>
    </td>
  </tr>
  <tr><td style="font-weight:bold">PENGERTIAN</td><td colspan="3">{pengertian}</td></tr>
  <tr><td style="font-weight:bold">TUJUAN</td><td colspan="3">{tujuan}</td></tr>
  <tr><td style="font-weight:bold">KEBIJAKAN</td><td colspan="3">{kebijakan}</td></tr>
  <tr><td style="font-weight:bold">PROSEDUR</td><td colspan="3"><ol style="margin:0;padding-left:16px;list-style:none">{steps}</ol></td></tr>
  <tr><td style="font-weight:bold">UNIT TERKAIT</td><td colspan="3">{units}</td></tr>
</table>
</body></html>"#,
        judul = judul,
        nomor = nomor,
        revisi = revisi,
        terbit = terbit,
        dir_name = esc_html(director_name),
        dir_nip = esc_html(director_nip),
        pengertian = pengertian,
        tujuan = tujuan,
        kebijakan = kebijakan,
        steps = steps,
        units = units,
    )
}

pub fn render_sk_blud_html(doc: &Value, director_plain: &str) -> String {
    let nomor = esc_html(
        doc["nomor_sk"]
            .as_str()
            .unwrap_or("XX / UPT RSUD-PTK / TAHUN 2026"),
    );
    let tentang = esc_html(
        &doc["tentang"]
            .as_str()
            .unwrap_or("JUDUL SURAT KEPUTUSAN")
            .to_uppercase(),
    );
    let tanggal = esc_html(doc["tanggal_penetapan"].as_str().unwrap_or("—"));
    let menimbang = doc["menimbang"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    let letter = (b'a' + (i as u8 % 26)) as char;
                    v.as_str().map(|s| {
                        format!(
                            "<tr><td style=\"width:24px;vertical-align:top\">{letter}.</td><td style=\"text-align:justify\">{}</td></tr>",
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
                            "<tr><td style=\"width:24px;vertical-align:top\">{}.</td><td style=\"text-align:justify\">{}</td></tr>",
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
                            "<tr><td style=\"width:120px;vertical-align:top;font-weight:bold\">{lbl}</td><td style=\"width:14px;vertical-align:top\">:</td><td style=\"text-align:justify\">{}</td></tr>",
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
            r#"<div style="page-break-before:always">
  <div style="margin-left:48%;font-size:10.5pt;margin-bottom:18px">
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
body {{ font-family: "Bookman Old Style", Georgia, serif; font-size: 11pt; line-height: 1.45; color: #000; margin: 0; }}
</style></head><body>
<div style="display:flex;align-items:center;border-bottom:3px double #000;padding-bottom:8px;margin-bottom:14px">
  <div style="width:64px;height:64px;border:2px solid #1E56A0;border-radius:8px;display:flex;align-items:center;justify-content:center;font-size:9pt;font-weight:bold;text-align:center;margin-right:12px;color:#1E56A0">PEMKOT<br>PTK</div>
  <div style="flex:1;text-align:center">
    <div style="font-size:12pt">PEMERINTAH KOTA PONTIANAK</div>
    <div style="font-size:12pt">DINAS KESEHATAN</div>
    <div style="font-size:13pt;font-weight:bold">UPT RSUD SULTAN SYARIF MOHAMAD ALKADRIE</div>
    <div style="font-size:9pt">Jalan Komodor Yos Sudarso Pontianak, Kalimantan Barat 78113 · Telp. (0561) 8128963</div>
    <div style="font-size:9pt">Laman https://rsudssma.pontianak.go.id E-mail : rsud.ssma@pontianak.go.id</div>
  </div>
</div>
<div style="text-align:center;font-weight:bold;margin-bottom:12px">
  <div>KEPUTUSAN PEMIMPIN BADAN LAYANAN UMUM DAERAH</div>
  <div>UNIT PELAKSANA TEKNIS RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE KOTA PONTIANAK</div>
  <div style="margin-top:6px">NOMOR {nomor}</div>
  <div style="margin-top:6px">TENTANG</div>
  <div style="margin-top:4px">{tentang}</div>
</div>
<p style="text-align:center;font-weight:bold">PEMIMPIN BADAN LAYANAN UMUM DAERAH UNIT PELAKSANA TEKNIS RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE KOTA PONTIANAK,</p>
<table style="width:100%;border-collapse:collapse;margin-bottom:8px">
  <tr><td style="width:120px;vertical-align:top;font-weight:bold">Menimbang</td><td style="width:14px;vertical-align:top">:</td><td><table style="width:100%;border-collapse:collapse">{menimbang}</table></td></tr>
</table>
<table style="width:100%;border-collapse:collapse;margin-bottom:8px">
  <tr><td style="width:120px;vertical-align:top;font-weight:bold">Mengingat</td><td style="width:14px;vertical-align:top">:</td><td><table style="width:100%;border-collapse:collapse">{mengingat}</table></td></tr>
</table>
<div style="text-align:center;font-weight:bold;margin:10px 0">MEMUTUSKAN</div>
<table style="width:100%;border-collapse:collapse;margin-bottom:8px">
  <tr><td style="width:120px;vertical-align:top;font-weight:bold">Menetapkan</td><td style="width:14px;vertical-align:top">:</td><td style="font-weight:bold">{tentang}</td></tr>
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
        "{html}<script>window.addEventListener('load',()=>setTimeout(()=>window.print(),150));</script>"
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
