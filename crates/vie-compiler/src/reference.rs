//! Internal reference types and CFG-aware region constraints.
//!
//! This module does not add parser syntax or an LLVM ABI. A reference value is
//! only usable when its origin loan is represented in the verified HIR/Perify CFG.
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use vie_syntax::{ReferenceKind, RegionId, Type};

#[derive(Clone, Debug, PartialEq)]
pub struct StoredReferenceField {
    pub path: Vec<u32>,
    pub kind: ReferenceKind,
    pub referent: Type,
}

/// Collect all direct and nested reference fields in a type, in field-index path order.
pub fn collect_stored_references(
    ty: &Type,
    structs: &[vie_syntax::StructDecl],
) -> Vec<StoredReferenceField> {
    fn walk(
        ty: &Type,
        structs: &[vie_syntax::StructDecl],
        prefix: &mut Vec<u32>,
        seen: &mut HashSet<String>,
        out: &mut Vec<StoredReferenceField>,
    ) {
        match ty {
            Type::Reference { kind, referent, .. } => {
                out.push(StoredReferenceField {
                    path: prefix.clone(),
                    kind: *kind,
                    referent: referent.as_ref().clone(),
                });
            }
            Type::Struct(name) => {
                if !seen.insert(name.clone()) {
                    return;
                }
                if let Some(decl) = structs.iter().find(|s| s.name == *name) {
                    for (index, field) in decl.fields.iter().enumerate() {
                        prefix.push(index as u32);
                        walk(&field.ty, structs, prefix, seen, out);
                        prefix.pop();
                    }
                }
                seen.remove(name);
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut prefix = Vec::new();
    let mut seen = HashSet::new();
    walk(ty, structs, &mut prefix, &mut seen, &mut out);
    out
}

pub fn has_exclusive_stored_reference(ty: &Type, structs: &[vie_syntax::StructDecl]) -> bool {
    collect_stored_references(ty, structs)
        .into_iter()
        .any(|field| field.kind == ReferenceKind::Exclusive)
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReferenceType {
    pub kind: ReferenceKind,
    pub referent: Box<Type>,
    pub region: RegionId,
}

impl ReferenceType {
    pub fn new(
        kind: ReferenceKind,
        referent: Type,
        region: RegionId,
    ) -> Result<Self, &'static str> {
        if referent == Type::Void {
            return Err("reference tidak dapat menunjuk nilai void");
        }
        if matches!(referent, Type::Reference { .. }) {
            return Err("reference bertingkat belum didukung");
        }
        Ok(Self {
            kind,
            referent: Box::new(referent),
            region,
        })
    }

    pub fn as_type(&self) -> Type {
        Type::Reference {
            kind: self.kind,
            referent: self.referent.clone(),
            region: self.region,
        }
    }
}

/// Reference parameter compatibility is invariant in kind and referent. The
/// concrete caller region is instantiated at the call site, so signature region
/// identity is intentionally not compared here.
pub fn parameter_compatible(actual: &Type, expected: &Type) -> bool {
    match (actual, expected) {
        (
            Type::Reference {
                kind: actual_kind,
                referent: actual_type,
                ..
            },
            Type::Reference {
                kind: expected_kind,
                referent: expected_type,
                ..
            },
        ) => actual_kind == expected_kind && actual_type == expected_type,
        _ => false,
    }
}

/// Alias decisions for arguments are based on the origin loan, not their
/// signature region. Shared aliases may be repeated; any repeated origin that
/// includes an exclusive reference is rejected conservatively.
pub fn conflicting_arguments(references: &[(RegionId, ReferenceKind)]) -> bool {
    let mut seen = HashMap::new();
    references.iter().any(|(region, kind)| {
        seen.insert(*region, *kind).is_some_and(|previous| {
            previous == ReferenceKind::Exclusive || *kind == ReferenceKind::Exclusive
        })
    })
}

/// A function reference result names the parameter whose caller-owned loan it aliases.
/// Signature regions are symbolic and never stand in for a caller loan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReturnOrigin {
    pub parameter_index: usize,
    pub signature_region: RegionId,
}

/// Resolve a result region to exactly one reference parameter.
pub fn resolve_return_origin(result: &Type, parameters: &[Type]) -> Option<ReturnOrigin> {
    let Type::Reference { region, .. } = result else {
        return None;
    };
    let mut matches = parameters
        .iter()
        .enumerate()
        .filter_map(|(index, ty)| match ty {
            Type::Reference {
                region: candidate, ..
            } if candidate == region => Some(index),
            _ => None,
        });
    let parameter_index = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(ReturnOrigin {
        parameter_index,
        signature_region: *region,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionOrigin {
    pub owner: u32,
    pub loan: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionDecl {
    pub id: RegionId,
    pub origin: RegionOrigin,
    pub parent: Option<RegionId>,
}

/// May/must state is merged separately so a region present on just one branch
/// cannot become definitely usable after a join.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegionFlowState {
    pub may_active: BTreeSet<RegionId>,
    pub definitely_active: BTreeSet<RegionId>,
    pub invalid_owners: BTreeSet<u32>,
}

impl RegionFlowState {
    pub fn join(left: &Self, right: &Self) -> Self {
        Self {
            may_active: left.may_active.union(&right.may_active).copied().collect(),
            definitely_active: left
                .definitely_active
                .intersection(&right.definitely_active)
                .copied()
                .collect(),
            invalid_owners: left
                .invalid_owners
                .union(&right.invalid_owners)
                .copied()
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RegionSolver {
    regions: HashMap<RegionId, RegionDecl>,
    outlives: HashSet<(RegionId, RegionId)>,
}

impl RegionSolver {
    pub fn declare(&mut self, decl: RegionDecl) -> Result<(), &'static str> {
        if self.regions.contains_key(&decl.id) {
            return Err("identitas region digunakan lebih dari sekali");
        }
        if let Some(parent) = decl.parent {
            if !self.regions.contains_key(&parent) {
                return Err("parent region belum terdaftar");
            }
            let parent_origin = self.regions[&parent].origin;
            if parent_origin.owner != decl.origin.owner && parent_origin.loan != decl.origin.loan {
                return Err("child region tidak berasal dari owner atau loan parent");
            }
            self.outlives.insert((parent, decl.id));
        }
        self.regions.insert(decl.id, decl);
        Ok(())
    }

    pub fn require_outlives(
        &mut self,
        longer: RegionId,
        shorter: RegionId,
    ) -> Result<(), &'static str> {
        if !self.regions.contains_key(&longer) || !self.regions.contains_key(&shorter) {
            return Err("constraint memakai region yang belum terdaftar");
        }
        self.outlives.insert((longer, shorter));
        if self.reaches(shorter, longer) && longer != shorter {
            self.outlives.remove(&(longer, shorter));
            return Err("constraint outlives membentuk siklus");
        }
        Ok(())
    }

    pub fn outlives(&self, longer: RegionId, shorter: RegionId) -> bool {
        longer == shorter || self.reaches(longer, shorter)
    }

    pub fn validate_use(
        &self,
        region: RegionId,
        state: &RegionFlowState,
    ) -> Result<RegionOrigin, &'static str> {
        let decl = self
            .regions
            .get(&region)
            .ok_or("region reference tidak dikenal")?;
        if !state.definitely_active.contains(&region) {
            return Err("region tidak definitely-active pada titik penggunaan");
        }
        if state.invalid_owners.contains(&decl.origin.owner) {
            return Err("owner region telah dipindah atau diinvalidasi");
        }
        let mut parent = decl.parent;
        while let Some(id) = parent {
            if !state.definitely_active.contains(&id) {
                return Err("parent region tidak aktif; child tidak boleh hidup sendiri");
            }
            parent = self.regions.get(&id).and_then(|item| item.parent);
        }
        Ok(decl.origin)
    }

    pub fn end_region(
        &self,
        region: RegionId,
        state: &mut RegionFlowState,
    ) -> Result<(), &'static str> {
        if !self.regions.contains_key(&region) {
            return Err("region yang diakhiri tidak dikenal");
        }
        if state.may_active.iter().any(|child| {
            self.regions
                .get(child)
                .is_some_and(|decl| decl.parent == Some(region))
        }) {
            return Err("parent region tidak dapat berakhir saat child masih mungkin aktif");
        }
        state.may_active.remove(&region);
        state.definitely_active.remove(&region);
        Ok(())
    }

    pub fn invalidate_owner(
        &self,
        owner: u32,
        state: &mut RegionFlowState,
    ) -> Result<(), &'static str> {
        if state.may_active.iter().any(|id| {
            self.regions
                .get(id)
                .is_some_and(|r| r.origin.owner == owner)
        }) {
            return Err("owner masih dipinjam pada setidaknya satu jalur CFG");
        }
        state.invalid_owners.insert(owner);
        Ok(())
    }

    pub fn region(&self, id: RegionId) -> Option<RegionDecl> {
        self.regions.get(&id).copied()
    }

    fn reaches(&self, from: RegionId, to: RegionId) -> bool {
        let mut pending = VecDeque::from([from]);
        let mut seen = HashSet::new();
        while let Some(current) = pending.pop_front() {
            if !seen.insert(current) {
                continue;
            }
            for (_, next) in self
                .outlives
                .iter()
                .filter(|(longer, _)| *longer == current)
            {
                if *next == to {
                    return true;
                }
                pending.push_back(*next);
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl(id: u32, owner: u32, loan: u32, parent: Option<u32>) -> RegionDecl {
        RegionDecl {
            id: RegionId(id),
            origin: RegionOrigin { owner, loan },
            parent: parent.map(RegionId),
        }
    }

    #[test]
    fn reference_type_preserves_kind_referent_and_region() {
        let shared = ReferenceType::new(ReferenceKind::Shared, Type::I32, RegionId(4)).unwrap();
        let exclusive =
            ReferenceType::new(ReferenceKind::Exclusive, Type::I32, RegionId(4)).unwrap();
        assert_ne!(shared.as_type(), exclusive.as_type());
        assert_eq!(*shared.referent, Type::I32);
        assert_eq!(shared.region, RegionId(4));
        assert!(ReferenceType::new(ReferenceKind::Shared, Type::Void, RegionId(0)).is_err());
        assert!(ReferenceType::new(ReferenceKind::Shared, shared.as_type(), RegionId(5)).is_err());
    }

    #[test]
    fn region_parent_child_and_outlives_constraints_are_checked() {
        let mut regions = RegionSolver::default();
        regions.declare(decl(1, 10, 1, None)).unwrap();
        regions.declare(decl(2, 10, 2, Some(1))).unwrap();
        assert!(regions.outlives(RegionId(1), RegionId(2)));
        assert!(regions.require_outlives(RegionId(2), RegionId(1)).is_err());
        assert!(regions.declare(decl(3, 99, 3, Some(1))).is_err());
    }

    #[test]
    fn region_join_is_may_union_and_definite_intersection() {
        let left = RegionFlowState {
            may_active: [RegionId(1), RegionId(2)].into_iter().collect(),
            definitely_active: [RegionId(1), RegionId(2)].into_iter().collect(),
            invalid_owners: [7].into_iter().collect(),
        };
        let right = RegionFlowState {
            may_active: [RegionId(1), RegionId(3)].into_iter().collect(),
            definitely_active: [RegionId(1)].into_iter().collect(),
            invalid_owners: [8].into_iter().collect(),
        };
        let joined = RegionFlowState::join(&left, &right);
        assert_eq!(
            joined.may_active,
            [RegionId(1), RegionId(2), RegionId(3)]
                .into_iter()
                .collect()
        );
        assert_eq!(
            joined.definitely_active,
            [RegionId(1)].into_iter().collect()
        );
        assert_eq!(joined.invalid_owners, [7, 8].into_iter().collect());
    }

    #[test]
    fn active_child_requires_active_parent_and_owner_cannot_be_invalidated() {
        let mut regions = RegionSolver::default();
        regions.declare(decl(1, 10, 1, None)).unwrap();
        regions.declare(decl(2, 10, 2, Some(1))).unwrap();
        let mut state = RegionFlowState {
            may_active: [RegionId(1), RegionId(2)].into_iter().collect(),
            definitely_active: [RegionId(1), RegionId(2)].into_iter().collect(),
            ..RegionFlowState::default()
        };
        assert_eq!(regions.validate_use(RegionId(2), &state).unwrap().owner, 10);
        assert!(regions.invalidate_owner(10, &mut state).is_err());
        state.definitely_active.remove(&RegionId(1));
        assert!(regions.validate_use(RegionId(2), &state).is_err());
    }

    #[test]
    fn loop_join_reaches_a_conservative_may_active_fixed_point() {
        let entry = RegionFlowState::default();
        let body = RegionFlowState {
            may_active: [RegionId(9)].into_iter().collect(),
            definitely_active: [RegionId(9)].into_iter().collect(),
            ..RegionFlowState::default()
        };
        let mut head = entry.clone();
        for _ in 0..8 {
            let next = RegionFlowState::join(&entry, &body);
            if next == head {
                break;
            }
            head = next;
        }
        assert!(head.may_active.contains(&RegionId(9)));
        assert!(!head.definitely_active.contains(&RegionId(9)));
    }

    #[test]
    fn independent_region_oracle_checks_outlives_and_rejects_cycles() {
        let mut solver = RegionSolver::default();
        solver.declare(decl(1, 5, 10, None)).unwrap();
        solver.declare(decl(2, 5, 11, Some(1))).unwrap();
        solver.declare(decl(3, 5, 12, Some(2))).unwrap();
        // Oracle walks only the declared parent relation; it does not call solver.outlives.
        let parent = [(2u32, 1u32), (3, 2)];
        let oracle_outlives = |a: u32, b: u32| {
            if a == b {
                return true;
            }
            let mut cursor = b;
            loop {
                let Some((_, ancestor)) = parent.iter().find(|(child, _)| *child == cursor) else {
                    return false;
                };
                cursor = *ancestor;
                if cursor == a {
                    return true;
                }
            }
        };
        for a in 1..=3 {
            for b in 1..=3 {
                assert_eq!(
                    solver.outlives(RegionId(a), RegionId(b)),
                    oracle_outlives(a, b),
                    "{a} outlives {b}"
                );
            }
        }
        assert!(solver.require_outlives(RegionId(3), RegionId(1)).is_err());
    }

    #[test]
    fn child_region_must_end_before_parent_and_owner_reinitialization_is_safe_after_end() {
        let mut regions = RegionSolver::default();
        regions.declare(decl(1, 8, 1, None)).unwrap();
        regions.declare(decl(2, 8, 2, Some(1))).unwrap();
        let mut state = RegionFlowState {
            may_active: [RegionId(1), RegionId(2)].into_iter().collect(),
            definitely_active: [RegionId(1), RegionId(2)].into_iter().collect(),
            ..RegionFlowState::default()
        };
        assert!(regions.end_region(RegionId(1), &mut state).is_err());
        regions.end_region(RegionId(2), &mut state).unwrap();
        regions.end_region(RegionId(1), &mut state).unwrap();
        regions.invalidate_owner(8, &mut state).unwrap();
        assert!(regions.validate_use(RegionId(1), &state).is_err());
    }

    #[test]
    fn inactive_region_and_owner_move_are_rejected() {
        let mut regions = RegionSolver::default();
        regions.declare(decl(4, 8, 4, None)).unwrap();
        let mut state = RegionFlowState::default();
        assert!(regions.validate_use(RegionId(4), &state).is_err());
        regions.invalidate_owner(8, &mut state).unwrap();
        state.definitely_active.insert(RegionId(4));
        assert!(regions.validate_use(RegionId(4), &state).is_err());
    }

    #[test]
    fn independent_parameter_oracle_matches_kind_and_referent_matrix() {
        let kinds = [ReferenceKind::Shared, ReferenceKind::Exclusive];
        let referents = [Type::I32, Type::I64];
        for actual_kind in kinds {
            for expected_kind in kinds {
                for actual_type in &referents {
                    for expected_type in &referents {
                        let actual = Type::Reference {
                            kind: actual_kind,
                            referent: Box::new(actual_type.clone()),
                            region: RegionId(1),
                        };
                        let expected = Type::Reference {
                            kind: expected_kind,
                            referent: Box::new(expected_type.clone()),
                            region: RegionId(0x8000_0000),
                        };
                        // Deliberately simple specification, independent from the
                        // call-site checkers: references are invariant in both axes.
                        let oracle = actual_kind == expected_kind && actual_type == expected_type;
                        assert_eq!(parameter_compatible(&actual, &expected), oracle);
                    }
                }
            }
        }
    }

    #[test]
    fn return_origin_oracle_selects_exact_parameter_and_rejects_ambiguity() {
        let shared_a = Type::Reference {
            kind: ReferenceKind::Shared,
            referent: Box::new(Type::I32),
            region: RegionId(0x8000_0000),
        };
        let exclusive_b = Type::Reference {
            kind: ReferenceKind::Exclusive,
            referent: Box::new(Type::I64),
            region: RegionId(0x8000_0001),
        };
        let params = [shared_a.clone(), exclusive_b.clone()];
        assert_eq!(
            resolve_return_origin(&exclusive_b, &params),
            Some(ReturnOrigin {
                parameter_index: 1,
                signature_region: RegionId(0x8000_0001)
            })
        );
        assert_eq!(
            resolve_return_origin(&shared_a, std::slice::from_ref(&exclusive_b)),
            None
        );
        assert_eq!(
            resolve_return_origin(&shared_a, &[shared_a.clone(), shared_a.clone()]),
            None
        );
        assert_eq!(resolve_return_origin(&Type::I32, &params), None);
    }

    #[test]
    fn argument_alias_oracle_distinguishes_shared_and_exclusive_origins() {
        assert!(!conflicting_arguments(&[
            (RegionId(1), ReferenceKind::Shared),
            (RegionId(1), ReferenceKind::Shared),
        ]));
        assert!(conflicting_arguments(&[
            (RegionId(1), ReferenceKind::Shared),
            (RegionId(1), ReferenceKind::Exclusive),
        ]));
        assert!(conflicting_arguments(&[
            (RegionId(1), ReferenceKind::Exclusive),
            (RegionId(1), ReferenceKind::Exclusive),
        ]));
        assert!(!conflicting_arguments(&[
            (RegionId(1), ReferenceKind::Exclusive),
            (RegionId(2), ReferenceKind::Exclusive),
        ]));
    }
}
