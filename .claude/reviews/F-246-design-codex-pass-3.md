# F-246 noninteger fixture completion, pass 3

Zero defects, zero smells, zero nitpicks. Independent reviewer
review_f265 checked the root-authored bounded plan completion, SHA256
`d7bc3c0ddab70aae157525973a41b21d71941646b712f92531fbf416ced21cf5`,
against canonical HEAD6134e92.

PS3.3 C.11.2.1.2 LINEAR with centre2.25 width4 maps stored
[[0,1],[2,5]] to [0,63.75,148.75,255]. At index(.25,.75), the existing
interpolation weights give135.46875, final135. Early corner rounding gives
136, stored-first interpolation159 and Nearest149. Root and reviewer
independently recomputed exact fractions and elementary binary32 operations.
Both arithmetic checks exited0. The saturated corners distinguish order
even though two wholly affine transforms could commute.

The fixture must run through actual native and remote display consumers.
It does not replace colour/mask composition or semantic mutation controls.
The stale final draft sentence now refers to the existing clean pass2.
The pre-change measurement prerequisite, tolerances, budgets, dependencies
and deferred evidence are unchanged. No implementation, browser, build,
runtime measurement or feature acceptance is claimed.
