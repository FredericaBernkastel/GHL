/-
The proofs of the contracts of `ca-rule`. A contract stands on its Rust function, as
`#[cfg_attr(hax, ensures(..))]`; hax states it in `CaRule/Extraction/Specs.lean`, and its theorem here
is named after it. python tools/lean_proofs.py builds this file and lists what is proved.
-/
import CaRule.Extraction
import Hax

open CoreModels Aeneas
open Aeneas.Std hiding namespace core alloc
open RustM ControlFlow Error
open Std.Do

set_option hax_mvcgen.warnings false

namespace ca_rule

/-! ## `Pos::offset`: a cell of a neighbourhood lies within distance 1 of the centre -/

theorem nbhd.Pos.offset.spec.proof (self : nbhd.Pos) : nbhd.Pos.offset.spec self := by
  unfold nbhd.Pos.offset.spec nbhd.Pos.offset
  cases self
  all_goals hax_mvcgen

/-! ## `bits_for`: the highest bit of the last state is the last of the bits returned

The last state is `m = max states 2 - 1`. It is not 0, and its highest bit is bit `log₂ m`, counted
from 0. First, what the two functions of Rust's library return that `bits_for` calls. -/

@[spec]
theorem max_spec (a b : Std.Usize) :
    ⦃⌜True⌝⦄ core.cmp.max core.Usize.Insts.CoreCmpOrd a b ⦃⇓ r => ⌜r.val = max a.val b.val⌝⦄ := by
  unfold core.cmp.max core.Usize.Insts.CoreCmpOrd core.mkUOrd
  hax_mvcgen
  all_goals
    rcases lt_trichotomy a.val b.val with l | l | l
    · simp_all [compare_lt_iff_lt.mpr l, l.le]
    · simp_all
    · simp_all [compare_gt_iff_gt.mpr l, l.le]

theorem log_lt (x : Std.Usize) (h : x.val ≠ 0) : Nat.log 2 x.val < System.Platform.numBits :=
  Nat.log_lt_of_lt_pow h (by simpa using x.hBounds)

@[spec]
theorem leading_zeros_spec (x : Std.Usize) (h : x.val ≠ 0) :
    ⦃⌜True⌝⦄ core.num.Usize.leading_zeros x
    ⦃⇓ r => ⌜r.val + (Nat.log 2 x.val + 1) = System.Platform.numBits⌝⦄ := by
  have below := log_lt x h
  have size := System.Platform.numBits_eq
  have nonzero : x.bv ≠ 0 := fun zero => h (by simp [UScalar.val, zero])
  have value : (Std.core.num.Usize.leading_zeros x).val
      = (System.Platform.numBits - Nat.log 2 x.val - 1) % 2 ^ 32 := by
    simp only [Std.core.num.Usize.leading_zeros, BitVec.leadingZeros, nonzero, ite_false]
    rfl
  unfold core.num.Usize.leading_zeros
  hax_mvcgen
  omega

/-- What `bits_for` returns: the place of the last state's highest bit, counted from 1. -/
@[spec]
theorem bits_for_val (states : Std.Usize) :
    ⦃⌜True⌝⦄ bits_for states ⦃⇓ bits => ⌜bits.val = Nat.log 2 (max states.val 2 - 1) + 1⌝⦄ := by
  have size := System.Platform.numBits_eq
  have width : (core.num.Usize.BITS).val = System.Platform.numBits := by simp
  have one : (1#usize).val = 1 := rfl
  have two : (2#usize).val = 2 := rfl
  unfold bits_for
  hax_mvcgen
  · omega
  · rename_i last _ _ _ _ bits _ _
    have fits : bits.val < 2 ^ System.Platform.numBits := by
      rcases size with s | s <;> simp only [s] at * <;> omega
    have same : last.val = max states.val 2 - 1 := by omega
    rw [UScalar.cast_val_eq, UScalarTy.Usize_numBits_eq, Nat.mod_eq_of_lt fits, ← same]
    omega
  · omega
  · omega

/-- Without the bits below its highest one, a number is 1. -/
theorem shift_log (m : Nat) (h : m ≠ 0) : m >>> Nat.log 2 m = 1 := by
  have low := Nat.pow_log_le_self 2 h
  have high := Nat.lt_pow_succ_log_self (b := 2) (by norm_num) m
  rw [Nat.pow_succ] at high
  rw [Nat.shiftRight_eq_div_pow]
  exact Nat.div_eq_of_lt_le (by omega) (by omega)

theorem bits_for.spec.proof (states : Std.Usize) : bits_for.spec states := by
  have one : (1#usize).val = 1 := rfl
  have two : (2#usize).val = 2 := rfl
  unfold bits_for.spec bits_for.post
  hax_mvcgen
  · rename_i bits hbits _ top _ last hlast _ below hbelow _ rest hrest _ _
    have same : below.val = Nat.log 2 last.val := by
      have : last.val = max states.val 2 - 1 := by omega
      rw [this]; omega
    have shifted := shift_log last.val (by omega)
    rw [← same, ← hrest] at shifted
    exact decide_eq_true (UScalar.eq_of_val_eq (by omega))
  · rename_i bits hbits _ top _ last hlast _ below hbelow _ over
    have inside := log_lt last (by omega)
    have : last.val = max states.val 2 - 1 := by omega
    rw [this] at inside; omega
  · omega
  · omega
  · rename_i bits hbits low
    exact absurd ((UScalar.le_equiv _ _).mpr (by omega)) low

end ca_rule
