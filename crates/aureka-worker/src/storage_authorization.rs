//! Storage authorization candidate, separate from transport and object keys.
//! Inputs must be resolved from live server-side session and authoritative
//! metadata in one transaction. Never deserialize these facts from a request.
//! No runtime grants or route activation are part of this candidate.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Read,
    Create,
    Replace,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope {
    RoomDocument(u64),
    GlobalDocument,
    GlobalMeeting {
        active_meeting: bool,
    },
    Spo,
    Export {
        owner_matches: bool,
    },
    Workbook(u64),
    Nara {
        owner_matches: bool,
        active_attachment_session: bool,
    },
}

struct Actor<'a> {
    // A verified and unexpired session, active account and active app role.
    verified: bool,
    password_rotation_complete: bool,
    role: &'a str,
    active_rooms: &'a [u64],
}

impl Actor<'_> {
    fn has_room(&self, room: u64) -> bool {
        room > 0 && (matches!(self.role, "ADMIN" | "PMKP") || self.active_rooms.contains(&room))
    }

    fn manages_workspace(&self) -> bool {
        matches!(self.role, "ADMIN" | "PMKP" | "MANAGEMENT")
    }

    fn manages_documents(&self) -> bool {
        matches!(self.role, "ADMIN" | "PMKP")
    }

    fn approves_documents(&self) -> bool {
        matches!(
            self.role,
            "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID" | "DIREKTUR" | "DEWAN_PENGAWAS"
        )
    }

    fn processes_spo(&self) -> bool {
        matches!(
            self.role,
            "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID" | "DIREKTUR"
        )
    }
}

