namespace EleganchartComplex

inductive LList (α : Type) where
  | nil : LList α
  | cons : α → LList α → LList α

def lappend {α : Type} : LList α → LList α → LList α
  | .nil, ys => ys
  | .cons x xs, ys => .cons x (lappend xs ys)

def lrev {α : Type} : LList α → LList α
  | .nil => .nil
  | .cons x xs => lappend (lrev xs) (.cons x .nil)

def llen {α : Type} : LList α → Nat
  | .nil => 0
  | .cons _ xs => llen xs + 1

theorem lappend_nil {α : Type} (xs : LList α) : lappend xs .nil = xs := by
  induction xs with
  | nil => rfl
  | cons x xs ih => simp [lappend, ih]

theorem lappend_assoc {α : Type} (xs ys zs : LList α) :
    lappend (lappend xs ys) zs = lappend xs (lappend ys zs) := by
  induction xs with
  | nil => rfl
  | cons x xs ih => simp [lappend, ih]

theorem lrev_lappend {α : Type} (xs ys : LList α) :
    lrev (lappend xs ys) = lappend (lrev ys) (lrev xs) := by
  induction xs with
  | nil => simp [lappend, lrev, lappend_nil]
  | cons x xs ih => simp [lappend, lrev, ih, lappend_assoc]

theorem lrev_lrev {α : Type} (xs : LList α) : lrev (lrev xs) = xs := by
  induction xs with
  | nil => rfl
  | cons x xs ih => simp [lrev, lrev_lappend, lappend, ih]

theorem llen_lappend {α : Type} (xs ys : LList α) :
    llen (lappend xs ys) = llen xs + llen ys := by
  induction xs with
  | nil => simp [lappend, llen]
  | cons x xs ih => simp [lappend, llen, ih, Nat.add_right_comm]

theorem llen_lrev {α : Type} (xs : LList α) : llen (lrev xs) = llen xs := by
  induction xs with
  | nil => rfl
  | cons x xs ih => simp [lrev, llen_lappend, llen, ih]

theorem list_rev_roundtrip {α : Type} (xs ys : LList α) :
    lrev (lrev (lappend xs ys)) = lappend xs ys ∧ llen (lrev xs) = llen xs := by
  induction xs with
  | nil =>
      constructor
      · exact lrev_lrev ys
      · rfl
  | cons x xs ih =>
      constructor
      · exact lrev_lrev (lappend (.cons x xs) ys)
      · have hlen : llen (lrev (.cons x xs)) = llen (.cons x xs) := llen_lrev (.cons x xs)
        exact hlen

end EleganchartComplex
