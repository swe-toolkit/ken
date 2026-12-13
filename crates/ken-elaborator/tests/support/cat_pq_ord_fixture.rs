//! Elaboration half of the priority-queue Ord fixture, shared by the
//! unit uniqueness row and the integration evaluation rows.

use ken_elaborator::ElabEnv;

/// Global key pinned by the unit row to the unique resolved Ord Nat instance.
pub const CANONICAL_ORD_NAT_KEY: &str = "Core.Classes.LawfulClasses.Ord_instance_Nat";

pub fn elaborate_ord_fixture(env: &mut ElabEnv) {
    env.elaborate_file(
        "import Core.Classes.LawfulClasses (Ord, Ord_instance_Nat, leq_nat)\n\
         data Tag = A | B | C | D | E | F\n\
         const cat_pq_up2 : Ord Nat = {\n\
           leq = leq_nat,\n\
           refl = (Ord_instance_Nat).refl,\n\
           antisym = (Ord_instance_Nat).antisym,\n\
           trans = (Ord_instance_Nat).trans,\n\
           total = (Ord_instance_Nat).total\n\
         }\n\
         fn cat_pq_down_leq (x : Nat) (y : Nat) : Bool = leq_nat y x\n\
         const cat_pq_down : Ord Nat = {\n\
           leq = cat_pq_down_leq,\n\
           refl = λx.(Ord_instance_Nat).refl x,\n\
           antisym = λx.λy.λxy.λyx.(Ord_instance_Nat).antisym x y yx xy,\n\
           trans = λx.λy.λz.λxy.λyz.(Ord_instance_Nat).trans z y x yz xy,\n\
           total = λx.λy.(Ord_instance_Nat).total y x\n\
         }",
    )
    .expect("separate lawful up2/down dictionaries and unordered Tag payload must elaborate");
}
