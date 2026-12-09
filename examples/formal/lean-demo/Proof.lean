namespace EleganchartDemo

theorem helper_left (n : Nat) : n + 0 = n := by
  exact Nat.add_zero n

theorem helper_right (m : Nat) : 0 + m = m := by
  exact Nat.zero_add m

theorem add_zero_roundtrip (n m : Nat) : (n + 0) + (0 + m) = n + m := by
  have h1 : n + 0 = n := helper_left n
  have h2 : 0 + m = m := helper_right m
  rw [h1, h2]

end EleganchartDemo
