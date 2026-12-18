//! Shared presentation components; canonical routes and authorization are unchanged.
use crate::workspace_navigation::{
    LEGACY_GROUPS, SectionLink, active_legacy_href, contextual_active_section, contextual_groups,
};
use aureka_contracts::{Module, navigation::Destination};
use leptos::prelude::*;

#[component]
pub fn WorkspaceHeading(destination: Destination) -> impl IntoView {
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
