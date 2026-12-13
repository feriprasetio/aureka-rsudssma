# Public landing visual redesign — v4

The preceding monochrome revision was deployed, but the owner's Android screenshot showed a desktop-sized layout with very small text and weak visual hierarchy. The source viewport declaration is present; desktop-site mode or browser zoom remains a possible explanation, not a proven device setting.

Use a dedicated teal hospital identity for public landing even when the stored workspace theme is Minimalis, with light/dark variants. The hero has a restrained tinted surface, no decorative statistics. The four existing tab labels remain; active tab is unmistakable. Cards show only existing code, title, availability and detail action. Responsive layout is one column at narrow widths and on portrait coarse-pointer devices up to 1100 CSS px, two columns on smaller desktop and three on wide desktop. No private workspace theme preference is overwritten. No data, authentication, external asset or database change.

Regression checks verify the visual revision marker, card radius, hero surface, grid column counts, existing data and interactions, no overflow and no new external requests. Existing viewport meta remains intact. Desktop-site browser settings cannot be controlled by the application. Actual device screenshots and exact release checks remain required.
