# Import and clinical contract batch

- Workbook row materiality: only configured fields and observations establish a row; Excel errors and blank values do not create records; zero and false remain valid observed values. JSON cell representation only; native date cell conversion and XLSX reading/writing remain pending.
- Profile version selection and comparison: already-authorized catalog rows only, matching code/unit/year, duplicate detection, structured metadata comparison. Normal governed JSON numbers/strings; arbitrary JS coercion and exotic values are not guaranteed.
- Clinical cost linkage, clinical event summary, clinical journey and risk-effectiveness aggregate validators: validate exact scope, expected basis, counts, privacy-related cohort minima and internal consistency. No database reader, persistence, record matching, named data authorization, resource-level permissions or clinical decision making.
- All fixture inputs are synthetic. These checks do not establish production readiness or complete migration of the original workflows.
