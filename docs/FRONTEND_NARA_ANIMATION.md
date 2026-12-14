# NARA AI Tengkawang — character and motion

The new character replaces the original orangutan GLB. It is a procedural interpretation of the approved Tengkawang concept, not an exact reconstruction of its high-detail concept rendering. It uses an original botanical seed head, winged sepals, leaf, medical coat, glasses and AUREKA ID badge. Regenerate with `node scripts/generate-nara-tengkawang.mjs`.

The SVG portrait remains available without loading 3D. Expanded GLB uses six validated clips at a maximum eight updates per second. Contextual activity selects idle, reading, drafting or local draft acknowledgement; no inference status is simulated. User can select a clip, scrub, orbit, pause or return to automatic activity. Playback respects reduced motion, the application's motion setting and hidden document state. The existing renderer is CPU projection, not a GPU/PBR renderer. No medical credentials are implied.

Hosted NARA currently offers local guidance; model/provider and operational chat are separate integrations and are not represented as working by this change. No backend, database or Cloudflare deployment changes.
