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

/// The anchor comes from the installed bracket/K relation, independently
/// of the eligibility inventory being observed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CarriedBracketOwnerObservation {
    pub key: (u32, u64),
    pub bracket: CarriedOwnerFactObservation,
    pub earlier_environment: Option<CarriedOwnerFactObservation>,
    pub observed: CarriedOwnerObservation,
}

enum Probe {
    Exact {
        key: (u32, u64),
        origins: Vec<u32>,
        observations: Vec<CarriedOwnerObservation>,
    },
    Brackets(Vec<CarriedBracketOwnerObservation>),
}

thread_local! { static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) }; }

/// Test-only observation on the compiler thread running `compile`.
pub fn with_carried_owner_observations<T>(
    key: (u32, u64),
    origins: &[u32],
    compile: impl FnOnce() -> T,
) -> (T, Vec<CarriedOwnerObservation>) {
    let (result, Probe::Exact { observations, .. }) = with_probe(
        Probe::Exact { key, origins: origins.to_vec(), observations: Vec::new() },
        compile,
    ) else { unreachable!("exact owner probe changed variant") };
    (result, observations)
}

/// Observe every marked bracket in a candidate's origin walk, without
/// seeding the query with compiler-assigned origin IDs.
pub fn with_carried_bracket_owner_observations<T>(
    compile: impl FnOnce() -> T,
) -> (T, Vec<CarriedBracketOwnerObservation>) {
    let (result, Probe::Brackets(observations)) = with_probe(Probe::Brackets(Vec::new()), compile)
        else { unreachable!("bracket owner probe changed variant") };
    (result, observations)
}

fn with_probe<T>(probe: Probe, compile: impl FnOnce() -> T) -> (T, Probe) {
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            PROBE.with(|probe| *probe.borrow_mut() = None);
        }
    }
    PROBE.with(|cell| {
        let mut cell = cell.borrow_mut();
        assert!(cell.is_none(), "nested carried owner probe");
        *cell = Some(probe);
    });
    let _clear = Clear;
    let result = compile();
    (result, PROBE.with(|cell| cell.borrow_mut().take().unwrap()))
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
        let Some(probe) = cell.as_mut() else { return Ok(()) };
        let key_tuple = (key.origin.0, key.frame);
        let first_refusal = reason.map(
            |CarriedRecursorIneligibility::OwnerKeyedFactNotIssuedForUnit {
                 origin,
                 family,
                 owner,
             }| fact(origin, family, owner),
        );
        let observe = |origins: &[StaticOriginId]| {
            let mut facts = Vec::new();
            for &origin in origins {
                for (family, owner) in plan.owner_keyed_facts_at(origin)? {
                    facts.push(fact(origin, family, owner));
                }
            }
            Ok::<_, CraneliftBackendError>(CarriedOwnerObservation {
                first_refusal: first_refusal.clone(),
                facts,
            })
        };
        match probe {
            Probe::Exact { key, origins, observations } => {
                if *key == key_tuple {
                    let origins = origins.iter().copied().map(StaticOriginId).collect::<Vec<_>>();
                    observations.push(observe(&origins)?);
                }
            }
            Probe::Brackets(observations) => {
                let origins = plan.carried_recursor_origins(key)?;
                for row in plan.bracket_rows.values() {
                    let origin = row.vis_origin();
                    if !origins.contains(&origin) {
                        continue;
                    }
                    let owner = plan.k_emission_placement(row.k_identity())?;
                    let mut earlier_environment = None;
                    for &seat in origins.range(..origin) {
                        if plan.boundary_closure_crossing_environment(owner, seat)?.is_some() {
                            earlier_environment = Some(fact(seat, OwnerKeyedFamily::BoundaryClosureEnvironment, owner));
                            break;
                        }
                    }
                    observations.push(CarriedBracketOwnerObservation {
                        key: key_tuple,
                        bracket: fact(origin, OwnerKeyedFamily::BracketSettlement, owner),
                        earlier_environment,
                        observed: observe(&[origin])?,
                    });
                }
            }
        }
        Ok(())
    })
}
