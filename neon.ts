import { defineConfig } from "@neon/config/v1";

// Existing Managed Auth declaration retained. Production Auth is provisioned
// separately; do not alter its database or enable jobs before acceptance.
export default defineConfig({
  auth: true,
  // No AI Gateway declaration: inference does not depend on prepaid credits.
  functions: {
    pmkpreport: {
      name: "AUREKA PMKP Reporting",
      source: "neon-functions/report.mjs",
      env: { PMKP_DATABASE_URL: { value: process.env.PMKP_DATABASE_URL, required: true } },
    },
    naraagent: {
      name: "AUREKA NARA aggregate analysis",
      source: "neon-functions/nara.mjs",
      env: {
        NARA_DATABASE_URL: { value: process.env.NARA_DATABASE_URL, required: true },
        NARA_ORIGIN_SECRET: { value: process.env.NARA_ORIGIN_SECRET, required: true },
        NARA_ENABLED: process.env.NARA_ENABLED === "1" ? "1" : "0",
      },
    },
  },
  triggers: {
    "pmkp-daily": { type: "schedule", function: "pmkpreport", cron: "5 17 * * *", functionPath: "/cron", enabled: false },
  },
});
