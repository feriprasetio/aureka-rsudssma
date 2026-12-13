# Hosted local CSV preflight

Expose the already-tested structural CSV inspection on the nine existing import destinations, using the central navigation catalog rather than maintaining a second route list. The component is separate from the unavailable operational workspace and does not enable record writes. The file is held in browser memory, checked locally, never uploaded, and may be cleared explicitly. No new provider or database requests are introduced. No source record values are displayed in the receipt.

Hosted browser regression exercises a deliberately malformed-width synthetic CSV, checks the structural receipt, clears it, and confirms the inspection is absent on the dashboard. This is structural inspection only, not authorized semantic mapping, persistence, or production import.
