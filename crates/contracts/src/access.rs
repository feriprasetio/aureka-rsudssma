//! Navigation policy and fail-closed local scope checks.
//! Navigation eligibility is NOT authorization to query or mutate hospital data.
use crate::{Module, Role};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionFlags {
    pub read_directory: bool,
    pub read_performance: bool,
    pub read_pic_performance: bool,
    pub read_quality_aggregate: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct WorkspaceContext {
    pub role: Role,
    pub room_id: Option<u64>,
    pub active: bool,
    pub password_change_required: bool,
    pub permissions_ready: bool,
    pub flags: PermissionFlags,
}

impl WorkspaceContext {
    fn ready(self) -> bool {
        self.active && !self.password_change_required && self.permissions_ready
    }

    /// Preserve the source section normalization, behind a stricter session gate.
    /// The caller must still enforce actual server-side permissions for every request.
    pub fn accepted_section(self, module: Module, section: &str) -> Option<String> {
        if !self.ready() {
            return None;
        }
        use Role::*;
        let role = self.role;
        let admin = role == Admin;
        let manager = matches!(role, Admin | Pmkp | Management | Kabid | Direktur);
        let realcost = manager || role == DewanPengawas;
        let allowed = if module == Module::Clinical && section == "realcost" {
            realcost
        } else {
            module.registry_eligible(role)
        };
        if !allowed {
            return None;
        }
        let mut section = section;
        match module {
            Module::Staff => {
                let directory = self.flags.read_directory && admin;
                let team =
                    self.flags.read_directory && matches!(role, Admin | Pmkp | Pic | Validator);
                let orientation = manager || (role == Pic && self.room_id == Some(30));
                if section.is_empty() {
                    section = if directory {
                        "directory"
                    } else if team {
                        "team"
                    } else if self.flags.read_performance {
                        "oppe-fppe"
                    } else {
                        "training"
                    };
                }
                let allowed = match section {
                    "directory" => directory,
                    "team" => team,
                    "oppe-fppe" | "fppe" => self.flags.read_performance,
                    "training" => true,
                    "student-orientation" => orientation,
                    _ => false,
                };
                if !allowed {
                    return None;
                }
            }
            Module::Settings => {
                if section.is_empty() {
                    section = "profile";
                }
                let audit = matches!(role, Admin | Direktur | Pmkp);
                let legal = manager || role == DewanPengawas;
                if (matches!(section, "users" | "units" | "system") && !admin)
                    || (matches!(section, "permissions" | "audit") && !audit)
                    || (section == "legal" && !legal)
                    || (section == "mydata" && admin)
                {
                    return None;
                }
            }
            Module::Quality => {
                if section == "quality-reconciliation" && !admin && role != Pmkp {
                    return None;
                }
                if section == "pic-performance" && !self.flags.read_pic_performance {
                    return None;
                }
                if role == DewanPengawas && !matches!(section, "spm" | "sop") {
                    if !self.flags.read_quality_aggregate
                        || matches!(
                            section,
                            "profile-indicators"
                                | "quality-reconciliation"
                                | "quality-reporting"
                                | "pic-performance"
                        )
                    {
                        return None;
                    }
                    section = "quality-overview";
                }
            }
            Module::Safety => {
                let manages_safety = matches!(role, Admin | Pmkp | Management);
                if (section == "fmea-reactive" && !manages_safety)
                    || (section == "responses" && !admin)
                {
                    return None;
                }
            }
            _ => {}
        }
        Some(section.to_owned())
    }

    pub fn can_open(self, module: Module, section: &str) -> bool {
        self.accepted_section(module, section).as_deref() == Some(section)
    }
}

/// Scope returned by an independently authenticated and authorized server.
/// Deliberately non-deserializable: never construct it from client request data.
/// No role implicitly grants global access.
#[derive(Clone, Debug)]
pub enum VerifiedScope {
    Unit(u64),
    ExplicitUnits(Vec<u64>),
    AllUnits,
}

impl VerifiedScope {
    pub fn permits_unit(&self, requested: u64) -> bool {
        if requested == 0 || requested > 9_007_199_254_740_991 {
            return false;
        }
        match self {
            Self::Unit(unit) => *unit == requested,
            Self::ExplicitUnits(units) => units.contains(&requested),
            Self::AllUnits => true,
        }
    }

    pub fn permits_all_units(&self) -> bool {
        matches!(self, Self::AllUnits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pic() -> WorkspaceContext {
        WorkspaceContext {
            role: Role::Pic,
            room_id: Some(30),
            active: true,
            password_change_required: false,
            permissions_ready: true,
            flags: PermissionFlags::default(),
        }
    }

    #[test]
    fn fail_closed_before_session_ready() {
        let mut ctx = pic();
        assert!(ctx.can_open(Module::Staff, "student-orientation"));
        ctx.password_change_required = true;
        assert!(!ctx.can_open(Module::Staff, "student-orientation"));
        ctx.password_change_required = false;
        ctx.permissions_ready = false;
        assert!(!ctx.can_open(Module::Home, ""));
        ctx.permissions_ready = true;
        ctx.active = false;
        assert!(!ctx.can_open(Module::Home, ""));
    }

    #[test]
    fn unit_scope_never_implies_global_access() {
        let scope = VerifiedScope::Unit(30);
        assert!(scope.permits_unit(30));
        assert!(!scope.permits_unit(31));
        assert!(!scope.permits_all_units());
        let scope = VerifiedScope::ExplicitUnits(vec![3, 7]);
        assert!(scope.permits_unit(7));
        assert!(!scope.permits_unit(30));
        assert!(!scope.permits_all_units());
        assert!(!VerifiedScope::AllUnits.permits_unit(0));
        assert!(VerifiedScope::AllUnits.permits_all_units());
    }

    #[test]
    fn navigation_preserves_special_cases() {
        let mut ctx = pic();
        ctx.room_id = Some(31);
        assert!(!ctx.can_open(Module::Staff, "student-orientation"));
        ctx.role = Role::DewanPengawas;
        assert!(ctx.can_open(Module::Clinical, "realcost"));
        assert!(!ctx.can_open(Module::Patients, "directory"));
        assert!(!ctx.can_open(Module::Quality, "quality-overview"));
        ctx.flags.read_quality_aggregate = true;
        assert_eq!(
            ctx.accepted_section(Module::Quality, "audit-indicators")
                .as_deref(),
            Some("quality-overview")
        );
    }
}
