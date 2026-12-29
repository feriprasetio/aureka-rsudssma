// AUREKA Native Browser-Engine Excel (.xlsx) & CSV Staff Importer
// Zero external dependencies, 100% CSP 'self' compliant.
// Uses native Web Streams DecompressionStream('deflate-raw') + DataView ZIP reader.
(function (globalScope) {
  "use strict";

  const OUTSOURCING_SHEETS = {
    "TENAGA KEBERSIHAN": { code: "KEB", unit: "Instalasi Kebersihan & Sanitasi", jabatan: "Tenaga Kebersihan" },
    "POS": { code: "POS", unit: "Pelayanan Pasien (POS)", jabatan: "Tenaga Penolong Orang Sakit (POS)" },
    "SUPIR": { code: "SUP", unit: "Transportasi & Ambulans", jabatan: "Pengemudi / Supir" },
    "LAUNDRY": { code: "LND", unit: "Instalasi Laundry & Linen", jabatan: "Tenaga Laundry" },
    "PRAMUSAJI": { code: "PRM", unit: "Instalasi Gizi", jabatan: "Pramusaji" },
    "JURU MASAK": { code: "JRM", unit: "Instalasi Gizi", jabatan: "Juru Masak" },
    "SARPRAS AC": { code: "SAC", unit: "Instalasi Pemeliharaan Sarana (AC)", jabatan: "Teknisi Sarpras AC" },
    "SECURITY": { code: "SEC", unit: "Keamanan & Ketertiban (Security)", jabatan: "Tenaga Keamanan (Security)" },
  };

  const UNIT_NORMALIZE_MAP = [
    ["SEKSI PELAYANAN KEPERAWATAN DAN KEBIDANAN", "Seksi Pelayanan Keperawatan & Kebidanan"],
    ["SEKSI PELAYANAN PENUNJANG MEDIK", "Seksi Pelayanan Penunjang Medik"],
    ["SEKSI PELAYANAN PENUNJANG NON MEDIK", "Seksi Pelayanan Penunjang Non-Medik"],
    ["SEKSI PELAYANAN MEDIK", "Seksi Pelayanan Medik"],
    ["SUB BAGIAN UMUM DAN APARATUR", "Subbag Umum & Aparatur"],
    ["SUB BAGIAN KEUANGAN", "Subbag Keuangan"],
    ["SUB BAGIAN PERENCANAAN", "Subbag Perencanaan"],
    ["SEKSI PEMASARAN DAN HUBUNGAN MASYARAKAT", "Seksi Pemasaran & Humas"],
    ["SEKSI PENGEMBANGAN DAN PENGENDALIAN MUTU", "Seksi Pengembangan & Pengendalian Mutu"],
    ["BIDANG PELAYANAN PENUNJANG MEDIK DAN NON MEDIK", "Bidang Penunjang Medik & Non-Medik"],
    ["BIDANG PENGEMBANGAN, PENGENDALIAN MUTU, PEMASARAN DAN HUBUNGAN MASYARAKAT", "Bidang Pengembangan, Mutu & Humas"],
    ["BIDANG PELAYANAN MEDIK DAN KEPERAWATAN", "Bidang Pelayanan Medik & Keperawatan"],
    ["BAGIAN UMUM", "Bagian Umum"],
  ];

  const MONTHS_ID = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];

  function decodeXmlEntities(str) {
    if (!str) return "";
    return str
      .replace(/&amp;/g, "&")
      .replace(/&lt;/g, "<")
      .replace(/&gt;/g, ">")
      .replace(/&quot;/g, '"')
      .replace(/&apos;/g, "'")
      .replace(/&#x([0-9a-fA-F]+);/g, (_, hex) => String.fromCodePoint(parseInt(hex, 16)))
      .replace(/&#([0-9]+);/g, (_, dec) => String.fromCodePoint(parseInt(dec, 10)));
  }

  function cleanText(v) {
    if (v === null || v === undefined) return "";
    return String(v).replace(/\s+/g, " ").trim();
  }

  function normalizeDisplayName(raw) {
    let s = cleanText(raw);
    if (!s) return "";
    // Fix common typos like "dr.EVA", "drg.PUTRA", "NsTRISNA", "M.Ilyas", "SYF.Weny"
    s = s.replace(/^(drg|dr)\.\s*/i, (_, p) => p.toLowerCase() + ". ");
    s = s.replace(/^Ns\.?\s*([A-Z])/g, "Ns. $1");
    s = s.replace(/,\s*/g, ", ");
    s = s.replace(/\s+/g, " ").trim();
    return s;
  }

  function normalizeTitleCase(raw) {
    const s = cleanText(raw);
    if (!s) return "";
    // Only convert if mostly uppercase
    const letters = s.replace(/[^A-Za-z]/g, "");
    const upper = s.replace(/[^A-Z]/g, "");
    if (!letters || upper.length / letters.length < 0.75) return s;
    const keepUpper = new Set(["UPT", "RSUD", "POS", "AC", "OK", "IGD", "ICU", "CSSD", "SDM", "CLTN", "THL", "PPPK", "PNS", "ASN", "KJ9", "IT", "SIMRS"]);
    const lowerWords = new Set(["dan", "di", "ke", "dari", "pada", "untuk", "yang"]);
    return s
      .split(" ")
      .map((w, idx) => {
        const bare = w.replace(/[().,/-]/g, "").toUpperCase();
        if (keepUpper.has(bare)) return w.toUpperCase();
        const low = w.toLowerCase();
        if (idx > 0 && lowerWords.has(low)) return low;
        return low.replace(/(^|[(\/-])([a-z])/g, (_, pre, ch) => pre + ch.toUpperCase());
      })
      .join(" ");
  }

  function normalizeUnit(rawUnit, jabatan, sheetName) {
    const u = cleanText(rawUnit).toUpperCase();
    if (u) {
      for (const [prefix, clean] of UNIT_NORMALIZE_MAP) {
        if (u.startsWith(prefix)) return clean;
      }
      return normalizeTitleCase(rawUnit);
    }
    const j = cleanText(jabatan).toLowerCase();
    if (j.includes("direktur")) return "Direktorat / Pimpinan RSUD";
    const sUp = cleanText(sheetName).toUpperCase();
    if (OUTSOURCING_SHEETS[sUp]) return OUTSOURCING_SHEETS[sUp].unit;
    if (sUp === "DR TAMU") return "Pelayanan Medik Spesialis (Dokter Tamu)";
    if (sUp === "THL") {
      if (j.includes("perawat") || j.includes("bidan") || j.includes("anestesi")) return "Seksi Pelayanan Keperawatan & Kebidanan";
      if (j.includes("dokter") || j.includes("pelayanan medik")) return "Seksi Pelayanan Medik";
      if (j.includes("apotek") || j.includes("farmasi") || j.includes("laboratorium") || j.includes("cssd") || j.includes("assembling") || j.includes("penunjang medik") || j.includes("elektromedis")) return "Seksi Pelayanan Penunjang Medik";
      if (j.includes("kasir") || j.includes("keuangan")) return "Subbag Keuangan";
      if (j.includes("pemasaran") || j.includes("humas") || j.includes("pengaduan") || j.includes("dokumentasi")) return "Seksi Pemasaran & Humas";
      if (j.includes("pengembangan") || j.includes("mutu")) return "Seksi Pengembangan & Pengendalian Mutu";
      if (j.includes("limbah") || j.includes("jenazah") || j.includes("sarana") || j.includes("parkir")) return "Seksi Pelayanan Penunjang Non-Medik";
      return "RSUD Sultan Syarif Mohamad Alkadrie";
    }
    return "RSUD Sultan Syarif Mohamad Alkadrie";
  }

  function classifyProfession(jabatan, sheetName) {
    const j = cleanText(jabatan).toLowerCase();
    const sUp = cleanText(sheetName).toUpperCase();
    if (sUp === "DR TAMU" || /\bdokter\b|\bspesialis\b/.test(j)) return "Medis";
    if (/\bperawat\b|\bbidan\b|anestesi|terapis gigi/.test(j)) return "Keperawatan & Kebidanan";
    if (/apoteker|farmasi/.test(j)) return "Kefarmasian";
    if (/laboratorium|radiografer|nutrisionis|perekam medis|assembling|fisioterapis|okupasi terapis|terapis wicara|elektromedis|sanitarian|sanitasi|psikolog|epidemiolog|kesehatan kerja|cssd/.test(j)) {
      return "Penunjang Medis";
    }
    if (/direktur|kepala bagian|kepala bidang|kepala sub bagian|kepala seksi|administrator kesehatan|penyuluh kesehatan|penelaah teknis|analis sumber daya manusia/.test(j)) {
      return "Manajemen & Kesehatan Masyarakat";
    }
    if (/kasir|pengadministrasi|pranata komputer|pengolah data|penata layanan|pengelola layanan|penata kelola|pranata sumber daya|admin |pelaksana keuangan|pelaksana pemasaran|pelaksana pengembangan|pelaksana dokumentasi|pengaduan|pelaksana penunjang|pelaksana pelayanan/.test(j)) {
      return "Administrasi & Keuangan";
    }
    return "Operasional & Penunjang Non-Medis";
  }

  function excelSerialToDate(val) {
    if (typeof val === "number" && val > 20000 && val < 70000) {
      const utc = new Date(Math.round((val - 25569) * 86400 * 1000));
      const d = String(utc.getUTCDate()).padStart(2, "0");
      const m = MONTHS_ID[utc.getUTCMonth()] || "";
      return `${d} ${m} ${utc.getUTCFullYear()}`;
    }
    const s = cleanText(val);
    if (!s || s === "-") return "";
    // Convert "02 March 2026" -> "02 Mar 2026"
    const enMap = { january: "Jan", february: "Feb", march: "Mar", april: "Apr", may: "Mei", june: "Jun", july: "Jul", august: "Agu", september: "Sep", october: "Okt", november: "Nov", december: "Des" };
    return s.replace(/\b(January|February|March|April|May|June|July|August|September|October|November|December)\b/i, (m) => enMap[m.toLowerCase()] || m);
  }

  function maskNik(raw) {
    const digits = cleanText(raw).replace(/\D/g, "");
    if (digits.length >= 12) {
      return `${digits.slice(0, 4)}••••••••${digits.slice(-4)}`;
    }
    return "";
  }

  // ---- Pure Browser ZIP Reader (EOCD + Central Directory + DecompressionStream) ----
  async function inflateRaw(bytes) {
    if (typeof DecompressionStream === "undefined") {
      throw new Error("Browser tidak mendukung DecompressionStream untuk membaca file .xlsx.");
    }
    const ds = new DecompressionStream("deflate-raw");
    const writer = ds.writable.getWriter();
    writer.write(bytes);
    writer.close();
    const out = await new Response(ds.readable).arrayBuffer();
    return new Uint8Array(out);
  }

  async function unzipEntries(arrayBuffer) {
    const view = new DataView(arrayBuffer);
    const bytes = new Uint8Array(arrayBuffer);
    // Find End of Central Directory (0x06054b50)
    const minOff = Math.max(0, bytes.length - 65557);
    let eocd = -1;
    for (let i = bytes.length - 22; i >= minOff; i--) {
      if (view.getUint32(i, true) === 0x06054b50) {
        eocd = i;
        break;
      }
    }
    if (eocd < 0) throw new Error("File bukan arsip Excel (.xlsx) yang valid.");

    const totalEntries = view.getUint16(eocd + 10, true);
    const cdOffset = view.getUint32(eocd + 16, true);
    const decoder = new TextDecoder("utf-8");
    const entries = new Map();

    let ptr = cdOffset;
    for (let i = 0; i < totalEntries; i++) {
      if (view.getUint32(ptr, true) !== 0x02014b50) break;
      const method = view.getUint16(ptr + 10, true);
      const compSize = view.getUint32(ptr + 20, true);
      const nameLen = view.getUint16(ptr + 28, true);
      const extraLen = view.getUint16(ptr + 30, true);
      const commentLen = view.getUint16(ptr + 32, true);
      const localHeaderOff = view.getUint32(ptr + 42, true);
      const name = decoder.decode(bytes.subarray(ptr + 46, ptr + 46 + nameLen));
      ptr += 46 + nameLen + extraLen + commentLen;

      if (!name.endsWith(".xml") && !name.endsWith(".rels")) continue;
      if (view.getUint32(localHeaderOff, true) !== 0x04034b50) continue;
      const lNameLen = view.getUint16(localHeaderOff + 26, true);
      const lExtraLen = view.getUint16(localHeaderOff + 28, true);
      const dataStart = localHeaderOff + 30 + lNameLen + lExtraLen;
      const compressed = bytes.subarray(dataStart, dataStart + compSize);

      let rawBytes;
      if (method === 0) rawBytes = compressed;
      else if (method === 8) rawBytes = await inflateRaw(compressed);
      else continue;
      entries.set(name, decoder.decode(rawBytes));
    }
    return entries;
  }

  function colLettersToIndex(letters) {
    let n = 0;
    for (let i = 0; i < letters.length; i++) {
      n = n * 26 + (letters.charCodeAt(i) - 64);
    }
    return n - 1;
  }

  function parseSharedStrings(xml) {
    if (!xml) return [];
    const list = [];
    const siRe = /<si\b[^>]*>([\s\S]*?)<\/si>/g;
    let m;
    while ((m = siRe.exec(xml)) !== null) {
      const inner = m[1];
      let text = "";
      const tRe = /<t(?:\s[^>]*)?>([\s\S]*?)<\/t>/g;
      let tm;
      while ((tm = tRe.exec(inner)) !== null) {
        text += decodeXmlEntities(tm[1]);
      }
      list.push(text);
    }
    return list;
  }

  function parseWorkbookSheets(workbookXml, relsXml) {
    const relMap = new Map();
    const relRe = /<Relationship\b([^>]+)\/?>/g;
    let rm;
    while ((rm = relRe.exec(relsXml || "")) !== null) {
      const attrs = rm[1];
      const id = (attrs.match(/\bId="([^"]+)"/) || [])[1];
      const target = (attrs.match(/\bTarget="([^"]+)"/) || [])[1];
      if (id && target) {
        relMap.set(id, target.replace(/^\/+/, "").startsWith("xl/") ? target.replace(/^\/+/, "") : "xl/" + target.replace(/^\/+/, ""));
      }
    }
    const sheets = [];
    const shRe = /<sheet\b([^>]+)\/?>/g;
    let sm;
    while ((sm = shRe.exec(workbookXml || "")) !== null) {
      const attrs = sm[1];
      const name = decodeXmlEntities((attrs.match(/\bname="([^"]+)"/) || [])[1] || "");
      const rid = (attrs.match(/\br:id="([^"]+)"/) || [])[1];
      const path = relMap.get(rid);
      if (name && path) sheets.push({ name, path });
    }
    return sheets;
  }

  function parseWorksheetRows(sheetXml, sharedStrings) {
    const rows = [];
    const rowRe = /<row\b[^>]*>([\s\S]*?)<\/row>/g;
    let rm;
    while ((rm = rowRe.exec(sheetXml || "")) !== null) {
      const rowXml = rm[1];
      const cells = [];
      const cellRe = /<c\b([^>]*?)(?:\/>|>([\s\S]*?)<\/c>)/g;
      let cm;
      while ((cm = cellRe.exec(rowXml)) !== null) {
        const attrs = cm[1];
        const body = cm[2] || "";
        const ref = (attrs.match(/\br="([A-Z]+)[0-9]+"/) || [])[1];
        const type = (attrs.match(/\bt="([^"]+)"/) || [])[1] || "";
        const colIdx = ref ? colLettersToIndex(ref) : cells.length;
        let val = "";
        if (type === "s") {
          const vMatch = body.match(/<v>([^<]*)<\/v>/);
          const idx = vMatch ? parseInt(vMatch[1], 10) : -1;
          val = idx >= 0 && idx < sharedStrings.length ? sharedStrings[idx] : "";
        } else if (type === "inlineStr") {
          const tMatch = body.match(/<t(?:\s[^>]*)?>([\s\S]*?)<\/t>/);
          val = tMatch ? decodeXmlEntities(tMatch[1]) : "";
        } else if (type === "str") {
          const vMatch = body.match(/<v>([\s\S]*?)<\/v>/);
          val = vMatch ? decodeXmlEntities(vMatch[1]) : "";
        } else {
          const vMatch = body.match(/<v>([^<]*)<\/v>/);
          if (vMatch) {
            const raw = vMatch[1];
            val = raw !== "" && !isNaN(Number(raw)) ? (raw.length >= 15 ? raw : Number(raw)) : raw;
          }
        }
        while (cells.length <= colIdx) cells.push("");
        cells[colIdx] = val;
      }
      if (cells.some((c) => cleanText(c) !== "")) rows.push(cells);
    }
    return rows;
  }

  function detectHeaderAndColumns(rows) {
    for (let i = 0; i < Math.min(rows.length, 12); i++) {
      const row = rows[i];
      const norm = row.map((c) => cleanText(c).toLowerCase());
      // Only consider primary left table up to first empty spacer column after "nama"
      let namaIdx = -1;
      for (let c = 0; c < norm.length; c++) {
        if (norm[c] === "nama" || norm[c] === "nama lengkap" || norm[c] === "nama pegawai") {
          namaIdx = c;
          break;
        }
      }
      if (namaIdx < 0) continue;
      // Stop at first empty column after namaIdx to ignore duplicate side-by-side print tables (e.g., cols E:F)
      let maxCol = norm.length;
      for (let c = namaIdx + 1; c < norm.length; c++) {
        if (!norm[c]) {
          maxCol = c;
          break;
        }
      }
      const cols = { nama: namaIdx, nip: -1, nik: -1, unit: -1, golongan: -1, jabatan: -1, tmt: -1, status: -1, keterangan: -1 };
      for (let c = 0; c < maxCol; c++) {
        const h = norm[c];
        if (!h) continue;
        if (h.includes("nip")) cols.nip = c;
        else if (h.includes("nik")) cols.nik = c;
        else if (h.includes("unit")) cols.unit = c;
        else if (h.includes("golongan") || h.includes("pangkat")) cols.golongan = c;
        else if (h.includes("tmt")) cols.tmt = c;
        else if (h.includes("jabatan")) cols.jabatan = c;
        else if (h.includes("status")) cols.status = c;
        else if (h.includes("keterangan") || h.includes("catatan")) cols.keterangan = c;
      }
      return { headerIdx: i, cols };
    }
    return null;
  }

  function extractSheetRecords(sheetName, rows, sourceYear) {
    const detected = detectHeaderAndColumns(rows);
    if (!detected) return { records: [], warning: `Sheet "${sheetName}" dilewati (header kolom Nama tidak ditemukan).` };

    const { headerIdx, cols } = detected;
    const sUp = cleanText(sheetName).toUpperCase();
    const outInfo = OUTSOURCING_SHEETS[sUp] || null;
    const records = [];
    let seq = 0;

    for (let r = headerIdx + 1; r < rows.length; r++) {
      const row = rows[r];
      const rawName = cleanText(row[cols.nama]);
      if (!rawName) continue;
      const lowerName = rawName.toLowerCase();
      if (lowerName === "nama" || lowerName === "jumlah" || lowerName === "total") continue;

      seq += 1;
      const displayName = normalizeDisplayName(rawName);
      const rawNip = cols.nip >= 0 ? cleanText(row[cols.nip]).replace(/\s+/g, "") : "";
      const rawNik = cols.nik >= 0 ? cleanText(row[cols.nik]).replace(/\s+/g, "") : "";
      const rawUnit = cols.unit >= 0 ? cleanText(row[cols.unit]) : "";
      const rawGol = cols.golongan >= 0 ? cleanText(row[cols.golongan]) : "";
      const rawJab = cols.jabatan >= 0 ? cleanText(row[cols.jabatan]) : "";
      const rawTmt = cols.tmt >= 0 ? excelSerialToDate(row[cols.tmt]) : "";
      const rawStatus = cols.status >= 0 ? cleanText(row[cols.status]) : "";
      const rawKet = cols.keterangan >= 0 ? cleanText(row[cols.keterangan]) : "";

      let staffGroup = rawStatus;
      if (!staffGroup) {
        if (sUp === "THL") staffGroup = "THL";
        else if (sUp === "DR TAMU") staffGroup = "Dokter Tamu";
        else if (outInfo) staffGroup = "Outsourcing";
        else staffGroup = "ASN";
      }

      const positionTitle = normalizeTitleCase(rawJab || (outInfo ? outInfo.jabatan : ""));
      const sourceUnit = normalizeUnit(rawUnit, positionTitle, sheetName);
      const professionGroup = classifyProfession(positionTitle, sheetName);
      const golongan = rawGol === "-" ? "" : rawGol;

      // Deterministic, privacy-safe employee_code
      let employeeCode = "";
      if (rawNip && rawNip !== "-") {
        employeeCode = rawNip;
      } else if (sUp === "THL") {
        employeeCode = `THL-${String(seq).padStart(3, "0")}`;
      } else if (sUp === "DR TAMU") {
        employeeCode = `DTM-${String(seq).padStart(3, "0")}`;
      } else if (outInfo) {
        employeeCode = `OUT-${outInfo.code}-${String(seq).padStart(3, "0")}`;
      } else {
        const slug = sUp.replace(/[^A-Z0-9]+/g, "").slice(0, 4) || "SDM";
        employeeCode = `${slug}-${String(seq).padStart(3, "0")}`;
      }

      const notes = [];
      if (rawNik) {
        const masked = maskNik(rawNik);
        if (masked) notes.push(`NIK: ${masked}`);
      }
      if (rawKet) notes.push(rawKet);

      records.push({
        employee_code: employeeCode,
        display_name: displayName,
        profession_group: professionGroup,
        position_title: positionTitle,
        source_unit: sourceUnit,
        staff_group: staffGroup,
        source_sheet: cleanText(sheetName),
        source_year: sourceYear,
        golongan_pangkat: golongan,
        tmt_jabatan: rawTmt,
        directory_status: "available",
        review_note: notes.join(" · "),
      });
    }
    return { records, warning: null };
  }

  function parseCsvText(csvText, filename) {
    const lines = String(csvText || "").replace(/\r\n/g, "\n").replace(/\r/g, "\n").split("\n").filter((l) => l.trim() !== "");
    if (!lines.length) throw new Error("File CSV kosong.");
    const first = lines[0];
    const sep = (first.match(/;/g) || []).length > (first.match(/,/g) || []).length ? ";" : (first.includes("\t") ? "\t" : ",");
    const rows = lines.map((line) => {
      const out = [];
      let cur = "";
      let inQ = false;
      for (let i = 0; i < line.length; i++) {
        const ch = line[i];
        if (ch === '"') {
          if (inQ && line[i + 1] === '"') { cur += '"'; i++; }
          else inQ = !inQ;
        } else if (ch === sep && !inQ) {
          out.push(cur);
          cur = "";
        } else {
          cur += ch;
        }
      }
      out.push(cur);
      return out;
    });
    const yearMatch = String(filename || "").match(/\b(202[4-9]|203[0-5])\b/);
    const sourceYear = yearMatch ? parseInt(yearMatch[1], 10) : new Date().getFullYear();
    const { records, warning } = extractSheetRecords("CSV", rows, sourceYear);
    return {
      ok: true,
      filename: filename || "data-sdm.csv",
      source_year: sourceYear,
      total_rows: records.length,
      sheets: [{ name: "CSV", count: records.length }],
      rows: records,
      warnings: warning ? [warning] : [],
    };
  }

  async function parseArrayBuffer(arrayBuffer, filename) {
    const fname = String(filename || "data-sdm.xlsx");
    const yearMatch = fname.match(/\b(202[4-9]|203[0-5])\b/);
    const sourceYear = yearMatch ? parseInt(yearMatch[1], 10) : new Date().getFullYear();

    if (/\.csv$|\.tsv$|\.txt$/i.test(fname)) {
      const text = new TextDecoder("utf-8").decode(new Uint8Array(arrayBuffer));
      return parseCsvText(text, fname);
    }

    const entries = await unzipEntries(arrayBuffer);
    const workbookXml = entries.get("xl/workbook.xml");
    const relsXml = entries.get("xl/_rels/workbook.xml.rels");
    if (!workbookXml) throw new Error("Struktur xl/workbook.xml tidak ditemukan pada file .xlsx.");

    const sharedStrings = parseSharedStrings(entries.get("xl/sharedStrings.xml") || "");
    const sheetDefs = parseWorkbookSheets(workbookXml, relsXml);
    if (!sheetDefs.length) throw new Error("Tidak ada sheet yang ditemukan di dalam file .xlsx.");

    const allRows = [];
    const sheetSummaries = [];
    const warnings = [];
    const seenCodes = new Set();

    for (const def of sheetDefs) {
      const xml = entries.get(def.path);
      if (!xml) continue;
      const grid = parseWorksheetRows(xml, sharedStrings);
      const { records, warning } = extractSheetRecords(def.name, grid, sourceYear);
      if (warning) warnings.push(warning);
      let added = 0;
      for (const rec of records) {
        let code = rec.employee_code;
        let dup = 2;
        while (seenCodes.has(code)) {
          code = `${rec.employee_code}-${dup++}`;
        }
        rec.employee_code = code;
        seenCodes.add(code);
        allRows.push(rec);
        added += 1;
      }
      sheetSummaries.push({ name: def.name, count: added });
    }

    return {
      ok: true,
      filename: fname,
      source_year: sourceYear,
      total_rows: allRows.length,
      sheets: sheetSummaries,
      rows: allRows,
      warnings,
    };
  }

  async function parseFile(file) {
    if (!file) throw new Error("Pilih file Excel (.xlsx) atau CSV terlebih dahulu.");
    const buf = await file.arrayBuffer();
    return parseArrayBuffer(buf, file.name);
  }

  async function parseRawSheetToTsv(file) {
    if (!file) throw new Error("Pilih file .xlsx, .csv, atau .tsv terlebih dahulu.");
    const fname = String(file.name || "").toLowerCase();
    if (fname.endsWith(".csv") || fname.endsWith(".tsv") || fname.endsWith(".txt")) {
      return await file.text();
    }
    const buf = await file.arrayBuffer();
    const entries = await unzipEntries(buf);
    const sharedStringsXml = entries.get("xl/sharedStrings.xml") || "";
    const sharedStrings = sharedStringsXml ? parseSharedStrings(sharedStringsXml) : [];
    const wbXml = entries.get("xl/workbook.xml") || "";
    const relsXml = entries.get("xl/_rels/workbook.xml.rels") || "";
    const sheets = parseWorkbookSheets(wbXml, relsXml);
    const firstPath = sheets.length > 0 ? sheets[0].path : "xl/worksheets/sheet1.xml";
    const sheetXml = entries.get(firstPath) || entries.get("xl/worksheets/sheet1.xml") || "";
    if (!sheetXml) throw new Error("Worksheet tidak ditemukan di dalam file .xlsx.");
    const rows = parseWorksheetRows(sheetXml, sharedStrings);
    return rows.map((r) => r.map((c) => String(c || "").replace(/[\t\r\n]+/g, " ")).join("\t")).join("\n");
  }

  const api = { parseFile, parseArrayBuffer, parseCsvText, parseRawSheetToTsv };
  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  } else if (globalScope) {
    globalScope.AurekaStaffImporter = api;
  }
})(typeof window !== "undefined" ? window : globalThis);
