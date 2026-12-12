//! Synthetic-only acceptance oracle for the server-side staff enrollment boundary.
//! Legacy source: HomeClient.tsx at 2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311;
//! provider verification and independent PMKP activation are separate.
//! Not a security implementation, public endpoint, grant, or migration.
//! A real adapter must verify claims, load current scope under forced RLS, and
//! apply review + application linkage + sanitized audit in one transaction.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Identity<'a> {
    issuer: &'a str,
    subject: &'a str,
}

#[derive(Clone, Copy)]
struct ProviderEvidence<'a> {
    // This value represents the result of signature, issuer, audience, expiry,
    // and verified email checks; none of it comes from a request body.
    verified_identity: Option<Identity<'a>>,
}

#[derive(Clone, Copy)]
struct Pending<'a> {
    identity: Identity<'a>,
    room: u64,
    revision: u64,
}

#[derive(Debug, Eq, PartialEq)]
enum Submission {
    QueueForReview,
    AlreadyPending,
    Denied,
}

fn submit(
    expected_issuer: &str,
    proof: ProviderEvidence<'_>,
    requested_room: u64,
    active_rooms: &[u64],
    existing_request: Option<Pending<'_>>,
    already_linked: bool,
) -> Submission {
    let Some(identity) = proof.verified_identity else {
        return Submission::Denied;
    };
    if identity.issuer != expected_issuer
        || identity.subject.is_empty()
        || already_linked
        || requested_room == 0
        || !active_rooms.contains(&requested_room)
    {
        return Submission::Denied;
    }
    match existing_request {
        None => Submission::QueueForReview,
        Some(row) if row.identity == identity && row.room == requested_room => {
            Submission::AlreadyPending
        }
        Some(_) => Submission::Denied,
    }
}

#[derive(Clone, Copy)]
struct Review<'a> {
    // All fields are verified within the review transaction. No requested role.
    reviewer: Identity<'a>,
    may_approve_staff: bool,
    reviewed_revision: u64,
    authorized_rooms: &'a [u64],
}

fn may_prepare_staff_activation(
    request: Pending<'_>,
    proof: ProviderEvidence<'_>,
    review: Review<'_>,
    active_rooms: &[u64],
    already_linked: bool,
) -> bool {
    proof.verified_identity == Some(request.identity)
        && !already_linked
        && request.revision > 0
        && request.room > 0
        && review.reviewer != request.identity
        && review.may_approve_staff
        && request.revision == review.reviewed_revision
        && review.authorized_rooms.contains(&request.room)
        && active_rooms.contains(&request.room)
}

const ISSUER: &str = "https://synthetic-neon.invalid";
const APPLICANT: Identity<'static> = Identity {
    issuer: ISSUER,
    subject: "synthetic-applicant-subject",
};
const REVIEWER: Identity<'static> = Identity {
    issuer: ISSUER,
    subject: "synthetic-reviewer-subject",
};
const PROOF: ProviderEvidence<'static> = ProviderEvidence {
    verified_identity: Some(APPLICANT),
};
const PENDING: Pending<'static> = Pending {
    identity: APPLICANT,
    room: 30,
    revision: 2,
};
const REVIEW: Review<'static> = Review {
    reviewer: REVIEWER,
    may_approve_staff: true,
    reviewed_revision: 2,
    authorized_rooms: &[30],
};

#[test]
fn verified_submission_is_pending_and_idempotent_only_for_the_same_subject_and_unit() {
    let result = submit(ISSUER, PROOF, 30, &[30], None, false);
    assert_eq!(result, Submission::QueueForReview);
    let result = submit(ISSUER, PROOF, 30, &[30], Some(PENDING), false);
    assert_eq!(result, Submission::AlreadyPending);
    let result = submit(ISSUER, PROOF, 31, &[30, 31], Some(PENDING), false);
    assert_eq!(result, Submission::Denied);
}

#[test]
fn submission_requires_exact_verified_issuer_and_active_unit_without_existing_link() {
    let unverified = ProviderEvidence {
        verified_identity: None,
    };
    let result = submit(ISSUER, unverified, 30, &[30], None, false);
    assert_eq!(result, Submission::Denied);
    let result = submit("https://other.invalid", PROOF, 30, &[30], None, false);
    assert_eq!(result, Submission::Denied);
    let result = submit(ISSUER, PROOF, 30, &[31], None, false);
    assert_eq!(result, Submission::Denied);
    let result = submit(ISSUER, PROOF, 30, &[30], None, true);
    assert_eq!(result, Submission::Denied);
}

#[test]
fn activation_plan_needs_independent_scoped_authority_and_fresh_subject_evidence() {
    assert!(may_prepare_staff_activation(
        PENDING,
        PROOF,
        REVIEW,
        &[30],
        false
    ));
    let denied = [
        Review {
            reviewer: APPLICANT,
            ..REVIEW
        },
        Review {
            may_approve_staff: false,
            ..REVIEW
        },
        Review {
            reviewed_revision: 1,
            ..REVIEW
        },
        Review {
            authorized_rooms: &[31],
            ..REVIEW
        },
    ];
    for review in denied {
        assert!(!may_prepare_staff_activation(
            PENDING,
            PROOF,
            review,
            &[30],
            false
        ));
    }
    let changed = ProviderEvidence {
        verified_identity: Some(REVIEWER),
    };
    assert!(!may_prepare_staff_activation(
        PENDING,
        changed,
        REVIEW,
        &[30],
        false
    ));
    assert!(!may_prepare_staff_activation(
        PENDING,
        PROOF,
        REVIEW,
        &[31],
        false
    ));
    assert!(!may_prepare_staff_activation(
        PENDING,
        PROOF,
        REVIEW,
        &[30],
        true
    ));
}
