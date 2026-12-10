#![allow(dead_code)]
// Projection yang belum dimiliki grammar/tipe Unicorn hanya diuji pada model overlap.
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct BindingId(pub(super) usize);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Projection {
    Field(u32),
    TupleIndex(u32),
    ConstantIndex(u64),
    DynamicIndex(u64),
    Dereference(u64),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Place {
    pub binding: BindingId,
    pub projections: Vec<Projection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Overlap {
    Disjoint,
    Equal,
    Overlapping,
    Unknown,
}

#[derive(Clone, Debug, Default)]
pub(super) struct LayoutFacts {
    disjoint_fields: HashSet<(BindingId, u32, u32)>,
}

impl LayoutFacts {
    pub fn prove_disjoint_fields(&mut self, binding: BindingId, left: u32, right: u32) {
        let pair = if left < right {
            (left, right)
        } else {
            (right, left)
        };
        self.disjoint_fields.insert((binding, pair.0, pair.1));
    }

    fn fields_disjoint(&self, binding: BindingId, left: u32, right: u32) -> bool {
        let pair = if left < right {
            (left, right)
        } else {
            (right, left)
        };
        self.disjoint_fields.contains(&(binding, pair.0, pair.1))
    }
}

pub(super) fn overlap(left: &Place, right: &Place, layout: &LayoutFacts) -> Overlap {
    if left == right {
        return Overlap::Equal;
    }
    if left.binding != right.binding {
        return Overlap::Disjoint;
    }
    for (a, b) in left.projections.iter().zip(&right.projections) {
        if a == b {
            continue;
        }
        match (a, b) {
            (Projection::Field(x), Projection::Field(y))
                if layout.fields_disjoint(left.binding, *x, *y) =>
            {
                return Overlap::Disjoint;
            }
            (Projection::TupleIndex(x), Projection::TupleIndex(y)) if x != y => {
                return Overlap::Disjoint;
            }
            (Projection::ConstantIndex(x), Projection::ConstantIndex(y)) if x != y => {
                return Overlap::Disjoint;
            }
            (Projection::DynamicIndex(_), Projection::DynamicIndex(_)) => return Overlap::Unknown,
            (Projection::Dereference(_), _) | (_, Projection::Dereference(_)) => {
                return Overlap::Unknown;
            }
            (Projection::Field(_), Projection::Field(_)) => return Overlap::Unknown,
            (Projection::Field(_), Projection::TupleIndex(_))
            | (Projection::TupleIndex(_), Projection::Field(_)) => return Overlap::Unknown,
            _ => return Overlap::Overlapping,
        }
    }
    // A prefix place contains the projected subplace.
    Overlap::Overlapping
}

#[cfg(test)]
mod tests {
    use super::*;
    fn place(binding: usize, projections: Vec<Projection>) -> Place {
        Place {
            binding: BindingId(binding),
            projections,
        }
    }
    #[test]
    fn place_equality_and_distinct_bindings() {
        let p = place(0, vec![Projection::Field(1)]);
        assert_eq!(overlap(&p, &p, &LayoutFacts::default()), Overlap::Equal);
        assert_eq!(
            overlap(
                &p,
                &place(1, p.projections.clone()),
                &LayoutFacts::default()
            ),
            Overlap::Disjoint
        );
    }
    #[test]
    fn fields_need_layout_proof_to_be_disjoint() {
        let a = place(0, vec![Projection::Field(1)]);
        let b = place(0, vec![Projection::Field(2)]);
        assert_eq!(overlap(&a, &b, &LayoutFacts::default()), Overlap::Unknown);
        let mut facts = LayoutFacts::default();
        facts.prove_disjoint_fields(BindingId(0), 1, 2);
        assert_eq!(overlap(&a, &b, &facts), Overlap::Disjoint);
    }
    #[test]
    fn indexes_and_dereferences_are_conservative() {
        let i = place(0, vec![Projection::DynamicIndex(10)]);
        let j = place(0, vec![Projection::DynamicIndex(11)]);
        assert_eq!(overlap(&i, &j, &LayoutFacts::default()), Overlap::Unknown);
        let p = place(0, vec![Projection::Dereference(1)]);
        let q = place(0, vec![Projection::Dereference(2)]);
        assert_eq!(overlap(&p, &q, &LayoutFacts::default()), Overlap::Unknown);
    }
    #[test]
    fn equal_tuple_and_constant_indices_are_disjoint_when_different() {
        assert_eq!(
            overlap(
                &place(0, vec![Projection::TupleIndex(0)]),
                &place(0, vec![Projection::TupleIndex(1)]),
                &LayoutFacts::default()
            ),
            Overlap::Disjoint
        );
        assert_eq!(
            overlap(
                &place(0, vec![Projection::ConstantIndex(0)]),
                &place(0, vec![Projection::ConstantIndex(1)]),
                &LayoutFacts::default()
            ),
            Overlap::Disjoint
        );
    }
}
