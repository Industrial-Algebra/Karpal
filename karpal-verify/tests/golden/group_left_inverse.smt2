; obligation: group_left_inverse
; property: left inverse
; origin: karpal-algebra::Group for i32 [left inverse]
(set-logic ALL)
(declare-fun combine (Int Int) Int)
(declare-const e Int)
(declare-fun inv (Int) Int)
(declare-const a Int)
; ask the solver for a counterexample to the law
(assert (not (= (combine (inv a) a) e)))
(check-sat)
(get-model)