//! Local navigation search.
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
    let dialog = NodeRef::<leptos::html::Dialog>::new();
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
        let active = open.get();
        if let Some(panel) = dialog.get() {
            if active {
                if !panel.open() {
                    let _ = panel.show_modal();
                }
                if let Some(field) = input.get_untracked() {
                    let _ = field.focus();
                }
            } else if panel.open() {
                panel.close();
            }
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
                close();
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
            <dialog id="workspace-search-panel" node_ref=dialog aria-modal="true" aria-label="Cari halaman"
                on:cancel=move|ev: web_sys::Event|{ev.prevent_default();close();}>
                <button type="button" class="icon-button ghost palette-close" aria-label="Tutup pencarian" on:click=move |_| close()>"×"</button>
                <label for="workspace-global-query">"Cari nama modul atau bagian"</label>
                <input id="workspace-global-query" autocomplete="off" placeholder="Ketik nama atau singkatan modul" type="search" maxlength="120" node_ref=input
                    prop:value=move || query.get() on:input=move |event| query.set(event_target_value(&event))/>
                {move || open.get().then(|| {
                    let query = normalize(&query.get());
                    let terms = query.split_whitespace().collect::<Vec<_>>();
                    let mut hits=search_index().iter().filter_map(|(entry,text)|{
                        let exact=terms.iter().all(|t|text.contains(t));
                        let fuzzy=||terms.iter().all(|t|{
                            let mut letters=text.chars();
                            t.chars().all(|ch|letters.any(|candidate|candidate==ch))
                        });
                        (exact||fuzzy()).then_some((!exact,*entry))
                    }).collect::<Vec<_>>();
                    hits.sort_by_key(|(fuzzy,e)|(*fuzzy,e.module));
                    let mut group=None;
                    view! {
                        <p role="status">{if hits.is_empty(){"Tidak ada halaman yang cocok. Coba nama modul atau singkatan lain.".to_owned()}else{format!("{} halaman ditemukan",hits.len())}}</p>
                        <ul class="workspace-search-results">
                            {hits.into_iter().map(|(_,entry)| {
                                let first=group.replace(entry.module)!=Some(entry.module);
                                view!{<li>{first.then(||view!{<h3>{entry.module}</h3>})}
                                    <a href=entry.href on:click=move |_| close()>{entry.label}</a></li>}
                            }).collect_view()}
                        </ul>
                    }
                })}
            </dialog>
        </div>
    }
}
