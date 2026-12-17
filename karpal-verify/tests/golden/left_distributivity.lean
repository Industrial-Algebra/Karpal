namespace «KarpalVerify»

opaque «add» : Int → Int → Int
opaque «mul» : Int → Int → Int
-- property: LeftDistributes
-- origin: karpal-algebra::Semiring for i32 [LeftDistributes]
theorem «left_distributivity» («x0» : Int) («x1» : Int) («x2» : Int) : ((«mul» «x0» («add» «x1» «x2»)) = («add» («mul» «x0» «x1») («mul» «x0» «x2»))) := by
  sorry

end «KarpalVerify»