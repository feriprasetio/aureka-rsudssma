//! Production NARA portrait, controlled by local Rust state. No GLB renderer or playback controls.
use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NaraActivity {
    Ready,
    Reading,
    Drafting,
    Saved,
}
impl NaraActivity {
    fn id(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Reading => "reading",
            Self::Drafting => "drafting",
            Self::Saved => "saved",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Ready => "Siap membantu",
            Self::Reading => "Panduan mutu dipilih",
            Self::Drafting => "Menunggu pertanyaan selesai",
            Self::Saved => "Draf dicatat di sesi lokal — belum dikirim",
        }
    }
}

#[component]
pub fn Mascot() -> impl IntoView {
    let activity = use_context::<RwSignal<NaraActivity>>()
        .unwrap_or_else(|| RwSignal::new(NaraActivity::Ready));
    view! {
        <article class="portal-card nara-mascot-card" data-nara-activity=move || activity.get().id()>
            <div class="nara-avatar-frame">
                <img class="nara-avatar" src="./models/nara-tengkawang-portrait.webp"
                    alt="Avatar NARA" width="152" height="177" decoding="async"/>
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
