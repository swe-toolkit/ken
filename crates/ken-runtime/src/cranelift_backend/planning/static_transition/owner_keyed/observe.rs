//! Opt-in probe of the actual installed plan, not a second eligibility rule.

use super::super::carried_recursor::{CarriedRecursorIneligibility, CarriedRecursorKey};
use super::*;
use std::cell::RefCell;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CarriedOwnerFactObservation {
    pub family: String,
    pub origin: u32,
    pub owner: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CarriedOwnerObservation {
    pub first_refusal: Option<CarriedOwnerFactObservation>,
    pub facts: Vec<CarriedOwnerFactObservation>,
}

#[derive(Default)]
struct Probe {
    key: (u32, u64),
    origins: Vec<u32>,
    observations: Vec<CarriedOwnerObservation>,
}

thread_local! { static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) }; }

/// Test-only observation on the compiler thread running `compile`.
pub fn with_carried_owner_observations<T>(
    key: (u32, u64),
    origins: &[u32],
    compile: impl FnOnce() -> T,
) -> (T, Vec<CarriedOwnerObservation>) {
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            PROBE.with(|probe| *probe.borrow_mut() = None);
        }
    }
    PROBE.with(|probe| {
        let mut probe = probe.borrow_mut();
        assert!(probe.is_none(), "nested carried owner probe");
        *probe = Some(Probe {
            key,
            origins: origins.to_vec(),
            ..Probe::default()
        });
    });
    let _clear = Clear;
    let result = compile();
    let observations = PROBE.with(|probe| probe.borrow_mut().take().unwrap().observations);
    (result, observations)
}

fn fact(
    origin: StaticOriginId,
    family: OwnerKeyedFamily,
    owner: ContinuationEmissionOwner,
) -> CarriedOwnerFactObservation {
    CarriedOwnerFactObservation {
        family: format!("{family:?}"),
        origin: origin.0,
        owner: format!("{owner:?}"),
    }
}

pub(in crate::cranelift_backend::planning::static_transition) fn record(
    plan: &StaticTransitionPlan<'_>,
    key: CarriedRecursorKey,
    reason: Option<CarriedRecursorIneligibility>,
) -> Result<(), CraneliftBackendError> {
    PROBE.with(|probe| {
        let mut cell = probe.borrow_mut();
        let Some(probe) = cell.as_mut().filter(|p| p.key == (key.origin.0, key.frame)) else {
            return Ok(());
        };
        let mut facts = Vec::new();
        for &origin in &probe.origins {
            for (family, owner) in plan.owner_keyed_facts_at(StaticOriginId(origin))? {
                facts.push(fact(StaticOriginId(origin), family, owner));
            }
        }
        let first_refusal = reason.map(
            |CarriedRecursorIneligibility::OwnerKeyedFactNotIssuedForUnit {
                 origin,
                 family,
                 owner,
             }| fact(origin, family, owner),
        );
        probe.observations.push(CarriedOwnerObservation {
            first_refusal,
            facts,
        });
        Ok(())
    })
}
