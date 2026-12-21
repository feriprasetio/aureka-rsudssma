"""Construct a minimal XLSX with synthetic cells only, using the stdlib."""
import sys, zipfile
from pathlib import Path

target = Path(sys.argv[1])
target.parent.mkdir(parents=True, exist_ok=True)
ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
pkg = "http://schemas.openxmlformats.org/package/2006/relationships"
ct = "http://schemas.openxmlformats.org/package/2006/content-types"
with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("[Content_Types].xml", f'<Types xmlns="{ct}"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>')
    z.writestr("_rels/.rels", f'<Relationships xmlns="{pkg}"><Relationship Id="rId1" Type="{rel}/officeDocument" Target="xl/workbook.xml"/></Relationships>')
    z.writestr("xl/workbook.xml", f'<workbook xmlns="{ns}" xmlns:r="{rel}"><sheets><sheet name="Logbook" sheetId="1" r:id="rId1"/><sheet name="Profil" sheetId="2" r:id="rId2"/></sheets></workbook>')
    z.writestr("xl/_rels/workbook.xml.rels", f'<Relationships xmlns="{pkg}"><Relationship Id="rId1" Type="{rel}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{rel}/worksheet" Target="worksheets/sheet2.xml"/></Relationships>')
    z.writestr("xl/worksheets/sheet1.xml", f'<worksheet xmlns="{ns}"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Synthetic</t></is></c><c r="B1"><v>0</v></c></row><row r="2"><c r="A2" t="b"><v>0</v></c><c r="B2" t="e"><v>#REF!</v></c></row></sheetData></worksheet>')
    z.writestr("xl/worksheets/sheet2.xml", f'<worksheet xmlns="{ns}"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Example</t></is></c></row></sheetData></worksheet>')

# Optional multi-page worksheet fixture. Preserve the metadata fixture above for CLI tests.
if sys.argv[2:] == ["--tables"]:
    with zipfile.ZipFile(target) as z:
        parts = {key: z.read(key) for key in z.namelist()}
    rows = [
        '<row r="1"><c r="A1" t="inlineStr"><is><t>Ringkasan</t></is></c></row>',
        '<row r="3"><c r="A3" t="inlineStr"><is><t>Kode</t></is></c><c r="C3" t="inlineStr"><is><t>Hasil</t></is></c></row>',
    ]
    for i in range(4, 31):
        label = '&lt;img src=x&gt;' if i == 5 else f'{i-3:03}'
        rows.append(f'<row r="{i}"><c r="A{i}" t="inlineStr"><is><t>{label}</t></is></c><c r="C{i}"><v>{i-4}</v></c></row>')
    parts["xl/worksheets/sheet2.xml"] = f'<worksheet xmlns="{ns}"><sheetData>{"".join(rows)}</sheetData></worksheet>'
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as z:
        for key, body in parts.items():
            z.writestr(key, body)
