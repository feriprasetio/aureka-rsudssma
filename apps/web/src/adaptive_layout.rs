//! Shared presentation components; canonical routes and authorization are unchanged.
use crate::workspace_navigation::{
    LEGACY_GROUPS, SectionLink, active_legacy_href, contextual_active_section, contextual_groups,
};
use aureka_contracts::{Module, navigation::Destination};
use leptos::prelude::*;
use web_sys::wasm_bindgen::JsCast;

#[component]
pub fn WorkspaceHeading(
    destination: Destination,
    panel: DetailPanel,
    staff: bool,
) -> impl IntoView {
    let (_, description) = crate::empty_workspace::page_info(&destination);
    let pattern = match destination.module {
        Module::Safety if destination.section == "overview" => "workflow",
        Module::Settings => "settings",
        Module::Nara => "assistant",
        _ => workspace_pattern(&destination),
    };
    let active = active_legacy_href(&destination);
    let category = LEGACY_GROUPS
        .iter()
        .find(|group| group.items.iter().any(|item| item.href == active));
    let label = category
        .and_then(|group| group.items.iter().find(|item| item.href == active))
        .map_or(destination.module.label(), |item| item.label);
    let section = crate::workspace_navigation::preview_sections(destination.module)
        .iter()
        .find(|item| item.section == destination.section)
        .map(|item| item.label)
        .filter(|name| !name.eq_ignore_ascii_case(label))
        .filter(|name| {
            !label
                .to_lowercase()
                .ends_with(&format!(" {}", name.to_lowercase()))
        });
    view! {
        <header class="workspace-heading">
            <nav class="workspace-breadcrumb" aria-label="Jejak halaman">
                <a href="#/dashboard">"Dashboard"</a>
                {category.filter(|group| group.id != "command_center" && group.label != label).map(|group| view! {
                    <span aria-hidden="true">"›"</span><span>{group.label}</span>
                })}
                <span aria-hidden="true">"›"</span><span aria-current=section.is_none().then_some("page")>{label}</span>
                {section.map(|name| view! {
                    <span aria-hidden="true">"›"</span><span aria-current="page">{name}</span>
                })}
            </nav>
            <h1>{label}</h1>
            {staff.then(|| view! {
                <DetailToggle panel=panel pattern=pattern/>
                <p class="page-deck">{description}</p>
            })}
        </header>
    }
}

#[component]
pub fn WorkspaceTabs(
    sections: Vec<&'static SectionLink>,
    destination: Destination,
) -> impl IntoView {
    let groups = contextual_groups(&destination);
    let active_section = contextual_active_section(&destination);
    let selected = groups
        .iter()
        .find(|group| group.members.contains(&active_section));
    let secondary: Vec<_> = sections
        .iter()
        .copied()
        .filter(|link| selected.is_some_and(|group| group.members.contains(&link.section)))
        .collect();
    let strip = NodeRef::<leptos::html::Nav>::new();
    let active_link = NodeRef::<leptos::html::A>::new();
    Effect::new(move |_| {
        if let (Some(strip), Some(link)) = (strip.get(), active_link.get()) {
            let outer = strip.get_bounding_client_rect();
            let inner = link.get_bounding_client_rect();
            let delta = if inner.left() < outer.left() + 4.0 {
                inner.left() - outer.left() - 4.0
            } else if inner.right() > outer.right() - 4.0 {
                inner.right() - outer.right() + 4.0
            } else {
                0.0
            };
            if delta != 0.0 {
                strip.set_scroll_left(strip.scroll_left() + delta.round() as i32);
            }
        }
    });
    let shift = move |direction: i32| {
        if let Some(strip) = strip.get_untracked() {
            strip.set_scroll_left(
                strip.scroll_left() + direction * (strip.client_width() * 3 / 4).max(80),
            );
        }
    };
    view! {
        <div class="workspace-tab-band">
            <button type="button" class="secondary workspace-tab-arrow"
                aria-label="Geser tab ke kiri" on:click=move |_| shift(-1)>"‹"</button>
            <nav node_ref=strip class="portal-tabs legacy-workspace-tabs" aria-label="Bagian modul">
                {sections.iter().filter_map(|link| {
                    if let Some(group) = groups.iter().find(|group| group.members.contains(&link.section)) {
                        // Emit one primary link at the first visible member, not one per leaf.
                        let first = sections.iter().find(|item| group.members.contains(&item.section));
                        if first.is_none_or(|item| item.section != link.section) {
                            return None;
                        }
                        let active = selected.is_some_and(|item| item.id == group.id);
                        return Some(if active {
                            view! { <a node_ref=active_link class="workspace-section-link workspace-group-link" data-contextual-group=group.id href=group.href aria-current="location">{group.label}</a> }.into_any()
                        } else {
                            view! { <a class="workspace-section-link workspace-group-link" data-contextual-group=group.id href=group.href>{group.label}</a> }.into_any()
                        });
                    }
                    let active = link.section == active_section;
                    Some(if active {
                        view! { <a node_ref=active_link class="workspace-section-link" href=link.href aria-current="page">{link.label}</a> }.into_any()
                    } else {
                        view! { <a class="workspace-section-link" href=link.href>{link.label}</a> }.into_any()
                    })
                }).collect_view()}
            </nav>
            <button type="button" class="secondary workspace-tab-arrow"
                aria-label="Geser tab ke kanan" on:click=move |_| shift(1)>"›"</button>
        </div>
        {selected.map(|group| view! {
            <nav class="portal-tabs workspace-subtabs" aria-label="Subbagian modul" data-contextual-parent=group.id>
                {secondary.into_iter().map(|link| view! {
                    <a class="workspace-section-link" href=link.href aria-current=(link.section == active_section).then_some("page")>{link.label}</a>
                }).collect_view()}
            </nav>
        })}
    }
}

