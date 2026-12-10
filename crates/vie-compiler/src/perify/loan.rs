#![allow(dead_code)]
// Sebagian API registry tetap menjadi unit-test oracle; pipeline produksi memakai CFG LoanId.
use vie_syntax::Span;

use super::place::{LayoutFacts, Overlap, Place, overlap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct LoanId(pub usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BorrowKind {
    Shared,
    Exclusive,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LoanState {
    Active,
    Suspended,
    Ended,
}
#[derive(Clone, Debug)]
pub(super) struct Loan {
    pub id: LoanId,
    pub owner: super::place::BindingId,
    pub borrower: super::place::BindingId,
    pub place: Place,
    pub kind: BorrowKind,
    pub origin: Span,
    pub parent: Option<LoanId>,
    pub state: LoanState,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Access {
    Read,
    Write,
    Move,
}

#[derive(Clone, Debug, Default)]
pub(super) struct LoanRegistry {
    loans: Vec<Loan>,
}

impl LoanRegistry {
    pub fn loans(&self) -> &[Loan] {
        &self.loans
    }

    pub fn borrow(&mut self, mut loan: Loan, layout: &LayoutFacts) -> Result<(), String> {
        if loan.id.0 != self.loans.len() {
            return Err("LoanId harus berurutan dan unik".into());
        }
        if let Some(parent_id) = loan.parent {
            let parent = self
                .loans
                .get(parent_id.0)
                .ok_or("parent loan tidak dikenal")?;
            if parent.state == LoanState::Ended || parent.borrower != loan.owner {
                return Err(
                    "reborrow tidak berasal dari parent aktif yang dimiliki borrower".into(),
                );
            }
            if parent.state == LoanState::Suspended {
                let has_conflicting_child = self.loans.iter().any(|child| {
                    child.parent == Some(parent_id)
                        && child.state != LoanState::Ended
                        && (loan.kind == BorrowKind::Exclusive
                            || child.kind == BorrowKind::Exclusive)
                });
                if has_conflicting_child {
                    return Err("parent loan sedang ditangguhkan child yang konflik".into());
                }
            }
            if !matches!(
                overlap(&parent.place, &loan.place, layout),
                Overlap::Equal | Overlap::Overlapping
            ) {
                return Err("reborrow place tidak terbukti berada dalam place parent".into());
            }
            if parent.kind == BorrowKind::Shared && loan.kind == BorrowKind::Exclusive {
                return Err("exclusive reborrow tidak diizinkan dari shared loan".into());
            }
        }
        let mut ancestors = std::collections::HashSet::new();
        let mut ancestor = loan.parent;
        while let Some(id) = ancestor {
            ancestors.insert(id);
            ancestor = self.loans[id.0].parent;
        }
        for existing in &self.loans {
            if existing.state != LoanState::Active || ancestors.contains(&existing.id) {
                continue;
            }
            if matches!(
                overlap(&existing.place, &loan.place, layout),
                Overlap::Disjoint
            ) {
                continue;
            }
            if existing.kind == BorrowKind::Exclusive || loan.kind == BorrowKind::Exclusive {
                return Err(format!(
                    "borrow konflik dengan loan {} di {}:{}",
                    existing.id.0, existing.origin.baris, existing.origin.kolom
                ));
            }
        }
        if let Some(parent_id) = loan.parent
            && (self.loans[parent_id.0].kind == BorrowKind::Exclusive
                || loan.kind == BorrowKind::Exclusive)
        {
            self.loans[parent_id.0].state = LoanState::Suspended;
        }
        loan.state = LoanState::Active;
        self.loans.push(loan);
        Ok(())
    }

    pub fn check_access(
        &self,
        place: &Place,
        access: Access,
        via: Option<LoanId>,
        layout: &LayoutFacts,
    ) -> Result<(), String> {
        if let Some(id) = via {
            let loan = self.loans.get(id.0).ok_or("loan tidak dikenal")?;
            match loan.state {
                LoanState::Ended => return Err("loan sudah berakhir".into()),
                LoanState::Suspended => return Err("loan sedang ditangguhkan child".into()),
                LoanState::Active => {}
            }
            if matches!(overlap(place, &loan.place, layout), Overlap::Disjoint) {
                return Err("akses tidak melalui place loan".into());
            }
            let allowed_via = match access {
                Access::Read => true,
                Access::Write => loan.kind == BorrowKind::Exclusive,
                Access::Move => false,
            };
            if !allowed_via {
                return Err("operasi tidak diizinkan melalui borrower ini".into());
            }
        }
        let mut via_ancestors = std::collections::HashSet::new();
        let mut ancestor = via
            .and_then(|id| self.loans.get(id.0))
            .and_then(|loan| loan.parent);
        while let Some(id) = ancestor {
            if !via_ancestors.insert(id) {
                break;
            }
            ancestor = self.loans.get(id.0).and_then(|loan| loan.parent);
        }
        for loan in &self.loans {
            if loan.state == LoanState::Ended
                || matches!(overlap(place, &loan.place, layout), Overlap::Disjoint)
            {
                continue;
            }
            if via == Some(loan.id) || via_ancestors.contains(&loan.id) {
                continue;
            }
            let allowed = loan.kind == BorrowKind::Shared && access == Access::Read;
            if !allowed {
                return Err(format!(
                    "akses konflik dengan loan {} di {}:{} ({:?})",
                    loan.id.0,
                    loan.origin.baris,
                    loan.origin.kolom,
                    overlap(place, &loan.place, layout)
                ));
            }
        }
        Ok(())
    }

    pub fn end(&mut self, id: LoanId) -> Result<(), String> {
        let loan = self.loans.get(id.0).ok_or("loan tidak dikenal")?;
        if loan.state == LoanState::Ended {
            return Err("loan sudah berakhir".into());
        }
        if self
            .loans
            .iter()
            .any(|child| child.parent == Some(id) && child.state != LoanState::Ended)
        {
            return Err("parent loan tidak dapat berakhir sebelum child".into());
        }
        let parent = loan.parent;
        self.loans[id.0].state = LoanState::Ended;
        if let Some(parent_id) = parent
            && self.loans[parent_id.0].state == LoanState::Suspended
        {
            let parent_kind = self.loans[parent_id.0].kind;
            let has_conflicting_child = self.loans.iter().any(|child| {
                child.parent == Some(parent_id)
                    && child.state != LoanState::Ended
                    && (parent_kind == BorrowKind::Exclusive || child.kind == BorrowKind::Exclusive)
            });
            if !has_conflicting_child {
                self.loans[parent_id.0].state = LoanState::Active;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::place::{BindingId, Projection};
    use super::*;
    fn p(id: usize) -> Place {
        Place {
            binding: BindingId(0),
            projections: vec![Projection::Field(id as u32)],
        }
    }
    fn loan(
        id: usize,
        borrower: usize,
        kind: BorrowKind,
        place: Place,
        parent: Option<LoanId>,
    ) -> Loan {
        Loan {
            id: LoanId(id),
            owner: BindingId(0),
            borrower: BindingId(borrower),
            place,
            kind,
            origin: Span::default(),
            parent,
            state: LoanState::Active,
        }
    }
    #[test]
    fn multiple_shared_allowed_but_exclusive_conflicts() {
        let facts = LayoutFacts::default();
        let mut r = LoanRegistry::default();
        r.borrow(loan(0, 1, BorrowKind::Shared, p(1), None), &facts)
            .unwrap();
        r.borrow(loan(1, 2, BorrowKind::Shared, p(1), None), &facts)
            .unwrap();
        assert!(
            r.borrow(loan(2, 3, BorrowKind::Exclusive, p(1), None), &facts)
                .is_err()
        );
    }
    #[test]
    fn exclusive_denies_owner_access_but_allows_borrower_read_and_write() {
        let facts = LayoutFacts::default();
        let mut r = LoanRegistry::default();
        r.borrow(loan(0, 1, BorrowKind::Exclusive, p(1), None), &facts)
            .unwrap();
        assert!(r.check_access(&p(1), Access::Read, None, &facts).is_err());
        assert!(
            r.check_access(&p(1), Access::Read, Some(LoanId(0)), &facts)
                .is_ok()
        );
        assert!(
            r.check_access(&p(1), Access::Write, Some(LoanId(0)), &facts)
                .is_ok()
        );
        assert!(
            r.check_access(&p(1), Access::Move, Some(LoanId(0)), &facts)
                .is_err()
        );
    }
    #[test]
    fn shared_allows_read_and_denies_mutation_or_move() {
        let facts = LayoutFacts::default();
        let mut r = LoanRegistry::default();
        r.borrow(loan(0, 1, BorrowKind::Shared, p(1), None), &facts)
            .unwrap();
        assert!(r.check_access(&p(1), Access::Read, None, &facts).is_ok());
        assert!(r.check_access(&p(1), Access::Write, None, &facts).is_err());
        assert!(r.check_access(&p(1), Access::Move, None, &facts).is_err());
    }
    #[test]
    fn exclusive_child_suspends_and_restores_parent() {
        let facts = LayoutFacts::default();
        let mut r = LoanRegistry::default();
        r.borrow(loan(0, 1, BorrowKind::Exclusive, p(1), None), &facts)
            .unwrap();
        let mut child = loan(1, 2, BorrowKind::Exclusive, p(1), Some(LoanId(0)));
        child.owner = BindingId(1);
        r.borrow(child, &facts).unwrap();
        assert_eq!(r.loans()[0].state, LoanState::Suspended);
        assert!(
            r.check_access(&p(1), Access::Read, Some(LoanId(0)), &facts)
                .is_err()
        );
        r.end(LoanId(1)).unwrap();
        assert_eq!(r.loans()[0].state, LoanState::Active);
    }
    #[test]
    fn suspended_ended_and_moved_through_borrowers_are_rejected() {
        let facts = LayoutFacts::default();
        let mut registry = LoanRegistry::default();
        registry
            .borrow(loan(0, 1, BorrowKind::Exclusive, p(1), None), &facts)
            .unwrap();
        let mut child = loan(1, 2, BorrowKind::Shared, p(1), Some(LoanId(0)));
        child.owner = BindingId(1);
        registry.borrow(child, &facts).unwrap();
        assert_eq!(registry.loans()[0].state, LoanState::Suspended);
        // Minimal discrepancy regression: only the active child may read;
        // the suspended parent and direct owner remain blocked.
        assert!(
            registry
                .check_access(&p(1), Access::Read, Some(LoanId(1)), &facts)
                .is_ok()
        );
        assert!(
            registry
                .check_access(&p(1), Access::Read, Some(LoanId(0)), &facts)
                .is_err()
        );
        assert!(
            registry
                .check_access(&p(1), Access::Write, Some(LoanId(0)), &facts)
                .is_err()
        );
        assert!(
            registry
                .check_access(&p(1), Access::Write, Some(LoanId(1)), &facts)
                .is_err()
        );
        assert!(
            registry
                .check_access(&p(1), Access::Read, None, &facts)
                .is_err()
        );
        assert!(
            registry
                .check_access(&p(1), Access::Move, Some(LoanId(1)), &facts)
                .is_err()
        );
        registry.end(LoanId(1)).unwrap();
        assert_eq!(registry.loans()[0].state, LoanState::Active);
        registry.end(LoanId(0)).unwrap();
        assert!(
            registry
                .check_access(&p(1), Access::Read, Some(LoanId(0)), &facts)
                .is_err()
        );
    }

    #[test]
    fn shared_sibling_reborrows_keep_parent_suspended_until_all_children_end() {
        let facts = LayoutFacts::default();
        let mut registry = LoanRegistry::default();
        registry
            .borrow(loan(0, 1, BorrowKind::Exclusive, p(1), None), &facts)
            .unwrap();
        let mut first = loan(1, 2, BorrowKind::Shared, p(1), Some(LoanId(0)));
        first.owner = BindingId(1);
        registry.borrow(first, &facts).unwrap();
        let mut second = loan(2, 3, BorrowKind::Shared, p(1), Some(LoanId(0)));
        second.owner = BindingId(1);
        registry.borrow(second, &facts).unwrap();
        assert_eq!(registry.loans()[0].state, LoanState::Suspended);
        registry.end(LoanId(1)).unwrap();
        assert_eq!(registry.loans()[0].state, LoanState::Suspended);
        assert!(
            registry
                .check_access(&p(1), Access::Read, Some(LoanId(0)), &facts)
                .is_err()
        );
        registry.end(LoanId(2)).unwrap();
        assert_eq!(registry.loans()[0].state, LoanState::Active);
        registry.end(LoanId(0)).unwrap();
    }

    #[test]
    fn ended_parent_cannot_be_reborrowed() {
        let facts = LayoutFacts::default();
        let mut registry = LoanRegistry::default();
        registry
            .borrow(loan(0, 1, BorrowKind::Exclusive, p(1), None), &facts)
            .unwrap();
        registry.end(LoanId(0)).unwrap();
        let mut child = loan(1, 2, BorrowKind::Shared, p(1), Some(LoanId(0)));
        child.owner = BindingId(1);
        assert!(registry.borrow(child, &facts).is_err());
    }

    #[test]
    fn reborrow_kind_matrix_accepts_and_rejects_by_parent_kind() {
        let facts = LayoutFacts::default();

        let mut shared_parent = LoanRegistry::default();
        shared_parent
            .borrow(loan(0, 1, BorrowKind::Shared, p(1), None), &facts)
            .unwrap();
        let mut shared_child = loan(1, 2, BorrowKind::Shared, p(1), Some(LoanId(0)));
        shared_child.owner = BindingId(1);
        shared_parent.borrow(shared_child, &facts).unwrap();
        assert_eq!(shared_parent.loans()[0].state, LoanState::Active);
        assert!(
            shared_parent
                .check_access(&p(1), Access::Read, Some(LoanId(1)), &facts)
                .is_ok()
        );
        let mut escalation = LoanRegistry::default();
        escalation
            .borrow(loan(0, 1, BorrowKind::Shared, p(1), None), &facts)
            .unwrap();
        let mut exclusive_child = loan(1, 2, BorrowKind::Exclusive, p(1), Some(LoanId(0)));
        exclusive_child.owner = BindingId(1);
        assert!(escalation.borrow(exclusive_child, &facts).is_err());

        let mut exclusive_parent = LoanRegistry::default();
        exclusive_parent
            .borrow(loan(0, 1, BorrowKind::Exclusive, p(1), None), &facts)
            .unwrap();
        let mut read_child = loan(1, 2, BorrowKind::Shared, p(1), Some(LoanId(0)));
        read_child.owner = BindingId(1);
        exclusive_parent.borrow(read_child, &facts).unwrap();
        assert_eq!(exclusive_parent.loans()[0].state, LoanState::Suspended);
        assert!(
            exclusive_parent
                .check_access(&p(1), Access::Read, Some(LoanId(1)), &facts)
                .is_ok()
        );
        assert!(
            exclusive_parent
                .check_access(&p(1), Access::Read, Some(LoanId(0)), &facts)
                .is_err()
        );
        exclusive_parent.end(LoanId(1)).unwrap();
        assert_eq!(exclusive_parent.loans()[0].state, LoanState::Active);

        let mut exclusive_parent = LoanRegistry::default();
        exclusive_parent
            .borrow(loan(0, 1, BorrowKind::Exclusive, p(1), None), &facts)
            .unwrap();
        let mut write_child = loan(1, 2, BorrowKind::Exclusive, p(1), Some(LoanId(0)));
        write_child.owner = BindingId(1);
        exclusive_parent.borrow(write_child, &facts).unwrap();
        assert!(
            exclusive_parent
                .check_access(&p(1), Access::Write, Some(LoanId(1)), &facts)
                .is_ok()
        );
        assert!(exclusive_parent.end(LoanId(0)).is_err());
        exclusive_parent.end(LoanId(1)).unwrap();
        assert_eq!(exclusive_parent.loans()[0].state, LoanState::Active);
    }

    #[test]
    fn parent_child_relationship_requires_correct_owner_and_cleanup_order() {
        let facts = LayoutFacts::default();
        let mut registry = LoanRegistry::default();
        registry
            .borrow(loan(0, 1, BorrowKind::Exclusive, p(1), None), &facts)
            .unwrap();
        let mut invalid = loan(1, 2, BorrowKind::Shared, p(1), Some(LoanId(0)));
        invalid.owner = BindingId(9);
        assert!(registry.borrow(invalid, &facts).is_err());
        let mut child = loan(1, 2, BorrowKind::Exclusive, p(1), Some(LoanId(0)));
        child.owner = BindingId(1);
        registry.borrow(child, &facts).unwrap();
        let mut grandchild = loan(2, 3, BorrowKind::Shared, p(1), Some(LoanId(1)));
        grandchild.owner = BindingId(2);
        registry.borrow(grandchild, &facts).unwrap();
        assert!(registry.end(LoanId(0)).is_err());
        assert!(registry.end(LoanId(1)).is_err());
        assert!(
            registry
                .check_access(&p(1), Access::Read, Some(LoanId(2)), &facts)
                .is_ok()
        );
        registry.end(LoanId(2)).unwrap();
        assert_eq!(registry.loans()[1].state, LoanState::Active);
        registry.end(LoanId(1)).unwrap();
        assert_eq!(registry.loans()[0].state, LoanState::Active);
        registry.end(LoanId(0)).unwrap();
    }

    #[test]
    fn overlapping_unknown_is_conservatively_rejected() {
        let facts = LayoutFacts::default();
        let mut r = LoanRegistry::default();
        let mut a = loan(0, 1, BorrowKind::Exclusive, p(1), None);
        a.place.projections = vec![Projection::DynamicIndex(3)];
        let mut b = loan(1, 2, BorrowKind::Shared, p(2), None);
        b.place.projections = vec![Projection::DynamicIndex(4)];
        r.borrow(a, &facts).unwrap();
        assert!(r.borrow(b, &facts).is_err());
    }
}
