# R2 authorization candidate (not production-enabled)

This module implements an operation-specific decision contract for the four private legacy storage areas. Policy facts derive from the source Storage RLS catalog and helper functions, with stricter fail-closed requirements: valid server session, active identity and role, completed password rotation, server-resolved object ownership/room, active NARA attachment and session, and separately approved deletion. Replacement always creates an immutable new version.

No browser-supplied role, ownership flag, room claim, storage key or retention approval is trustworthy. A future runtime must resolve these facts in a restricted transaction and bind the exact object identity to the authorized metadata. Do not derive ownership from the opaque R2 key. Global meeting and SPO classifications must come from authoritative records. Room assignments must be active; unknown roles and session states must be rejected by the resolver. The pure candidate does not establish any of these facts itself.

Source policy overlap for NARA historically permits owner-only writes through a separate permissive policy. This candidate requires an active attachment/session as well. This is a deliberate tightening, not a claim of exact permissive-policy parity. Validate against UAT before enabling.

Open: persistence and metadata transactions, content inspection/quarantine, bounded streaming, audit and retention implementation, authorization integration for each identity provider, independent backups, and exact release evidence. No live object routes or production permissions are added here.
