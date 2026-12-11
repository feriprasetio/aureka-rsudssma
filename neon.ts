import { defineConfig } from "@neon/config/v1";

// Existing Auth declaration retained. Use a targeted Functions deploy while
// Auth provisioning is blocked; do not cut over auth or enable jobs prematurely.
export default defineConfig({
  auth: true,
  aiGateway: true,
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
        NARA_MODEL: { value: process.env.NARA_MODEL, required: true },
        NARA_ENABLED: process.env.NARA_ENABLED === "1" ? "1" : "0",
      },
    },
  },
  triggers: {
    "pmkp-daily": { type: "schedule", function: "pmkpreport", cron: "5 17 * * *", functionPath: "/cron", enabled: false },
  },
});
