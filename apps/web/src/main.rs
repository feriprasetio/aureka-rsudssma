#![forbid(unsafe_code)]

#[cfg(any(test, target_arch = "wasm32"))]
mod actionable_dashboard;

#[cfg(any(test, target_arch = "wasm32"))]
mod risk_workspace;

#[cfg(target_arch = "wasm32")]
mod safety_workspace;

#[cfg(any(test, target_arch = "wasm32"))]
mod patient_aggregate;

#[cfg(target_arch = "wasm32")]
mod patient_patterns;

#[cfg(target_arch = "wasm32")]
mod public_preview;

#[cfg(target_arch = "wasm32")]
mod quality_preview;

#[cfg(any(test, target_arch = "wasm32"))]
mod spm_advisory;

#[cfg(target_arch = "wasm32")]
mod workspace_forms;

#[cfg(target_arch = "wasm32")]
mod workbook_workspace;

#[cfg(any(test, target_arch = "wasm32"))]
mod worksheet;

#[cfg(target_arch = "wasm32")]
mod document_preview;

#[cfg(target_arch = "wasm32")]
mod governance_preview;

#[cfg(target_arch = "wasm32")]
mod secretariat_workspace;

#[cfg(target_arch = "wasm32")]
mod account_workspace;

#[cfg(target_arch = "wasm32")]
mod program_workspace;

#[cfg(target_arch = "wasm32")]
mod workforce_workspace;

#[cfg(target_arch = "wasm32")]
mod legal_workspace;

#[cfg(target_arch = "wasm32")]
mod staging_session;

#[cfg(target_arch = "wasm32")]
mod native_session_client;

#[cfg(target_arch = "wasm32")]
mod public_landing;

#[cfg(target_arch = "wasm32")]
mod branding;

#[cfg(target_arch = "wasm32")]
mod workspace_navigation;

#[cfg(target_arch = "wasm32")]
mod workspace_tools;

#[cfg(target_arch = "wasm32")]
mod adaptive_layout;

#[cfg(target_arch = "wasm32")]
mod empty_workspace;

#[cfg(target_arch = "wasm32")]
mod clinical_workspace;

#[cfg(any(test, target_arch = "wasm32"))]
mod clinical_pathway_advisory;

#[cfg(target_arch = "wasm32")]
mod clinical_audit_workspace;

#[cfg(target_arch = "wasm32")]
mod realcost_workspace;

#[cfg(target_arch = "wasm32")]
mod extended_quality_workspace;

#[cfg(target_arch = "wasm32")]
mod quality_aggregate;

#[cfg(any(test, target_arch = "wasm32"))]
mod quality_catalog;

#[cfg(any(test, target_arch = "wasm32"))]
mod quality_projection;

#[cfg(target_arch = "wasm32")]
mod appearance_settings;

#[cfg(target_arch = "wasm32")]
mod spatial_settings;

#[cfg(target_arch = "wasm32")]
mod insights_workspace;

#[cfg(target_arch = "wasm32")]
mod nara_workspace;

#[cfg(target_arch = "wasm32")]
mod nara_mascot;

#[cfg(target_arch = "wasm32")]
mod quality_review_workspace;

#[cfg(target_arch = "wasm32")]
mod preview {
    use crate::actionable_dashboard::ActionableDashboard;
    use crate::clinical_workspace::{ClinicalWorkspace, diagnosis_slug};
    use crate::patient_aggregate::PatientAggregate;
    use crate::quality_aggregate::QualityAggregate;
    use crate::risk_workspace::RiskWorkspace;
    use crate::workspace_navigation::{
        LEGACY_GROUPS, LEGACY_QUICK_LINKS, active_legacy_href, contextual_sections,
        current_workspace, mobile_dock_module, related_preview,
    };
    use aureka_contracts::Module;
    use aureka_engine::preview::{CALCULATORS, Failure, evaluate_text, example};
    use leptos::prelude::*;

    const THEME_KEY: &str = "aureka-theme";
    const MODE_KEY: &str = "aureka-mode-preference";
    const LEGACY_MODE_KEY: &str = "aureka-mode";

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    fn read_preference(key: &str) -> Option<String> {
        storage()?.get_item(key).ok().flatten()
    }

    fn saved_theme() -> String {
        match read_preference(THEME_KEY).as_deref() {
            Some("minimalis" | "warm-silk") => "minimalis",
            Some("modern" | "velvet-onyx") => "modern",
            _ => "alkadrie",
        }
        .to_owned()
    }

    fn saved_mode() -> String {
        match read_preference(MODE_KEY).as_deref() {
            Some("terang") => "light",
            Some("gelap") => "dark",
            Some("system") => "system",
            _ => match read_preference(THEME_KEY).as_deref() {
                Some("velvet-onyx") => "dark",
                Some("porcelain" | "warm-silk") => "light",
                _ => match read_preference(LEGACY_MODE_KEY).as_deref() {
                    Some("terang") => "light",
                    Some("gelap") => "dark",
                    _ => "system",
                },
            },
        }
        .to_owned()
    }

    fn save_preference(key: &str, value: &str) {
        if let Some(storage) = storage() {
            // A blocked browser store must not prevent the current selection.
            let _ = storage.set_item(key, value);
        }
    }

    fn sample(kind: &str) -> String {
        serde_json::to_string_pretty(&example(kind)).unwrap_or_default()
    }

    // Temporary UI-only release: never establish a session or mount data adapters.
    fn github_dashboard_only() -> bool {
        option_env!("AUREKA_GITHUB_DASHBOARD_ONLY") == Some("1")
            && crate::native_session_client::github_release_location()
    }

    fn browser_hash() -> String {
        let Some(window) = web_sys::window() else {
            return String::new();
        };
        let location = window.location();
        let hash = location.hash().unwrap_or_default();
        if hash == "#landing" || crate::public_landing::is_landing_section(&hash) {
            return hash;
        }
        if github_dashboard_only() {
            if hash.starts_with("#v/") {
                return "#landing-verifikasi".to_owned();
            }
            if hash == "#native-session" || current_workspace(&hash).is_none() {
                return "#landing".to_owned();
            }
        }
        // Public root on hosted origins. Retain isolated loopback laboratory.
        if hash.is_empty() && !crate::staging_session::local_origin() {
            return "#landing".to_owned();
        }
        if hash == "#native-session" {
            return hash;
        }
        // Internal anchors cannot expose the laboratory on a hosted origin.
        if !crate::staging_session::local_origin()
            && current_workspace(&hash).is_none()
            && !hash.starts_with("#v/")
        {
            if crate::native_session_client::production_origin() {
                "#landing".to_owned()
            } else {
                "#/dashboard".to_owned()
            }
        } else {
            hash
        }
    }

