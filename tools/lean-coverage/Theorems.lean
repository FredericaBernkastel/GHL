/-
The contracts of a Lean package that hax has written, the theorem of each, and what the theorem
rests on: read from Lean's environment, so after the build and from nothing but what Lean has
checked. `tools/lean_proofs.py` puts the imports before this text and a call of `Proofs.list` after
it, and reads the file that the call writes.

hax states the contract of a function `f` as the proposition `f.spec`, which takes the arguments of
`f`. Its theorem is one that states `f.spec` for all of them and has no hypothesis beside. A theorem
that says less than this is none.
-/
open Lean Meta

namespace Proofs

/-- The module that declares a constant. -/
def moduleOf (env : Environment) (decl : Name) : Name :=
  match env.getModuleIdxFor? decl with
  | some i => env.header.moduleNames[i.toNat]!
  | none => .anonymous

/-- `f.spec` for all arguments of `f`. -/
def statement (spec : ConstantInfo) : MetaM Expr :=
  forallTelescope spec.type fun args _ =>
    mkForallFVars args (mkAppN (.const spec.name (spec.levelParams.map .param)) args)

/-- Whether a theorem states the contract. -/
def states (thm spec : ConstantInfo) : MetaM Bool := do
  if thm.levelParams.length != spec.levelParams.length then return false
  let type := thm.type.instantiateLevelParams thm.levelParams (spec.levelParams.map .param)
  withReducible (isDefEq type (← statement spec))

/-- The models of code outside the crate that a constant of the package rests on: what the package's
`Assumptions` define by hand. Lean checks their use and nothing checks that they are true to the
code, so they are assumed as an axiom is, though Lean does not call them so. -/
partial def models (env : Environment) (package decl : Name) : StateM (NameSet × NameSet) Unit := do
  let module := moduleOf env decl
  if module.getRoot != package || (← get).1.contains decl then return
  let some info := env.find? decl | return
  let assumed := (package ++ `Assumptions).isPrefixOf module && !info.isTheorem
  modify fun (seen, found) => (seen.insert decl, if assumed then found.insert decl else found)
  for used in info.getUsedConstantsAsSet do
    models env package used

/-- Writes a line for every contract of the package: the function, its theorem or `-`, and the axioms
and models that the theorem rests on, apart by tabs, the last ones by spaces. -/
def list (package : Name) (out : System.FilePath) : MetaM Unit := do
  let env ← getEnv
  let mut specs : Array ConstantInfo := #[]
  let mut theorems : Array ConstantInfo := #[]
  for (decl, info) in env.constants.map₁.toList do
    let module := moduleOf env decl
    if module.getRoot == package then
      if let .thmInfo _ := info then
        theorems := theorems.push info
      if let .str _ "spec" := decl then
        if module == package ++ `Extraction.Specs && info.type.getForallBody.isProp then
          specs := specs.push info
  let byName (a b : ConstantInfo) : Bool := a.name.toString < b.name.toString
  theorems := theorems.qsort byName
  let mut lines : Array String := #[]
  for spec in specs.qsort byName do
    let mut best : Option (Name × Array String) := none
    for thm in theorems do
      if thm.type.getForallBody.getAppFn.isConstOf spec.name && (← states thm spec) then
        let axioms := (← collectAxioms thm.name).map toString
        let (_, _, assumed) := (models env package thm.name).run ({}, {})
        let rests := (axioms ++ (assumed.toList.map toString).toArray).qsort (· < ·)
        -- of several theorems the one that rests on the least
        if best.all fun (_, least) => rests.size < least.size then
          best := some (thm.name, rests)
    let function := spec.name.getPrefix
    lines := lines.push <| match best with
      | some (thm, rests) => s!"{function}\t{thm}\t{" ".intercalate rests.toList}"
      | none => s!"{function}\t-\t"
  IO.FS.writeFile out ("\n".intercalate lines.toList)

end Proofs