/// Presentation only: shared transport modules can contain different domain
/// workspaces. Do not use this classification for navigation or authorization.
pub fn workspace_pattern(destination: &Destination) -> &'static str {
    let section = destination.section.as_str();
    match destination.module {
        Module::Home => "command-center",
        Module::Patients if section == "directory" => "split",
        Module::Patients | Module::Insights => "analytical",
        Module::Quality => match section {
            "sop" => "document-evidence",
            "quality-reconciliation" | "quality-reporting" | "pic-performance" => "workflow",
            "quality-overview" | "result-unit" | "result-category" => "analytical",
            _ => "spreadsheet",
        },
        Module::Clinical => match section {
            "realcost" => "spreadsheet",
            "pathway-analysis" | "result-clinical-death" => "analytical",
            "pathway-manual" => "workflow",
            _ => "split",
        },
        Module::Safety => match section {
            "overview" | "responses" => "analytical",
            "incidents" => "split",
            _ => "workflow",
        },
        Module::Risk => match section {
            "register" => "spreadsheet",
            "overview" | "profile" | "evaluation" => "analytical",
            "connections" => "split",
            _ => "workflow",
        },
        Module::Staff => match section {
            "training" | "student-orientation" | "oppe-fppe" | "fppe" => "workflow",
            _ => "split",
        },
        Module::Analytics if section == "recommendations" => "command-center",
        Module::Analytics => "workflow",
        Module::Secretariat | Module::Nara => "document-evidence",
        Module::Settings if matches!(section, "legal" | "audit" | "mydata") => "document-evidence",
        Module::Settings => "split",
    }
}

/// Session-local presentation state; never stores a record identifier, filter,
/// permission or credential, and never changes the active route.
#[component]
pub fn WorkspaceLayoutControls(mode: RwSignal<&'static str>) -> impl IntoView {
    view! {
        <div class="workspace-layout-controls" role="group" aria-label="Tata letak ruang kerja">
            <span class="hint">"Tata letak"</span>
            {[
                ("standard", "Standar"),
                ("data", "Data"),
                ("focus", "Fokus"),
            ].into_iter().map(|(value, label)| view! {
                <button type="button" class="secondary workspace-layout-choice"
                    data-layout-choice=value
                    aria-pressed=move || (mode.get() == value).to_string()
                    on:click=move |_| mode.set(value)>{label}</button>
            }).collect_view()}
            <span class="hint workspace-focus-hint" hidden=move || mode.get() != "focus">
                "Escape atau Standar untuk memulihkan navigasi."
            </span>
        </div>
    }
}

/// One instance per destination. Row summaries never cross a navigation or enter storage.
#[derive(Clone, Copy)]
pub struct DetailPanel {
    pub open: RwSignal<bool>,
    pub row: RwSignal<Option<(usize, String)>>,
}
impl DetailPanel {
    pub fn new() -> Self {
        let wide = || {
            window()
                .match_media("(min-width: 1180px)")
                .ok()
                .flatten()
                .is_some_and(|q| q.matches())
        };
        let last = StoredValue::new(wide());
        let open = RwSignal::new(last.get_value());
        let resize = window_event_listener(leptos::ev::resize, move |_| {
            let next = wide();
            if next != last.get_value() {
                last.set_value(next);
                open.set(next);
            }
        });
        on_cleanup(move || resize.remove());
        Self {
            open,
            row: RwSignal::new(None),
        }
    }
    pub fn reveal(self) {
        self.open.set(true);
        if let Some(panel) = document().get_element_by_id("context-panel") {
            let _ = panel
                .dyn_into::<web_sys::HtmlElement>()
                .map(|node| node.focus());
        }
    }
}

