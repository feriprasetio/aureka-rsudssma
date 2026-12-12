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
                    "#/keselamatan-pasien/incidents" => "IKP",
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
pub fn WorkspaceTools() -> impl IntoView {
    let open = RwSignal::new(false);
    let query = RwSignal::new(String::new());
    let route_only = RwSignal::new(String::new());
    let share_open = RwSignal::new(false);
    view! {<section class="workspace-utility" aria-label="Alat navigasi lokal">
        <div class="workspace-utility-actions">
            <button type="button" class="secondary" aria-controls="workspace-search-panel" aria-expanded=move||open.get().to_string() on:click=move|_|{open.update(|v| *v = !*v);query.set(String::new());}>"Cari modul / halaman"</button>
            <button type="button" class="secondary" aria-controls="workspace-share-panel" aria-expanded=move||share_open.get().to_string() on:click=move|_|{
                share_open.update(|v| *v = !*v);
                // Never share a verification code, diagnosis detail, query string, session or arbitrary hash.
                let hash=web_sys::window().and_then(|w|w.location().hash().ok()).unwrap_or_default();
                let safe=search_index().iter().find(|(e,_)|e.href==hash).map(|(e,_)|e.href).unwrap_or("#/dashboard");
                route_only.set(safe.to_owned());
            }>"Tautan navigasi"</button>
        </div>
        <div id="workspace-search-panel" hidden=move||!open.get() class="portal-card">
            <label for="workspace-global-query">"Cari nama modul atau bagian"</label>
            <input id="workspace-global-query" type="search" maxlength="120" prop:value=move||query.get() on:input=move|ev|query.set(event_target_value(&ev)) on:keydown=move|ev|{if ev.key()=="Escape"{open.set(false);query.set(String::new());}}/>
            <p class="hint">"Cari menu dan halaman AUREKA."</p>
            {move||open.get().then(||{let q=normalize(&query.get());let terms=q.split_whitespace().collect::<Vec<_>>();let list=search_index().iter().filter(|(_,text)|terms.iter().all(|term|text.contains(*term))).map(|(e,_)|*e).collect::<Vec<_>>();
                view!{<p role="status">{format!("{} halaman ditemukan",list.len())}</p><ul class="workspace-search-results">{list.into_iter().map(|e|view!{<li><a href=e.href on:click=move|_|{open.set(false);query.set(String::new());}>{e.label}</a><small>{e.module}</small></li>}).collect_view()}</ul>}
            })}
        </div>
        <div id="workspace-share-panel" hidden=move||!share_open.get() class="portal-card"><label>"Tautan relatif yang aman"<input readonly=true prop:value=move||route_only.get()/></label><p class="hint">"Salin tautan halaman."</p><a href=move||route_only.get()>"Buka rute"</a></div>
    </section>}
}
