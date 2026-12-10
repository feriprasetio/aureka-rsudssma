# Structured workspace and tabular migration batch

- Structured, bounded local forms for Clinical Pathway metrics, incident grading, and twelve-month weighted manual SPM ratios reuse the previously verified engines.
- Active Excel clipboard workflow: tab-delimited parsing, exact normalized headers, duplicate/unknown header rejection, configured materiality, physical header/occurrence mapping, timeout-only batch reduction, and Indonesian CSV escaping. Governed string/number metadata fixtures are compared against the pinned source. No arbitrary JavaScript coercion, native XLSX parser, file writes or source uploads.
- Browser import form validates synthetic pasted cells and downloads only aggregate validation counts as a neutralized CSV. It does not accept or persist actual records. The fixed example headers are illustrative, not an approved unit mapping.
- No authentication UI, live business records or deployment. This is a partial migration, not full workflow parity.
