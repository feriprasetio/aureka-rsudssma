//! Staff enrollment form rules from the legacy HomeClient. No I/O,
//! identity creation, password logging, or workspace authorization.

#[derive(Debug, PartialEq, Eq)]
pub enum EnrollmentField {
    FullName,
    PrimaryUnit,
    Username,
    Email,
    PasswordLength,
}

#[derive(Debug, PartialEq, Eq)]
pub struct EnrollmentMetadata {
    pub full_name: String,
    pub primary_unit_id: i64,
    pub username: String,
    pub email: String,
}

/// active_units must come from the server's approved active-unit catalog at
/// submission. This validates shape only; the provider must verify ownership.
pub fn validate_metadata(
    full_name: &str,
    primary_unit_id: i64,
    username: &str,
    email: &str,
    active_units: &[i64],
) -> Result<EnrollmentMetadata, EnrollmentField> {
    let full_name = full_name.trim();
    if full_name.is_empty() {
        return Err(EnrollmentField::FullName);
    }
    if primary_unit_id <= 0 || !active_units.contains(&primary_unit_id) {
        return Err(EnrollmentField::PrimaryUnit);
    }

    let username = username.trim().to_ascii_lowercase();
    if !(3..=30).contains(&username.len())
        || !username.as_bytes()[0].is_ascii_alphanumeric()
        || !username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(EnrollmentField::Username);
    }

    let email = email.trim();
    if !email_shape_ok(email) {
        return Err(EnrollmentField::Email);
    }

    Ok(EnrollmentMetadata {
        full_name: full_name.to_owned(),
        primary_unit_id,
        username,
        email: email.to_owned(),
    })
}

fn email_shape_ok(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.contains('@')
        && domain
            .rfind('.')
            .is_some_and(|dot| dot > 0 && dot + 1 < domain.len())
        && !email.chars().any(char::is_whitespace)
}

/// Matches legacy JavaScript string-length validation without retaining the
/// password in enrollment metadata. The identity provider owns credential handling.
pub fn validate_password_length(password: &str) -> Result<(), EnrollmentField> {
    if (12..=128).contains(&password.encode_utf16().count()) {
        Ok(())
    } else {
        Err(EnrollmentField::PasswordLength)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum EnrollmentStage {
    VerifyEmail,
    AwaitUnitActivation,
    ReadyForSignIn,
}

/// A presentation state computed using authoritative provider and activation
/// facts. This is not a grant; never use browser-supplied flags for authorization.
pub fn enrollment_stage(verified_email: bool, activated_profile_and_unit: bool) -> EnrollmentStage {
    match (verified_email, activated_profile_and_unit) {
        (false, _) => EnrollmentStage::VerifyEmail,
        (true, false) => EnrollmentStage::AwaitUnitActivation,
        (true, true) => EnrollmentStage::ReadyForSignIn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_approved_unit_metadata_without_credentials_or_roles() {
        let result = validate_metadata(
            " Staf Contoh ",
            2,
            " PIC-UGD_1 ",
            " Pic.Example@example.invalid ",
            &[2, 7],
        )
        .expect("valid synthetic registration");
        assert_eq!(result.full_name, "Staf Contoh");
        assert_eq!(result.primary_unit_id, 2);
        assert_eq!(result.username, "pic-ugd_1");
        assert_eq!(result.email, "Pic.Example@example.invalid");
    }

    #[test]
    fn rejects_invalid_workflow_inputs() {
        for (name, unit, username, email, field) in [
            ("  ", 2, "staf", "a@b.invalid", EnrollmentField::FullName),
            (
                "Staf",
                3,
                "staf",
                "a@b.invalid",
                EnrollmentField::PrimaryUnit,
            ),
            ("Staf", 2, "-staf", "a@b.invalid", EnrollmentField::Username),
            ("Staf", 2, "staf", "a@b", EnrollmentField::Email),
            ("Staf", 2, "staf", "a@b@c.invalid", EnrollmentField::Email),
        ] {
            assert_eq!(
                validate_metadata(name, unit, username, email, &[2]),
                Err(field)
            );
        }
    }

    #[test]
    fn matches_password_length_boundaries_without_returning_secret() {
        assert_eq!(
            validate_password_length("x".repeat(11).as_str()),
            Err(EnrollmentField::PasswordLength)
        );
        assert_eq!(validate_password_length("x".repeat(12).as_str()), Ok(()));
        assert_eq!(validate_password_length("x".repeat(128).as_str()), Ok(()));
        assert_eq!(
            validate_password_length("x".repeat(129).as_str()),
            Err(EnrollmentField::PasswordLength)
        );
        assert_eq!(validate_password_length("😀".repeat(6).as_str()), Ok(()));
    }

    #[test]
    fn verification_and_activation_are_both_required_for_ready_state() {
        assert_eq!(enrollment_stage(false, false), EnrollmentStage::VerifyEmail);
        assert_eq!(enrollment_stage(false, true), EnrollmentStage::VerifyEmail);
        assert_eq!(
            enrollment_stage(true, false),
            EnrollmentStage::AwaitUnitActivation
        );
        assert_eq!(
            enrollment_stage(true, true),
            EnrollmentStage::ReadyForSignIn
        );
    }
}
