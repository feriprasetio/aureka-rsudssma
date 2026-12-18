//! Local navigation search and non-sensitive route sharing.
//! Uses implemented navigation entries, never indexes records or grants permission.
use crate::workspace_navigation::{
    LEGACY_GROUPS, LEGACY_QUICK_LINKS, current_workspace, navigation_owner_label, preview_sections,
    workspace_href,
};
use aureka_contracts::Module;
use leptos::prelude::*;
use std::sync::OnceLock;
#[derive(Clone, Copy)]
struct Entry {
    module: &'static str,
    label: &'static str,
    href: &'static str,
}
fn build_entries() -> Vec<Entry> {
    let mut list = Vec::new();
    for group in LEGACY_GROUPS {
        for item in group.items {
            list.push(Entry {
                module: group.label,
                label: item.label,
                href: item.href,
            });
        }
    }
    for item in LEGACY_QUICK_LINKS {
        list.push(Entry {
            module: "Akses cepat",
            label: item.label,
            href: item.href,
        });
    }
    for module in Module::ALL {
        let label = module.label();
        let href = workspace_href(module);
        if !list.iter().any(|e| e.href == href) {
            list.push(Entry {
                module: label,
                label,
                href,
            });
        }
        for section in preview_sections(module) {
            if !list.iter().any(|e| e.href == section.href) {
                list.push(Entry {
                    module: current_workspace(section.href)
                        .as_ref()
                        .map_or(label, navigation_owner_label),
                    label: section.label,
                    href: section.href,
                });
            }
        }
    }
    // Include group landing pages that are not individual section links.
    for entry in list.clone() {
        if let Some(destination) = current_workspace(entry.href) {
            for group in crate::workspace_navigation::contextual_groups(&destination) {
                if !list.iter().any(|item| item.href == group.href) {
                    list.push(Entry {
                        module: navigation_owner_label(&destination),
                        label: group.label,
                        href: group.href,
                    });
                }
            }
        }
    }
    list
}
fn normalize(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn search_index() -> &'static [(Entry, String)] {
    static INDEX: OnceLock<Vec<(Entry, String)>> = OnceLock::new();
    INDEX.get_or_init(|| {
        build_entries()
            .into_iter()
            .map(|entry| {
                let aliases = Module::ALL
                    .iter()
                    .flat_map(|module| preview_sections(*module))
                    .filter(|section| section.href == entry.href)
                    .map(|section| section.label)
                    .collect::<Vec<_>>()
                    .join(" ");
                let abbreviation = match entry.href {
                    "#/indikator-mutu/spm" => "SPM",
                    "#/indikator-mutu/spo" => "SPO",
                    "#/peningkatan-kinerja-klinis" => "CP",
                    "#/keselamatan-pasien/incidents" => "IKP grading insiden",
                    "#/indikator-mutu/form-logbook" => "impor excel xlsx csv",
                    "#/nara-ai" => "artefak tabel pareto pdsa rca spc",
                    "#/pasien/statistik/ringkasan" => "cakupan pelayanan",
                    "#/manajemen-risiko/mitigation" => "RTP",
                    _ => "",
                };
                let key = normalize(&format!(
                    "{} {} {} {}",
                    entry.module, entry.label, aliases, abbreviation
                ));
                (entry, key)
            })
            .collect()
    })
}
#[component]
pub fn WorkspaceSearch() -> impl IntoView {
    let open = RwSignal::new(false);
    let query = RwSignal::new(String::new());
    let trigger = NodeRef::<leptos::html::Button>::new();
    let input = NodeRef::<leptos::html::Input>::new();
    let close = move || {
        open.set(false);
        query.set(String::new());
        if let Some(button) = trigger.get_untracked() {
            let _ = button.focus();
        }
    };
    Effect::new(move |_| {
        if open.get()
            && let Some(field) = input.get()
        {
            let _ = field.focus();
        }
    });
    let shortcut = window_event_listener(leptos::ev::keydown, move |event| {
        if (event.ctrl_key() || event.meta_key())
            && !event.alt_key()
            && !event.shift_key()
            && !event.default_prevented()
            && event.key().eq_ignore_ascii_case("k")
            && let Some(button) = trigger.get_untracked()
            && button.is_connected()
        {
            event.prevent_default();
            if open.get_untracked() {
                if let Some(field) = input.get_untracked() {
                    field.select();
                }
            } else {
                open.set(true);
            }
        }
    });
    on_cleanup(move || shortcut.remove());
    let dismiss = window_event_listener_untyped("aureka-dismiss-search", move |_| {
        open.set(false);
        query.set(String::new());
    });
    on_cleanup(move || dismiss.remove());
    view! {
        <div class="header-search" on:keydown=move |event| {
            if event.key() == "Escape" && open.get_untracked() {
                event.prevent_default();
                close();
            }
        }>
            <button type="button" class="header-search-trigger" node_ref=trigger
                aria-keyshortcuts="Control+K Meta+K" aria-label="Cari modul / halaman" aria-controls="workspace-search-panel"
                aria-expanded=move || open.get().to_string()
                on:click=move |_| {
                    if open.get_untracked() { close(); } else { open.set(true); }
                }>
                <svg viewBox="0 0 24 24" aria-hidden="true">
                    <circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4.5 4.5"/>
                </svg>
                <span>"Cari modul atau halaman"</span><kbd aria-hidden="true">"⌘ / Ctrl K"</kbd>
            </button>
            <div id="workspace-search-panel" hidden=move || !open.get()>
                <label for="workspace-global-query">"Cari nama modul atau bagian"</label>
                <input id="workspace-global-query" type="search" maxlength="120" node_ref=input
                    prop:value=move || query.get() on:input=move |event| query.set(event_target_value(&event))/>
                {move || open.get().then(|| {
                    let query = normalize(&query.get());
                    let terms = query.split_whitespace().collect::<Vec<_>>();
                    let matches = search_index().iter()
                        .filter(|(_, text)| terms.iter().all(|term| text.contains(*term)))
                        .map(|(entry, _)| *entry)
                        .collect::<Vec<_>>();
                    view! {
                        <p role="status">{format!("{} halaman ditemukan", matches.len())}</p>
                        <ul class="workspace-search-results">
                            {matches.into_iter().map(|entry| view! {
                                <li><a href=entry.href on:click=move |_| close()>{entry.label}</a><small>{entry.module}</small></li>
                            }).collect_view()}
                        </ul>
                    }
                })}
            </div>
        </div>
    }
}