#[component]
pub fn DetailToggle(panel: DetailPanel, pattern: &'static str) -> impl IntoView {
    let label = match pattern {
        "command-center" => "Command Center",
        "document-evidence" => "Document & Evidence",
        "analytical" => "Analytical",
        "workflow" => "Workflow",
        "spreadsheet" => "Spreadsheet",
        "settings" => "Settings",
        "assistant" => "Assistant",
        _ => "Split",
    };
    view! {
        <span class="pattern-chip">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m2 8 10-6 10 6-10 6zM2 14l10 6 10-6"/></svg>
            {label}
        </span>
        <button type="button" class="secondary detail-toggle" aria-controls="context-panel"
            aria-expanded=move || panel.open.get().to_string() on:click=move|_|panel.open.update(|v|*v = !*v)>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 12Q12-5 22 12Q12 29 2 12Z"/><circle cx="12" cy="12" r="3"/></svg>
            "Detail"
        </button>
    }
}

#[component]
pub fn ContextPanel(panel: DetailPanel, title: &'static str, children: Children) -> impl IntoView {
    let close = move || {
        panel.open.set(false);
        if let Ok(Some(button)) = document().query_selector(".detail-toggle") {
            let _ = button.dyn_into::<web_sys::HtmlElement>().map(|b| b.focus());
        }
    };
    view! {
        <aside id="context-panel" aria-label=title tabindex="-1" hidden=move|| !panel.open.get()
            on:keydown=move|ev|if ev.key()=="Escape"{ev.stop_propagation();close()}>
            <header><h2>{title}</h2>
                <button class="secondary" type="button" aria-label="Tutup detail" on:click=move|_|close()>
                    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 5l14 14M19 5 5 19"/></svg>
                </button>
            </header>
            <div class="context-body">{children()}</div>
        </aside>
    }
}

#[component]
pub fn ModuleDetail(
    panel: DetailPanel,
    destination: Destination,
    route: RwSignal<String>,
) -> impl IntoView {
    let (title, desc) = crate::empty_workspace::page_info(&destination);
    let tool = crate::worksheet::for_route(&destination);
    let links = crate::workspace_navigation::contextual_sections(&destination)
        .into_iter()
        .filter(|item| item.section != destination.section)
        .take(5)
        .collect::<Vec<_>>();
    let heading = match destination.module {
        Module::Quality => "Detail indikator",
        Module::Clinical => "Detail audit",
        Module::Safety => "Tata kelola keselamatan",
        Module::Risk => "Detail risiko",
        Module::Settings => "Detail pengaturan",
        Module::Patients => "Detail register",
        Module::Nara => "Panduan NARA",
        Module::Staff => "Detail kegiatan",
        Module::Secretariat => "Detail dokumen",
        _ => "Detail halaman",
    };
    view! {
        <ContextPanel panel=panel title=heading>
            <span class="context-label">{destination.module.label()}</span>
            <h3>{title}</h3>
            {if let Some(tool)=tool {
                let (name,_,help)=tool.spec();
                view!{
                    <span class="context-tag">{name}</span>
                    <p>{help}</p>
                    <div aria-live="polite">{move||panel.row.get().map(|(i,text)|view!{
                        <div class="row-result"><span class="context-label">"Baris "{i+1}</span><strong>{text}</strong></div>
                    })}</div>
                    <ol class="context-steps"><li>"Pilih periode dan muat data."</li><li>"Tambahkan atau edit baris."</li><li>"Periksa hasil dan simpan ke Neon."</li></ol>
                }.into_any()
            }else{view!{<p>{desc}</p>}.into_any()}}
            {(!links.is_empty()).then(||view!{
                <h4 class="context-label">"Halaman terkait"</h4>
                <nav class="context-links" aria-label="Navigasi detail">{links.into_iter().map(|link|view!{
                    <a href=link.href>{link.label}<span aria-hidden="true">"›"</span></a>
                }).collect_view()}</nav>
            })}
            <crate::workspace_tools::WorkspaceTools route=route/>
        </ContextPanel>
    }
}
