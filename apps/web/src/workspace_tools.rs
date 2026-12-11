//! Local navigation search and non-sensitive route sharing.
//! Uses implemented navigation entries, never indexes records or grants permission.
use crate::workspace_navigation::{
    LEGACY_GROUPS, LEGACY_QUICK_LINKS, preview_sections, workspace_href,
};
use aureka_contracts::Module;
use leptos::prelude::*;
#[derive(Clone, Copy)]
struct Entry {
    module: &'static str,
    label: &'static str,
    href: &'static str,
}
fn entries() -> Vec<Entry> {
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
                    module: label,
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
                let safe=entries().into_iter().find(|e|e.href==hash).map(|e|e.href).unwrap_or("#/dashboard");
                route_only.set(safe.to_owned());
            }>"Tautan navigasi"</button>
        </div>
        <div id="workspace-search-panel" hidden=move||!open.get() class="portal-card">
            <label for="workspace-global-query">"Cari nama modul atau bagian"</label>
            <input id="workspace-global-query" type="search" maxlength="120" prop:value=move||query.get() on:input=move|ev|query.set(event_target_value(&ev)) on:keydown=move|ev|{if ev.key()=="Escape"{open.set(false);query.set(String::new());}}/>
            <p class="hint">"Hanya navigasi antarmuka migrasi. Tidak mencari pasien, staf, atau data rumah sakit."</p>
            {move||{let q=normalize(&query.get());let list=entries().into_iter().filter(|e|{let text=normalize(&format!("{} {}",e.module,e.label));q.split_whitespace().all(|term|text.contains(term))}).collect::<Vec<_>>();
                view!{<p role="status">{format!("{} halaman ditemukan",list.len())}</p><ul class="workspace-search-results">{list.into_iter().map(|e|view!{<li><a href=e.href on:click=move|_|{open.set(false);query.set(String::new());}>{e.label}</a><small>{e.module}</small></li>}).collect_view()}</ul>}
            }}
        </div>
        <div id="workspace-share-panel" hidden=move||!share_open.get() class="portal-card"><label>"Tautan relatif yang aman"<input readonly=true prop:value=move||route_only.get()/></label><p class="hint">"Salin rute modul saja. Parameter, tautan detail sensitif dan token tidak disertakan."</p><a href=move||route_only.get()>"Buka rute"</a></div>
    </section>}
}
