#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
fn main() {
    use leptos::{mount::mount_to_body, prelude::*};

    mount_to_body(|| {
        view! {
            <main aria-label="AUREKA">
                <h1>"AUREKA"</h1>
                <p>"Hospital Quality Intelligence"</p>
            </main>
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
