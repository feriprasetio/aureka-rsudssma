//! Request boundary shared with the legacy INM, SPM and public-dashboard contracts.
//! Business authorization and data access remain in the Worker handlers.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum QualityRoute {
    Inm,
    Spm,
    PublicDashboard,
}

#[derive(Clone, Copy)]
pub(crate) enum RequestMethod {
    Get,
    Post,
    Options,
    Other,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum RequestDisposition {
    Dispatch,
    Preflight,
    Reject(u16, &'static str),
}

pub(crate) const CLOUDFLARE_PAGES_ORIGIN: &str = "https://aureka-rsudssma.pages.dev";
pub(crate) const GITHUB_PAGES_ORIGIN: &str = "https://feriprasetio.github.io";

impl QualityRoute {
    /// The GitHub Pages origin is trusted only for the credential-free public feed.
    /// Keep the existing calculator allowlist unchanged.
    pub(crate) fn allows_origin(self, origin: &str) -> bool {
        origin == CLOUDFLARE_PAGES_ORIGIN
            || (self == Self::PublicDashboard && origin == GITHUB_PAGES_ORIGIN)
    }

    pub(crate) fn from_path(path: &str) -> Option<Self> {
        match path {
            "/functions/v1/aureka-inm-calculate" => Some(Self::Inm),
            "/functions/v1/aureka-spm-source" => Some(Self::Spm),
            "/functions/v1/aureka-public-dashboard" => Some(Self::PublicDashboard),
            _ => None,
        }
    }

    pub(crate) fn request(self, method: RequestMethod, has_query: bool) -> RequestDisposition {
        use RequestDisposition::{Dispatch, Preflight, Reject};
        use RequestMethod::{Get, Options, Post};
        match (self, method, has_query) {
            (_, Options, _) => Preflight,
            (Self::PublicDashboard, Get, false) => Dispatch,
            (Self::PublicDashboard, _, _) => Reject(400, "Permintaan tidak tersedia."),
            (_, Post, false) => Dispatch,
            // The target intentionally continues to reject calculator query parameters.
            (_, Post, true) => Reject(400, "invalid_request"),
            _ => Reject(405, "Metode tidak tersedia."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RequestDisposition::{Dispatch, Preflight, Reject};
    use RequestMethod::{Get, Options, Other, Post};

    #[test]
    fn github_pages_is_allowed_for_the_public_feed_only() {
        for route in [QualityRoute::Inm, QualityRoute::Spm] {
            assert!(route.allows_origin(CLOUDFLARE_PAGES_ORIGIN));
            assert!(!route.allows_origin(GITHUB_PAGES_ORIGIN));
        }
        let route = QualityRoute::PublicDashboard;
        assert!(route.allows_origin(CLOUDFLARE_PAGES_ORIGIN));
        assert!(route.allows_origin(GITHUB_PAGES_ORIGIN));
        for origin in [
            "null",
            "http://feriprasetio.github.io",
            "https://feriprasetio.github.io.evil.example",
            "https://feriprasetio.github.io/aureka-rsudssma/",
            "https://another-owner.github.io",
        ] {
            assert!(!route.allows_origin(origin));
        }
    }

    #[test]
    fn exact_legacy_routes_only() {
        assert_eq!(
            QualityRoute::from_path("/functions/v1/aureka-inm-calculate"),
            Some(QualityRoute::Inm)
        );
        assert_eq!(
            QualityRoute::from_path("/functions/v1/aureka-spm-source"),
            Some(QualityRoute::Spm)
        );
        assert_eq!(
            QualityRoute::from_path("/functions/v1/aureka-public-dashboard"),
            Some(QualityRoute::PublicDashboard)
        );
        assert_eq!(
            QualityRoute::from_path("/functions/v1/aureka-public-dashboard/"),
            None
        );
    }

    #[test]
    fn calculators_preserve_method_error_and_require_request_body_transport() {
        for route in [QualityRoute::Inm, QualityRoute::Spm] {
            assert_eq!(route.request(Post, false), Dispatch);
            assert_eq!(route.request(Post, true), Reject(400, "invalid_request"));
            for method in [Get, Other] {
                for has_query in [false, true] {
                    assert_eq!(
                        route.request(method, has_query),
                        Reject(405, "Metode tidak tersedia.")
                    );
                }
            }
        }
    }

    #[test]
    fn public_dashboard_is_get_only_and_rejects_query() {
        let route = QualityRoute::PublicDashboard;
        assert_eq!(route.request(Get, false), Dispatch);
        for (method, has_query) in [(Get, true), (Post, false), (Other, false)] {
            assert_eq!(
                route.request(method, has_query),
                Reject(400, "Permintaan tidak tersedia.")
            );
        }
    }

    #[test]
    fn all_legacy_routes_accept_preflight_before_query_checks() {
        for route in [
            QualityRoute::Inm,
            QualityRoute::Spm,
            QualityRoute::PublicDashboard,
        ] {
            for has_query in [false, true] {
                assert_eq!(route.request(Options, has_query), Preflight);
            }
        }
    }
}