    #[component]
    pub fn App() -> impl IntoView {
        let route_hash = RwSignal::new(browser_hash());
        let login = RwSignal::new(None::<aureka_engine::native_session::Login>);
        let account_name = RwSignal::new(String::new());
        let account_notice = RwSignal::new(String::new());
        let account_busy = RwSignal::new(false);
        let dashboard_only = github_dashboard_only();
        if !dashboard_only {
            crate::native_session_client::install_managed_session_listener(
                login,
                account_name,
                account_notice,
                account_busy,
            );
        }
        let production = crate::native_session_client::production_origin();
        let staff_layout = production && !dashboard_only;
        let signed_in = move || {
            login.with(|value| {
                value
                    .as_ref()
                    .is_some_and(|item| !item.session.must_change_password)
            })
        };
        let resolved_route = Memo::new(move |_| current_workspace(&route_hash.get()));
        let route = move || {
            if production && !dashboard_only && !signed_in() {
                None
            } else {
                resolved_route.get()
            }
        };
        let verification_route = move || route_hash.get().starts_with("#v/");
        let landing_route = move || {
            let hash = route_hash.get();
            hash == "#landing" || crate::public_landing::is_landing_section(&hash)
        };
        let native_route = move || {
            !dashboard_only
                && (route_hash.get() == "#native-session"
                    || (production && resolved_route.get().is_some() && !signed_in()))
        };
        let entry_route = move || landing_route() || native_route() || verification_route();
        let active_workspace = move || route().filter(|value| value.module != Module::Home);
        let show_dashboard = move || route().is_some_and(|value| value.module == Module::Home);
        // Keep laboratory state after its first visit, but avoid constructing
        // hundreds of hidden nodes when users open a workspace directly.
        let is_laboratory = |hash: &str| {
            current_workspace(hash).is_none()
                && !hash.starts_with("#v/")
                && !matches!(hash, "#native-session" | "#landing")
                && !crate::public_landing::is_landing_section(hash)
        };
        let lab_visited = RwSignal::new(
            crate::staging_session::local_origin() && is_laboratory(&route_hash.get_untracked()),
        );
        let clinical_search = RwSignal::new(String::new());
        let mobile_menu_open = RwSignal::new(false);
        let dismiss_menu = window_event_listener_untyped("aureka-dismiss-menu", move |_| {
            mobile_menu_open.set(false)
        });
        on_cleanup(move || dismiss_menu.remove());
        let mobile_trigger = NodeRef::<leptos::html::Button>::new();
        let mobile_close = NodeRef::<leptos::html::Button>::new();
        let listener = window_event_listener_untyped("hashchange", move |_| {
            mobile_menu_open.set(false);
            let hash = browser_hash();
            if !current_workspace(&hash).is_some_and(|destination| {
                destination.module == Module::Clinical && destination.section == "audit-pathway"
            }) {
                clinical_search.set(String::new());
            }
            if crate::staging_session::local_origin()
                && is_laboratory(&hash)
                && !lab_visited.get_untracked()
            {
                lab_visited.set(true);
            }
            route_hash.set(hash);
        });
        on_cleanup(move || listener.remove());
        // A lazy-mounted anchor may not exist when the browser processes the
        // hash. Restore only known laboratory anchors after the view renders.
        Effect::new(move |_| {
            let hash = route_hash.get();
            if hash == "#landing" {
                if let Some(window) = web_sys::window() {
                    window.scroll_to_with_x_and_y(0.0, 0.0);
                }
                return;
            }
            if matches!(
                hash.as_str(),
                "#preview"
                    | "#quality-preview"
                    | "#clinical-form"
                    | "#incident-form"
                    | "#spm-form"
                    | "#import-form"
                    | "#workbook-inspector"
                    | "#governance-preview"
                    | "#oppe-preview"
                    | "#staging-session"
                    | "#public-preview"
            ) || crate::public_landing::is_landing_section(&hash)
            {
                leptos::leptos_dom::helpers::request_animation_frame(move || {
                    if browser_hash() == hash
                        && let Some(element) = document().get_element_by_id(&hash[1..])
                    {
                        element.scroll_into_view();
                    }
                });
            }
        });
        let appearance = RwSignal::new(crate::appearance_settings::load());
        Effect::new(move |_| {
            let prefs = appearance.get();
            if let Some(root) = document().document_element() {
                for field in aureka_contracts::appearance::FIELDS {
                    let _ = root.set_attribute(field.attribute, prefs.value(field.key));
                }
                let _ = root.set_attribute("data-motion", prefs.value("motion"));
            }
        });
        let spatial = RwSignal::new(crate::spatial_settings::load());
        let theme = RwSignal::new(saved_theme());
        let mode = RwSignal::new(saved_mode());
        Effect::new(move |_| {
            let theme = theme.get();
            let mode = mode.get();
            if let Some(root) = window().document().and_then(|doc| doc.document_element()) {
                let _ = root.set_attribute("data-theme", &theme);
                let _ = root.set_attribute("data-mode", &mode);
            }
        });
        let storage_listener = window_event_listener(leptos::ev::storage, move |event| {
            if event.storage_area() == storage()
                && matches!(
                    event.key().as_deref(),
                    None | Some(crate::spatial_settings::KEY)
                )
            {
                spatial.set(crate::spatial_settings::load());
            }
            if event.storage_area() == storage()
                && matches!(
                    event.key().as_deref(),
                    None | Some(
                        aureka_contracts::appearance::KEY
                            | aureka_contracts::appearance::LEGACY_SIZE
                            | aureka_contracts::appearance::LEGACY_MOTION
                    )
                )
            {
                appearance.set(crate::appearance_settings::load());
            }
            if event.storage_area() == storage()
                && matches!(
                    event.key().as_deref(),
                    None | Some(THEME_KEY | MODE_KEY | LEGACY_MODE_KEY)
                )
            {
                theme.set(saved_theme());
                mode.set(saved_mode());
            }
        });
        on_cleanup(move || storage_listener.remove());

        let selected = RwSignal::new("sum".to_owned());
        let input = RwSignal::new(if crate::staging_session::local_origin() {
            sample("sum")
        } else {
            String::new()
        });
        let result = RwSignal::new(String::new());
        let error = RwSignal::new(false);
        let main_content = NodeRef::<leptos::html::Main>::new();
        view! {
            <div class="shell legacy-arctic-shell" class:staff-layout=move || staff_layout && !entry_route() data-entry=move || entry_route().to_string() data-theme=move || theme.get() data-mode=move || mode.get()
                data-aureka-text-size=move || appearance.get().value("textSize")
                data-aureka-density=move || appearance.get().value("density")
                data-aureka-table-density=move || appearance.get().value("tableDensity")
                data-aureka-reading-width=move || appearance.get().value("readingWidth")
                data-motion=move || appearance.get().value("motion")
                data-aureka-surface=move || appearance.get().value("surface")
                data-aureka-material=move || appearance.get().value("material")
                data-aureka-contrast=move || appearance.get().value("contrast")
                data-aureka-dividers=move || appearance.get().value("dividers")
                data-aureka-header=move || appearance.get().value("header")
                data-spatial-position=move || spatial.get().position
                data-spatial-mode=move || spatial.get().mode
                data-spatial-dock=move || spatial.get().dock.to_string()>
                <a class="skip-link" href="#main-content" on:click=move |event| {
                    event.prevent_default();
                    if let Some(main) = main_content.get_untracked() {
                        let _ = main.focus();
                    }
                }>"Lewati ke konten utama"</a>
                <header class="topbar" hidden=move || staff_layout && native_route() class:public-topbar=landing_route class:workspace-topbar=move || !entry_route()>
                    <a class="brand" href=move || if entry_route() { "#landing" } else { "#/dashboard" } aria-label=move || if entry_route() { "AUREKA – Beranda" } else { "AUREKA – Dashboard" }><crate::branding::BrandLogo variant="compact"/></a>
                    <Show when=landing_route>
                        <crate::public_landing::PublicNavigation route=route_hash/>
                    </Show>
                    <div class="preferences">
                        <Show when=move || !entry_route()>
                            <crate::workspace_tools::WorkspaceSearch/>
                            {(!dashboard_only && production).then(|| view!{
                                <details class="import-center">
                                    <summary aria-label="Impor berkas">
                                        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 16V3m-5 5 5-5 5 5M4 15v5h16v-5"/></svg>
                                        <span>"Impor"</span>
                                    </summary>
                                    <nav aria-label="Pilih tujuan impor">
                                        <strong>"Periksa berkas"</strong>
                                        <p>"Pilih tujuan. Berkas diperiksa di perangkat Anda."</p>
                                        {aureka_contracts::navigation::CENTRAL_IMPORT_TARGETS.iter().map(|target|view!{
                                            <a href=target.href>{target.label}</a>
                                        }).collect_view()}
                                    </nav>
                                </details>
                            })}
                        </Show>
                        <Show when=move || landing_route() || !entry_route()>
                            <button type="button" class="public-theme-toggle" on:click=move |_| {
                                let dark = match mode.get_untracked().as_str() {
                                    "dark" => true,
                                    "system" => window().match_media("(prefers-color-scheme: dark)")
                                        .ok().flatten().is_some_and(|query| query.matches()),
                                    _ => false,
                                };
                                let (next, preference) = if dark { ("light", "terang") } else { ("dark", "gelap") };
                                save_preference(MODE_KEY, preference);
                                mode.set(next.to_owned());
                            }>
                                <span class="public-theme-light">
                                    <span class="public-theme-label">"Ganti tema gelap"</span>
                                    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z"/></svg>
                                </span>
                                <span class="public-theme-dark">
                                    <span class="public-theme-label">"Ganti tema terang"</span>
                                    <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/></svg>
                                </span>
                            </button>
                        </Show>
                        <details class="header-appearance" hidden=move || landing_route() || (staff_layout && entry_route()) open=move || !staff_layout && entry_route()>
                            <summary id="header-appearance-trigger" aria-label="Tampilan" hidden=entry_route>
                                <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9h18M9 9v11M15 14h3"/></svg>
                                <span>"Tampilan"</span>
                            </summary>
                            <div class="workspace-header-preferences">
                                <button type="button" class="secondary nav-mode-control" hidden=entry_route title="Ubah mode navigasi" aria-label="Ubah mode navigasi" on:click=move |_|{
                                    mobile_menu_open.set(false);
                                    crate::spatial_settings::cycle(spatial);
                                }>{move || match spatial.get().mode { "compact" => "Ringkas", "hidden" => "Tampilkan navigasi", _ => "Navigasi lengkap" }}</button>
                                <a class="appearance-link" hidden=entry_route href="#/pengaturan/appearance">"Tampilan"</a>
                                <label>"Tema"
                                    <select id="theme" prop:value=move || theme.get() on:change=move |ev| {
                                        let value = event_target_value(&ev);
                                        if matches!(value.as_str(), "alkadrie" | "minimalis" | "modern") {
                                            // Preserve the inferred appearance before replacing a legacy theme.
                                            let appearance = match mode.get_untracked().as_str() {
                                                "light" => "terang",
                                                "dark" => "gelap",
                                                _ => "system",
                                            };
                                            save_preference(MODE_KEY, appearance);
                                            save_preference(THEME_KEY, &value);
                                            theme.set(value);
                                        }
                                    }>
                                        <option value="alkadrie">"Alkadrie"</option>
                                        <option value="minimalis">"Minimalis"</option>
                                        <option value="modern">"Modern"</option>
                                    </select>
                                </label>
                                <label>"Mode"
                                    <select id="mode" prop:value=move || mode.get() on:change=move |ev| {
                                        let value = event_target_value(&ev);
                                        let preference = match value.as_str() {
                                            "light" => "terang",
                                            "dark" => "gelap",
                                            "system" => "system",
                                            _ => return,
                                        };
                                        save_preference(MODE_KEY, preference);
                                        mode.set(value);
                                    }>
                                        <option value="system">"Sistem"</option>
                                        <option value="light">"Terang"</option>
                                        <option value="dark">"Gelap"</option>
                                    </select>
                                </label>
                            </div>
                        </details>
                        <Show when=landing_route>
                            <a id="gateway-access" class="entry-primary"
                                href=move || if dashboard_only || signed_in() { "#/dashboard" } else { "#native-session" }>
                                {move || if dashboard_only { "Lihat pratinjau" } else if signed_in() { "Buka ruang kerja" } else { "Masuk ke AUREKA" }}
                            </a>
                        </Show>
                        <Show when=move || !dashboard_only>
                            <crate::native_session_client::HeaderAccount login=login account_name=account_name notice=account_notice busy=account_busy/>
                        </Show>
                    </div>
                </header>
                <div class="layout">
                    <Show when=move || !entry_route()>
                    <aside class="sidebar">
                        <div class="legacy-mobile-dock" aria-label="Navigasi utama AUREKA">
                            {[
                                (Module::Home, "Ringkasan", "#/dashboard", "M3 11l9-7 9 7M5 10v10h14V10M10 20v-6h4v6"),
                                (Module::Quality, "Indikator", "#/indikator-mutu", "M4 20h16M6 16v-4m6 4V5m6 11V9"),
                                (Module::Safety, "Insiden", "#/keselamatan-pasien/incidents", "M12 3l9 5v5c0 4-5 7-9 9-4-2-9-5-9-9V8l9-5zM12 8v5m0 3h.01"),
                                (Module::Risk, "Risiko", "#/manajemen-risiko/register", "M12 3 22 20H2L12 3zm0 6v4m0 3h.01"),
                            ].into_iter().map(|(module, label, href, icon)| view! {
                                <button type="button" data-mobile-destination=href title=label aria-label=label
                                    aria-current=move || route().is_some_and(|destination| mobile_dock_module(&destination) == Some(module)).then_some("page")
                                    on:click=move |_| {
                                        mobile_menu_open.set(false);
                                        if let Some(window) = web_sys::window() {
                                            let _ = window.location().set_hash(href.trim_start_matches('#'));
                                        }
                                    }>
                                    <span class="material-mobile-indicator"><svg class="legacy-category-icon" viewBox="0 0 24 24" aria-hidden="true"><path d=icon/></svg></span>
                                    <span>{label}</span>
                                </button>
                            }).collect_view()}
                            <button id="mobile-menu-toggle" class="secondary mobile-menu-toggle" type="button"
                                node_ref=mobile_trigger aria-controls="workspace-nav"
                                aria-current=move || route().is_some_and(|destination| mobile_dock_module(&destination).is_none()).then_some("page")
                                aria-expanded=move || mobile_menu_open.get().to_string()
                                on:click=move |_| {
                                    mobile_menu_open.update(|open| *open = !*open);
                                    if mobile_menu_open.get_untracked() {
                                        leptos::leptos_dom::helpers::request_animation_frame(move || {
                                            if let Some(close) = mobile_close.get_untracked() {
                                                let _ = close.focus();
                                            }
                                        });
                                    }
                                }>
                                <span class="material-mobile-indicator"><svg class="legacy-category-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12h.01M12 12h.01M19 12h.01"/></svg></span>
                                <span>"Lainnya"</span>
                            </button>
                        </div>
                        <nav id="workspace-nav" aria-label="Kategori utama AUREKA"
                            class:mobile-menu-open=move || mobile_menu_open.get()
                            on:keydown=move |event| {
                                if event.key() == "Escape" && mobile_menu_open.get_untracked() {
                                    event.prevent_default();
                                    mobile_menu_open.set(false);
                                    if let Some(trigger) = mobile_trigger.get_untracked() {
                                        let _ = trigger.focus();
                                    }
                                }
                            }>
                            <div class="mobile-menu-heading">
                                <strong>"Lainnya"</strong>
                                <button class="secondary" type="button" node_ref=mobile_close aria-label="Tutup menu navigasi" on:click=move |_| {
                                    mobile_menu_open.set(false);
                                    if let Some(trigger) = mobile_trigger.get_untracked() {
                                        let _ = trigger.focus();
                                    }
                                }>"Tutup"</button>
                            </div>
                            <p class="eyebrow">{if staff_layout {"Dashboard"}else{"Navigasi AUREKA"}}</p>
                            {LEGACY_GROUPS.iter().map(|group| {
                                if group.id == "command_center" && group.items.len() == 1 {
                                    let home = &group.items[0];
                                    return view! {
                                        <a class="workspace-link dashboard-direct" data-arctic-category=group.id
                                            aria-label=home.label title=home.label href=home.href
                                            aria-current=move || route().is_some_and(|destination| active_legacy_href(&destination) == home.href).then_some("page")
                                            on:click=move |_| mobile_menu_open.set(false)>
                                            <svg class="legacy-category-icon" viewBox="0 0 24 24" aria-hidden="true"><path d=group.icon/></svg>
                                            <span class="legacy-category-label">{home.label}</span>
                                            <span class="legacy-short-label" aria-hidden="true">{group.short_label}</span>
                                        </a>
                                    }.into_any();
                                }
                                let disclosure = NodeRef::<leptos::html::Details>::new();
                                let trigger = NodeRef::<leptos::html::Summary>::new();
                                view! {
                                <details class="legacy-category" data-arctic-category=group.id node_ref=disclosure
                                    on:keydown=move |event| {
                                        if event.key() == "Escape" {
                                            if let Some(node) = disclosure.get_untracked() {
                                                let _ = node.remove_attribute("open");
                                            }
                                            // Let the mobile drawer handler close the drawer and restore
                                            // focus to Lainnya, not to a summary inside the hidden drawer.
                                            if !mobile_menu_open.get_untracked() {
                                                event.stop_propagation();
                                                if let Some(node) = trigger.get_untracked() {
                                                    let _ = node.focus();
                                                }
                                            }
                                        }
                                    }
                                    open=move || {
                                        let layout = spatial.get();
                                        layout.mode == "expanded" && matches!(layout.position, "left" | "right")
                                            && (staff_layout || route().is_some_and(|destination| group.items.iter().any(|item| item.href == active_legacy_href(&destination))))
                                    }>
                                    <summary title=group.label aria-label=group.label node_ref=trigger>
                                        <svg class="legacy-category-icon" viewBox="0 0 24 24" aria-hidden="true"><path d=group.icon/></svg>
                                        <span class="legacy-category-label">{group.label}</span>
                                        <span class="legacy-short-label" aria-hidden="true">{group.short_label}</span>
                                    </summary>
                                    <div class="legacy-group-items">
                                        {group.items.iter().map(|item| view! {
                                            <a class="workspace-link" href=item.href title=item.label
                                                on:click=move |_| {
                                                    let layout = spatial.get_untracked();
                                                    if (layout.mode != "expanded" || matches!(layout.position, "top" | "bottom"))
                                                        && let Some(node) = disclosure.get_untracked()
                                                    {
                                                        let _ = node.remove_attribute("open");
                                                    }
                                                    mobile_menu_open.set(false);
                                                }
                                                aria-current=move || route().is_some_and(|destination| active_legacy_href(&destination) == item.href).then_some("page")>
                                                {item.label}
                                            </a>
                                        }).collect_view()}
                                    </div>
                                </details>
                            }.into_any()}).collect_view()}
                            <div class="legacy-quick-links" aria-label="Akses cepat">
                                <p class="eyebrow">"Akses cepat"</p>
                                {LEGACY_QUICK_LINKS.iter().map(|item| view! {
                                    <a class="workspace-link" href=item.href title=item.label aria-label=item.label
                                        aria-current=move || route().is_some_and(|destination| active_legacy_href(&destination) == item.href).then_some("page")>
                                        <svg class="legacy-category-icon" viewBox="0 0 24 24" aria-hidden="true">
                                            <path d=if item.href == "#/nara-ai" { "M4 4h16v12H9l-5 4zM8 9h8M8 12h5" } else { "M4 4v16h16M8 16v-4M13 16V6M18 16V9" }/>
                                        </svg>
                                        <span class="legacy-quick-label">{item.label}</span>
                                    </a>
                                }).collect_view()}
                            </div>
                            {staff_layout.then(||view!{
                                <div class="legacy-quick-links">
                                    <a class="workspace-link" href="#/program" title="Program & RTL" aria-label="Program & RTL">
                                        <svg class="legacy-category-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M8 6h13M8 12h13M8 18h13M3 6h1M3 12h1M3 18h1"/></svg>
                                        <span class="legacy-quick-label">"Program & RTL"</span>
                                    </a>
                                </div>
                            })}
                            {crate::staging_session::local_origin().then(|| view! { <details class="legacy-lab"><summary title="Laboratorium sintetis" aria-label="Laboratorium sintetis"><svg class="legacy-category-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 3h6M10 3v7l-6 9a1 1 0 0 0 1 2h14a1 1 0 0 0 1-2l-6-9V3M7 16h10"/></svg><span class="legacy-lab-label">"Laboratorium sintetis"</span></summary><div class="legacy-lab-items">
                            <a class="active-link" href="#preview">"Laboratorium kalkulasi"</a>
                            <a class="active-link" href="#quality-preview">"Indikator mutu (simulasi)"</a>
                            <a class="active-link" href="#clinical-form">"Clinical Pathway (simulasi)"</a>
                            <a class="active-link" href="#incident-form">"Grading insiden (simulasi)"</a>
                            <a class="active-link" href="#spm-form">"SPM (simulasi)"</a>
                            <a class="active-link" href="#import-form">"Import Excel (simulasi)"</a>
                            <a class="active-link" href="#workbook-inspector">"Inspeksi XLSX lokal"</a>
                            <a class="active-link" href="#governance-preview">"Tata kelola (simulasi)"</a>
                            <a class="active-link" href="#oppe-preview">"OPPE (simulasi)"</a>
                            {crate::staging_session::local_origin().then(|| view! { <a class="active-link" href="#staging-session">"Sesi dan data uji lokal"</a> })}
                            <a class="active-link" href="#public-preview">"Portal publik (simulasi)"</a>
                            </div></details> })}
                        </nav>
                    </aside>
                    </Show>
                    <main id="main-content" class="main" tabindex="-1" node_ref=main_content>
                        {move || (dashboard_only && !landing_route() && !show_dashboard()).then(|| view! {
                            <p id="dashboard-only-status" class="hint" role="status">"Pratinjau tanpa akses data produksi"</p>
                        })}
                        {move || landing_route().then(|| view! { <crate::public_landing::PublicLanding mode=mode/> })}
                        {move || native_route().then(|| view! {
                            <crate::native_session_client::NativeSessionPanel login=login account_name=account_name notice=account_notice busy=account_busy/>
                        })}
                        {move || (!entry_route() && !show_dashboard() && !staff_layout).then(|| view! { <crate::workspace_tools::WorkspaceTools route=route_hash/> })}
                        {move || verification_route().then(|| view! { <crate::legal_workspace::DocumentVerification/> })}
                        {move || show_dashboard().then(|| view! { <ActionableDashboard route=route_hash preview=dashboard_only/> })}
                        {move || active_workspace().map(|destination| {
                            let related = related_preview(&destination);
                            let sections = contextual_sections(&destination);
                            let layout_mode = RwSignal::new("standard");
                            let workspace_pattern = crate::adaptive_layout::workspace_pattern(&destination);
                            let detail = crate::adaptive_layout::DetailPanel::new();
                            let show_quality = destination.module == Module::Quality
                                && matches!(
                                    destination.section.as_str(),
                                    "quality-overview" | "quality-reporting" | "result-unit"
                                );
                            let hosted_quality = production && (show_quality || (destination.module == Module::Quality && destination.section == "profile-indicators")) && crate::native_session_client::managed_google_configured();
                            let has_catalog = production && destination.module == Module::Quality
                                && crate::native_session_client::github_release_location()
                                && (hosted_quality || matches!(destination.section.as_str(), "audit-indicators" | "spm" | "result-category"));
                            let clinical = (destination.module == Module::Clinical
                                && destination.section == "audit-pathway")
                                .then(|| diagnosis_slug(&route_hash.get()).map(str::to_owned));
                            view! {
                                <section id="workspace-route" class="panel workspace-page"
                                    data-workspace-section=destination.section.clone()
                                    data-workspace-module=destination.module.label()
                                    data-workspace-pattern=workspace_pattern
                                    data-workspace-archetype=aureka_contracts::navigation::workspace_archetype(&destination)
                                    data-workspace-mode=move || layout_mode.get()
                                    on:keydown=move |event| {
                                        if event.key() == "Escape" && layout_mode.get_untracked() == "focus" {
                                            layout_mode.set("standard");
                                        }
                                    }>
                                    <crate::adaptive_layout::WorkspaceHeading destination=destination.clone() panel=detail staff=staff_layout/>
                                    <crate::adaptive_layout::WorkspaceLayoutControls mode=layout_mode/>
                                    {(!sections.is_empty()).then(|| view! {
                                        <crate::adaptive_layout::WorkspaceTabs sections=sections destination=destination.clone()/>
                                    })}
                                    <div class="frame-body">
                                    <div class="frame-canvas">
                                    {(staff_layout && destination.module == Module::Safety && destination.section == "overview").then(||view!{
                                        <section class="safety-board" aria-label="Alur keselamatan pasien">
                                            <p>"Utamakan perbaikan sistem. Tinjau setiap kejadian sesuai kewenangan tim keselamatan pasien."</p>
                                            <nav aria-label="Tahapan penanganan insiden">
                                                {[
                                                    ("Register insiden","Nilai dampak dan kemungkinan kejadian.","#/keselamatan-pasien/incidents"),
                                                    ("Investigasi","Periksa hasil grading untuk telaah tim.","#/keselamatan-pasien/investigation"),
                                                    ("FMEA reaktif","Hitung prioritas tindak lanjut.","#/keselamatan-pasien/fmea-reactive"),
                                                ].into_iter().enumerate().map(|(i,(label,hint,href))|view!{
                                                    <a href=href><span class="context-label">"Tahap 0"{i+1}</span><strong>{label}" →"</strong><span>{hint}</span></a>
                                                }).collect_view()}
                                            </nav>
                                        </section>
                                    })}
                                    {let links = crate::workspace_navigation::supplementary_sections(&destination);
                                        (!links.is_empty()).then(|| view! {
                                            <details class="workspace-related-pages">
                                                <summary>"Halaman terkait"</summary>
                                                <div class="portal-tabs">
                                                    {links.into_iter().map(|link| view! {
                                                        <a class="workspace-shortcut" href=link.href>{link.label}</a>
                                                    }).collect_view()}
                                                </div>
                                            </details>
                                        })
                                    }
                                    {(!dashboard_only && !match destination.module {
                                        Module::Home | Module::Nara | Module::Insights | Module::Analytics | Module::Secretariat | Module::Settings => true,
                                        Module::Clinical => matches!(destination.section.as_str(), "audit-pathway" | "realcost" | "audit-clinical" | "audit-death" | "result-clinical-death" | "pathway-analysis" | "pathway-manual"),
                                        Module::Quality => matches!(destination.section.as_str(), "quality-overview" | "quality-reporting" | "result-unit" | "profile-indicators" | "quality-reconciliation" | "audit-indicators" | "pic-performance" | "sop" | "result-category" | "spm"),
                                        Module::Safety => matches!(destination.section.as_str(), "overview" | "investigation" | "fmea-reactive" | "survey" | "responses" | "incidents"),
                                        Module::Risk => matches!(destination.section.as_str(), "overview" | "register" | "fmea" | "fmea-overview" | "mitigation" | "connections" | "profile" | "evaluation"),
                                        Module::Patients => matches!(destination.section.as_str(), "directory" | "patterns" | "readmisi" | "visite" | "pemulangan" | "case-mix" | "icd" | "los"),
                                        Module::Staff => matches!(destination.section.as_str(), "" | "directory" | "team" | "training" | "student-orientation" | "fppe" | "oppe-fppe"),
                                    }).then(|| view! { <p role="status" class="hint">"Belum ada data yang dapat ditampilkan."</p> })}
                                    {(destination.module == Module::Settings && destination.section == "appearance")
                                        .then(|| view! { <crate::appearance_settings::AppearanceSettings prefs=appearance spatial=spatial/> })}
                                    // Only mount synthetic workspaces on trusted local test origins.
                                    // Hosted routes retain their navigation and show a truthful unavailable
                                    // state until a verified operational adapter is wired in.
                                    {if dashboard_only { view! {
                                        {(!(destination.module == Module::Settings && destination.section == "appearance")).then(|| view! {
                                            <crate::empty_workspace::EmptyWorkspace destination=destination.clone()/>
                                        })}
                                    }.into_any() } else if crate::staging_session::local_origin() { view! {
                                    {(destination.module == Module::Secretariat)
                                        .then(|| view! { <crate::secretariat_workspace::SecretariatWorkspace invitations=destination.section == "invitations"/> })}
                                    {(destination.module == Module::Insights).then(|| view! { <crate::insights_workspace::InsightsWorkspace/> })}
                                    {(destination.module == Module::Nara).then(|| view! { <crate::nara_workspace::NaraWorkspace/> })}
                                    {(destination.module == Module::Settings && !matches!(destination.section.as_str(), "appearance" | "legal"))
                                        .then(|| view! { <crate::account_workspace::AccountWorkspace section=destination.section.clone()/> })}
                                    {(destination.module == Module::Clinical && destination.section == "realcost")
                                        .then(|| view! { <crate::realcost_workspace::RealcostWorkspace/> })}
                                    {(destination.module == Module::Clinical && matches!(destination.section.as_str(), "audit-clinical" | "audit-death" | "result-clinical-death"))
                                        .then(|| view! { <crate::clinical_audit_workspace::ClinicalAuditWorkspace section=destination.section.clone()/> })}
                                    {(destination.module == Module::Safety && matches!(destination.section.as_str(), "overview" | "investigation" | "fmea-reactive" | "survey" | "responses"))
                                        .then(|| view! { <crate::safety_workspace::SafetyWorkspace section=destination.section.clone()/> })}
                                    {(destination.module == Module::Risk && matches!(destination.section.as_str(), "fmea" | "fmea-overview"))
                                        .then(|| view! { <crate::safety_workspace::FmeaWorkspace reactive=false/> })}
                                    {(destination.module == Module::Analytics)
                                        .then(|| view! { <crate::program_workspace::ProgramWorkspace section=destination.section.clone()/> })}
                                    {(destination.module == Module::Staff && matches!(destination.section.as_str(), "" | "directory" | "team" | "training" | "student-orientation" | "fppe"))
                                        .then(|| view! { <crate::workforce_workspace::WorkforceWorkspace section=destination.section.clone()/> })}
                                    {(destination.module == Module::Patients && matches!(destination.section.as_str(), "directory" | "patterns" | "readmisi" | "visite" | "pemulangan" | "case-mix"))
                                        .then(|| view! { <crate::patient_patterns::PatientPatterns section=destination.section.clone()/> })}
                                    {(destination.module == Module::Settings && destination.section == "legal")
                                        .then(|| view! { <crate::legal_workspace::LegalWorkspace/> })}
                                    {(destination.module == Module::Quality && matches!(destination.section.as_str(), "profile-indicators" | "quality-reconciliation" | "audit-indicators"))
                                        .then(|| view! { <crate::quality_review_workspace::QualityReview section=destination.section.clone()/> })}
                                    {(destination.module == Module::Risk && matches!(destination.section.as_str(), "mitigation" | "connections" | "profile" | "evaluation"))
                                        .then(|| view! { <crate::quality_review_workspace::RiskEffectiveness/> })}
                                    {(destination.module == Module::Quality && destination.section == "pic-performance").then(|| view! { <crate::extended_quality_workspace::PicReporting/> })}
                                    {(destination.module == Module::Quality && destination.section == "sop").then(|| view! { <crate::extended_quality_workspace::SpoWorkspace/> })}
                                    {(destination.module == Module::Clinical && matches!(destination.section.as_str(), "pathway-analysis" | "pathway-manual")).then(|| view! { <crate::extended_quality_workspace::PathwayReview manual=destination.section=="pathway-manual"/> })}
                                    {(destination.module == Module::Quality && destination.section == "result-category").then(|| view! { <crate::extended_quality_workspace::CategoryResults/> })}
                                    {(destination.module == Module::Insights).then(|| view! { <crate::document_preview::ReportStudio/> })}
                                    {(destination.module == Module::Staff && matches!(destination.section.as_str(),"training"|"student-orientation")).then(|| view! { <crate::document_preview::CertificateLayoutEditor orientation=destination.section=="student-orientation"/> })}
                                    {show_quality.then(|| view! { <QualityAggregate/> })}
                                    {(destination.module == Module::Patients && matches!(destination.section.as_str(), "icd" | "los"))
                                        .then(|| view! { <PatientAggregate/> })}
                                    {(destination.module == Module::Quality && destination.section == "spm")
                                        .then(|| view! { <crate::workspace_forms::SpmForm/> })}
                                    {(destination.module == Module::Safety && destination.section == "incidents")
                                        .then(|| view! { <crate::workspace_forms::IncidentForm/> })}
                                    {(destination.module == Module::Staff && destination.section == "oppe-fppe")
                                        .then(|| view! { <crate::governance_preview::OppePreview/> })}
                                    {(destination.module == Module::Analytics && destination.section == "recommendations")
                                        .then(|| view! { <crate::governance_preview::GovernancePreview/> })}
                                    {(destination.module == Module::Risk && matches!(destination.section.as_str(), "overview" | "register"))
                                        .then(|| view! { <RiskWorkspace/> })}
                                    {clinical.map(|slug| view! {
                                        <ClinicalWorkspace slug=slug search=clinical_search/>
                                    })}
                                    }.into_any() } else { view! {
                                        {let verified_account = production && destination.module == Module::Settings && matches!(destination.section.as_str(), "profile" | "security");
                                        verified_account.then(|| view! {
                                            <crate::native_session_client::VerifiedAccountWorkspace login=login account_name=account_name notice=account_notice busy=account_busy security=destination.section == "security"/>
                                        })}
                                        {has_catalog.then(||view!{<crate::quality_catalog::QualityCatalog login=login section=destination.section.clone() reader=hosted_quality/>})}
                                        {(hosted_quality && !has_catalog).then(|| view! { <crate::quality_aggregate::HostedQualityReader login=login profile_only=destination.section == "profile-indicators"/> })}
                                        {(destination.module == Module::Nara).then(|| view! {
                                            <crate::nara_workspace::HostedNara/>
                                        })}
                                        {production.then(||crate::worksheet::for_route(&destination).map(|tool|view!{
                                            <crate::worksheet::Worksheet tool=tool panel=detail login=login section=if destination.section=="overview" {"risk-overview".to_owned()}else{destination.section.clone()}/>
                                        }))}
                                        {(!hosted_quality && !(has_catalog && destination.section == "result-category") && !(destination.module == Module::Settings && (destination.section == "appearance" || (production && matches!(destination.section.as_str(), "profile" | "security"))))).then(|| {
                                            if production && destination.module == Module::Nara {
                                                ().into_any()
                                            } else if production && crate::worksheet::for_route(&destination).is_some() {
                                                view! {
                                                    <aside id="workspace-data-unavailable" class="hint" aria-label="Status register resmi">
                                                        "Perhitungan ini terpisah dari register resmi."
                                                    </aside>
                                                }.into_any()
                                            } else if production {
                                                view! {
                                                    <section id="workspace-data-unavailable" class="empty-workspace panel" role="status">
                                                        <h2>{crate::empty_workspace::page_info(&destination).0}</h2>
                                                        <p>"Data belum tersedia. Untuk bantuan, hubungi Komite PMKP."</p>
                                                    </section>
                                                }.into_any()
                                            } else {
                                                view! { <crate::empty_workspace::EmptyWorkspace destination=destination.clone()/> }.into_any()
                                            }
                                        })}
                                        {(production && destination.module == Module::Risk && matches!(destination.section.as_str(), "overview" | "register" | "fmea" | "fmea-overview") || production && destination.module == Module::Safety && destination.section == "fmea-reactive").then(|| view! {
                                            <crate::risk_workspace::RiskAdvisory fmea=matches!(destination.section.as_str(), "fmea" | "fmea-overview" | "fmea-reactive")/>
                                        })}
                                        {(production && destination.module == Module::Clinical && destination.section == "pathway-analysis").then(|| view! {
                                            <crate::clinical_pathway_advisory::PathwayAdvisory/>
                                        })}
                                        {(production && destination.module == Module::Quality && destination.section == "spm").then(|| view! {
                                            <crate::spm_advisory::SpmAdvisory/>
                                        })}
                                        {aureka_contracts::navigation::CENTRAL_IMPORT_TARGETS.iter().any(|target|
                                            aureka_contracts::navigation::resolve_workspace_hash(target.href) == destination
                                        ).then(|| if production && destination.module == Module::Quality && destination.section == "audit-indicators" {
                                            view!{<crate::workbook_workspace::WorkbookWorkspace/>}.into_any()
                                        }else{
                                            view!{<crate::workbook_workspace::CsvPreflight/>}.into_any()
                                        })}
                                    }.into_any() }}
                                    {related.filter(|(href, _)| crate::staging_session::local_origin() || href.starts_with("#/")).map(|(href, label)| view! {
                                        <p><a class="workspace-shortcut" href=href>{label}</a></p>
                                    })}
                                    <p><a class="workspace-shortcut" href="#/dashboard">"Kembali ke Dashboard"</a></p>
                                    </div>
                                    {staff_layout.then(||view!{<crate::adaptive_layout::ModuleDetail panel=detail destination=destination.clone() route=route_hash/>})}
                                    </div>
                                </section>
                            }
                        })}
                        <Show when=move || crate::staging_session::local_origin() && lab_visited.get() && !entry_route()>
                        <div id="preview" class="preview-content" hidden=move || active_workspace().is_some() || show_dashboard() || verification_route() || native_route()>
                        <p class="eyebrow">"WORKSPACE / PENGEMBANGAN"</p>
                        <h1>"Laboratorium kalkulasi Rust"</h1>
                        <p class="intro">"RSUD Sultan Syarif Mohamad Alkadrie Pontianak"</p>
                        <div class="notice" role="note">
                            <strong>"Pratinjau sintetis — bukan aplikasi produksi."</strong>
                            <span>" Gunakan contoh atau angka sintetis. Jangan memasukkan data pasien. Tidak ada login, koneksi database, atau pengiriman input ke server."</span>
                        </div>
                        <section class="panel" aria-label="Kalkulator">
                            <div class="panel-heading"><h2>"Pilih engine"</h2><span class="tag">"Rust / WASM lokal"</span></div>
                            <label for="calculator">"Jenis kalkulasi"</label>
                            <select id="calculator" prop:value=move || selected.get() on:change=move |ev| {
                                let kind = event_target_value(&ev);
                                input.set(sample(&kind));
                                selected.set(kind);
                                result.set(String::new());
                                error.set(false);
                            }>
                                {CALCULATORS.into_iter().map(|(kind, label)| view! {
                                    <option value=kind>{label}</option>
                                }).collect_view()}
                            </select>
                            <div class="editor-grid">
                                <div class="editor">
                                    <label for="synthetic-input">"Input sintetis (JSON)"</label>
                                    <textarea id="synthetic-input" maxlength="524288" spellcheck="false"
                                        prop:value=move || input.get()
                                        on:input=move |ev| {
                                            input.set(event_target_value(&ev));
                                            result.set(String::new());
                                            error.set(false);
                                        }></textarea>
                                    <div class="actions">
                                        <button id="calculate" type="button" on:click=move |_| {
                                            match evaluate_text(&selected.get_untracked(), &input.get_untracked()) {
                                                Ok(value) => {
                                                    error.set(false);
                                                    result.set(serde_json::to_string_pretty(&value).unwrap_or_default());
                                                }
                                                Err(failure) => {
                                                    error.set(true);
                                                    result.set(match failure {
                                                        Failure::Invalid => "Input tidak valid. Periksa struktur JSON, nilai, dan field.",
                                                        Failure::TooLarge => "Input melebihi batas ukuran.",
                                                        Failure::Unknown => "Kalkulator tidak tersedia.",
                                                    }.to_owned());
                                                }
                                            }
                                        }>"Hitung"</button>
                                        <button id="reset" class="secondary" type="button" on:click=move |_| {
                                            input.set(sample(&selected.get_untracked()));
                                            result.set(String::new());
                                            error.set(false);
                                        }>"Reset contoh"</button>
                                    </div>
                                </div>
                                <div class="editor">
                                    <p class="output-label">"Hasil kalkulasi"</p>
                                    <pre id="result" class:error=move || error.get() aria-live="polite" role="status">
                                        {move || {
                                            let value = result.get();
                                            if value.is_empty() { "Belum dihitung.".to_owned() } else { value }
                                        }}
                                    </pre>
                                    <p class="hint">"Hasil merupakan simulasi, bukan capaian klinis yang telah divalidasi."</p>
                                </div>
                            </div>
                        </section>
                        <crate::quality_preview::QualityPreview/>
                        <crate::workspace_forms::ClinicalForm/>
                        {move || (!active_workspace().is_some_and(|d| d.module == Module::Safety && d.section == "incidents"))
                            .then(|| view! { <crate::workspace_forms::IncidentForm/> })}
                        {move || (!active_workspace().is_some_and(|d| d.module == Module::Quality && d.section == "spm"))
                            .then(|| view! { <crate::workspace_forms::SpmForm/> })}
                        <crate::workspace_forms::ImportForm/>
                        <crate::workbook_workspace::WorkbookWorkspace/>
                        {move || (!active_workspace().is_some_and(|d| d.module == Module::Analytics && d.section == "recommendations"))
                            .then(|| view! { <crate::governance_preview::GovernancePreview/> })}
                        {move || (!active_workspace().is_some_and(|d| d.module == Module::Staff && d.section == "oppe-fppe"))
                            .then(|| view! { <crate::governance_preview::OppePreview/> })}
                        {move || (crate::staging_session::local_origin() && active_workspace().is_none() && !show_dashboard() && !verification_route())
                            .then(|| view! { <crate::staging_session::StagingSession/> })}
                        <crate::public_preview::PublicPreview/>
                        <crate::legal_workspace::PublicationDesk/>
                        </div>
                        </Show>
                        <footer>"AUREKA · Hospital Quality Intelligence"</footer>
                    </main>
                </div>
            </div>
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use leptos::{mount::mount_to_body, prelude::*};
    mount_to_body(|| view! { <preview::App/> });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
