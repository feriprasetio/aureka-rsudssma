import { defineConfig } from "@neon/config/v1";

// Provisioning is currently blocked by a Neon API error.
// Do not cut over application authentication until production acceptance gates pass.
export default defineConfig({
  auth: true,
});
