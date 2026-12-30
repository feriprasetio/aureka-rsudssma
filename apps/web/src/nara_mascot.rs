//! Production NARA living alpha video avatar, controlled by local Rust state.
use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NaraActivity {
    Ready,
    Reading,
    Drafting,
    Saved,
}

impl NaraActivity {
    pub fn id(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Reading => "reading",
            Self::Drafting => "drafting",
            Self::Saved => "saved",
        }
    }

    pub fn pose(self) -> &'static str {
        match self {
            Self::Ready => "idle",
            Self::Reading => "thinking",
            Self::Drafting => "drafting",
            Self::Saved => "happy",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "Siap mendampingi lintas 32 modul RSUD SSMA",
            Self::Reading => "Memindai 32 modul & menyaring PHI...",
            Self::Drafting => "Menyusun draf dokumen resmi RSUD SSMA...",
            Self::Saved => "Analisis terverifikasi bebas PHI",
        }
    }

    pub fn dock_label(self) -> &'static str {
        match self {
            Self::Ready => "Siap mendampingi",
            Self::Reading => "Menganalisis data...",
            Self::Drafting => "Menyusun draf...",
            Self::Saved => "Jawaban siap",
        }
    }
}

/// Multi-layer transparent WebM VP9 Alpha video stack for smooth crossfade
/// between idle, thinking, drafting, and happy states.
#[component]
pub fn NaraVideoStack(
    activity: RwSignal<NaraActivity>,
    #[prop(optional, into)] stack_class: String,
    #[prop(optional, into)] layer_class: String,
) -> impl IntoView {
    let stack_cls = if stack_class.is_empty() {
        "nara-video-stack".to_owned()
    } else {
        stack_class
    };
    let layer_cls = if layer_class.is_empty() {
        "nara-vid-layer".to_owned()
    } else {
        layer_class
    };
    let layer_idle = layer_cls.clone();
    let layer_thinking = layer_cls.clone();
    let layer_drafting = layer_cls.clone();
    let layer_happy = layer_cls;

    view! {
        <div class=stack_cls data-nara-pose=move || activity.get().pose()>
            <video
                data-pose="idle"
                src="./models/nara-loops/nara_idle.webm"
                poster="./models/nara-loops/nara_poster.png"
                autoplay=true
                loop=true
                muted=true
                playsinline=true
                class=move || if activity.get() == NaraActivity::Ready { format!("{layer_idle} active") } else { layer_idle.clone() }
            />
            <video
                data-pose="thinking"
                src="./models/nara-loops/nara_thinking.webm"
                autoplay=true
                loop=true
                muted=true
                playsinline=true
                class=move || if activity.get() == NaraActivity::Reading { format!("{layer_thinking} active") } else { layer_thinking.clone() }
            />
            <video
                data-pose="drafting"
                src="./models/nara-loops/nara_drafting.webm"
                autoplay=true
                loop=true
                muted=true
                playsinline=true
                class=move || if activity.get() == NaraActivity::Drafting { format!("{layer_drafting} active") } else { layer_drafting.clone() }
            />
            <video
                data-pose="happy"
                src="./models/nara-loops/nara_happy.webm"
                autoplay=true
                loop=true
                muted=true
                playsinline=true
                class=move || if activity.get() == NaraActivity::Saved { format!("{layer_happy} active") } else { layer_happy.clone() }
            />
        </div>
    }
}

#[component]
pub fn Mascot() -> impl IntoView {
    let activity = use_context::<RwSignal<NaraActivity>>()
        .unwrap_or_else(|| RwSignal::new(NaraActivity::Ready));
    view! {
        <article class="portal-card nara-mascot-card" data-nara-activity=move || activity.get().id()>
            <div class="nara-avatar-frame">
                <NaraVideoStack activity=activity stack_class="nara-mascot-video-stack" layer_class="nara-vid-layer"/>
            </div>
            <div class="nara-companion-header">
                <div class="nara-companion-copy">
                    <h3>"NARA AI"</h3>
                    <p class="nara-companion-subtitle">"Asisten mutu rumah sakit"</p>
                    <p class="nara-activity" role="status">{move || activity.get().label()}</p>
                </div>
            </div>
        </article>
    }
}