#[component]
pub fn WorkspaceTools(route: RwSignal<String>) -> impl IntoView {
    let share_open = RwSignal::new(false);
    Effect::new(move |_| {
        route.track();
        share_open.set(false);
    });
    let safe = Memo::new(move |_| {
        let hash = route.get();
        search_index()
            .iter()
            .find(|(entry, _)| entry.href == hash)
            .map(|(entry, _)| entry.href)
    });
    view! {
        <section class="workspace-utility" aria-label="Alat navigasi lokal">
            <div class="workspace-utility-actions">
                <button type="button" class="secondary" aria-controls="workspace-share-panel"
                    aria-expanded=move || share_open.get().to_string()
                    on:click=move |_| share_open.update(|open| *open = !*open)>
                    "Tautan navigasi"
                </button>
            </div>
            <div id="workspace-share-panel" hidden=move || !share_open.get() class="portal-card">
                {move || match safe.get() {
                    Some(href) => view! {
                        <label>"Tautan halaman"<input readonly=true data-route=href prop:value=href/></label>
                        <button type="button" id="copy-workspace-link">"Salin tautan"</button>
                        <p class="hint" role="status"></p>
                    }.into_any(),
                    None => view! { <p role="status">"Tautan halaman ini tidak dapat dibagikan."</p> }.into_any(),
                }}
            </div>
        </section>
    }
}
