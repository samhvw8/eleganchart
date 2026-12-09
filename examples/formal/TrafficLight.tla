---- MODULE TrafficLight ----
VARIABLE light

TypeOK == light \in {"Red", "Green", "Yellow"}
Safe == light \in {"Red", "Green", "Yellow"}

Init == light = "Red"

Next ==
  \/ (light = "Red" /\ light' = "Green")
  \/ (light = "Green" /\ light' = "Yellow")
  \/ (light = "Yellow" /\ light' = "Red")

====