// A positive result is necessary, not sufficient: the gateway must still
// enforce object existence, ownership, content checks, audit and retention.
// Replace means create a new immutable version; never overwrite the R2 key.
fn allows(actor: &Actor<'_>, scope: Scope, op: Operation, deletion_approved: bool) -> bool {
    use Operation::{Create, Delete, Read, Replace};
    if !actor.verified || !actor.password_rotation_complete || actor.role.is_empty() {
        return false;
    }
    if op == Delete && !deletion_approved {
        return false;
    }
    match (scope, op) {
        (Scope::RoomDocument(room), Read) => actor.has_room(room),
        (Scope::RoomDocument(room), Create | Replace) => {
            actor.has_room(room) && actor.manages_workspace()
        }
        (Scope::RoomDocument(room), Delete) => actor.has_room(room) && actor.role == "ADMIN",
        (Scope::GlobalDocument, Read) => actor.approves_documents(),
        (Scope::GlobalDocument, Create | Replace) => actor.manages_documents(),
        (Scope::GlobalDocument, Delete) => actor.role == "ADMIN",
        (Scope::GlobalMeeting { active_meeting }, Read) => {
            active_meeting && actor.approves_documents()
        }
        (Scope::GlobalMeeting { active_meeting }, Create) => {
            active_meeting && actor.manages_workspace()
        }
        (Scope::GlobalMeeting { active_meeting }, Replace) => {
            active_meeting && actor.manages_documents()
        }
        (Scope::GlobalMeeting { active_meeting }, Delete) => {
            active_meeting && actor.role == "ADMIN"
        }
        (Scope::Spo, Read) => {
            actor.approves_documents() || matches!(actor.role, "PIC" | "VALIDATOR")
        }
        (Scope::Spo, Create | Replace) => actor.processes_spo(),
        (Scope::Spo, Delete) => actor.manages_documents(),
        (Scope::Export { owner_matches }, Read) => owner_matches || actor.approves_documents(),
        (Scope::Export { owner_matches }, Create) => owner_matches,
        (Scope::Export { .. }, Replace) => false,
        (Scope::Export { owner_matches }, Delete) => owner_matches || actor.role == "ADMIN",
        (Scope::Workbook(room), Read) => actor.has_room(room),
        (Scope::Workbook(room), Create) => actor.has_room(room) && actor.manages_documents(),
        (Scope::Workbook(_), Replace | Delete) => false,
        (
            Scope::Nara {
                owner_matches,
                active_attachment_session,
            },
            _,
        ) => owner_matches && active_attachment_session,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(role: &str) -> Actor<'_> {
        Actor {
            verified: true,
            password_rotation_complete: true,
            role,
            active_rooms: &[30],
        }
    }

    #[test]
    fn invalid_or_revoked_session_and_password_rotation_fail_closed() {
        let mut a = actor("ADMIN");
        for (verified, rotated) in [(false, true), (true, false), (false, false)] {
            a.verified = verified;
            a.password_rotation_complete = rotated;
            for op in [
                Operation::Read,
                Operation::Create,
                Operation::Replace,
                Operation::Delete,
            ] {
                assert!(!allows(&a, Scope::GlobalDocument, op, true));
            }
        }
    }

    #[test]
    fn rooms_and_privileged_roles_are_scoped() {
        let pic = actor("PIC");
        assert!(allows(
            &pic,
            Scope::RoomDocument(30),
            Operation::Read,
            false
        ));
        assert!(!allows(
            &pic,
            Scope::RoomDocument(31),
            Operation::Read,
            false
        ));
        assert!(!allows(
            &pic,
            Scope::RoomDocument(30),
            Operation::Create,
            false
        ));
        let manager = actor("MANAGEMENT");
        assert!(allows(
            &manager,
            Scope::RoomDocument(30),
            Operation::Create,
            false
        ));
        assert!(!allows(
            &manager,
            Scope::RoomDocument(31),
            Operation::Replace,
            false
        ));
        assert!(allows(
            &actor("PMKP"),
            Scope::RoomDocument(31),
            Operation::Read,
            false
        ));
        assert!(!allows(
            &actor("ADMIN"),
            Scope::RoomDocument(0),
            Operation::Read,
            false
        ));
    }

    #[test]
    fn export_and_nara_ownership_are_not_client_permissions() {
        let pic = actor("PIC");
        let export = Scope::Export {
            owner_matches: false,
        };
        assert!(!allows(&pic, export, Operation::Read, false));
        assert!(allows(&actor("MANAGEMENT"), export, Operation::Read, false));
        assert!(!allows(&actor("ADMIN"), export, Operation::Create, false));
        let own = Scope::Export {
            owner_matches: true,
        };
        assert!(allows(&pic, own, Operation::Create, false));
        assert!(!allows(&pic, own, Operation::Replace, false));
        for owner in [false, true] {
            for active in [false, true] {
                let scope = Scope::Nara {
                    owner_matches: owner,
                    active_attachment_session: active,
                };
                assert_eq!(
                    allows(&pic, scope, Operation::Create, false),
                    owner && active
                );
                assert_eq!(allows(&pic, scope, Operation::Read, false), owner && active);
            }
        }
    }

    #[test]
    fn global_spo_and_workbook_policies_and_retention() {
        let admin = actor("ADMIN");
        let pmkp = actor("PMKP");
        let pic = actor("PIC");
        assert!(!allows(&pic, Scope::GlobalDocument, Operation::Read, false));
        assert!(allows(&pic, Scope::Spo, Operation::Read, false));
        assert!(!allows(&pic, Scope::Spo, Operation::Create, false));
        assert!(allows(&pmkp, Scope::Spo, Operation::Create, false));
        let meeting = Scope::GlobalMeeting {
            active_meeting: false,
        };
        assert!(!allows(&admin, meeting, Operation::Create, true));
        assert!(allows(&pmkp, Scope::Workbook(30), Operation::Create, false));
        assert!(!allows(
            &admin,
            Scope::Workbook(30),
            Operation::Delete,
            true
        ));
        assert!(!allows(
            &admin,
            Scope::GlobalDocument,
            Operation::Delete,
            false
        ));
        assert!(allows(
            &admin,
            Scope::GlobalDocument,
            Operation::Delete,
            true
        ));
    }
}
