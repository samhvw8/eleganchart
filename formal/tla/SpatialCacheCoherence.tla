---- MODULE SpatialCacheCoherence ----
EXTENDS Naturals

VARIABLES
  cur_epoch,
  cell_vers,
  route_cell,
  route_ver,
  route_epoch,
  route_epoch_valid,
  route_clean_valid,
  route_clean_epoch,
  last_fail_v1,
  last_fail_v2,
  last_fail_ep

Routes == {1, 2}
Cells == {1, 2}
MaxEpoch == 2

Max2(a, b) == IF a >= b THEN a ELSE b

TypeOK ==
  /\ cur_epoch \in 0..MaxEpoch
  /\ cell_vers \in [Cells -> 0..MaxEpoch]
  /\ route_cell \in [Routes -> Cells]
  /\ route_ver \in [Routes -> 0..MaxEpoch]
  /\ route_epoch \in [Routes -> 0..MaxEpoch]
  /\ route_epoch_valid \in [Routes -> BOOLEAN]
  /\ route_clean_valid \in [Routes -> BOOLEAN]
  /\ route_clean_epoch \in [Routes -> 0..MaxEpoch]
  /\ last_fail_v1 \in 0..MaxEpoch
  /\ last_fail_v2 \in 0..MaxEpoch
  /\ last_fail_ep \in 0..MaxEpoch

EpochMonotonic ==
  \A c \in Cells : cell_vers[c] <= cur_epoch

ValidEpochMatchesGrid ==
  \A r \in Routes : route_epoch_valid[r] => route_epoch[r] = cell_vers[route_cell[r]]

CleanFlagMatchesGrid ==
  \A r \in Routes : route_clean_valid[r] => route_clean_epoch[r] = cell_vers[route_cell[r]]

PairFailTupleBounded ==
  /\ last_fail_v1 <= route_ver[1]
  /\ last_fail_v2 <= route_ver[2]
  /\ last_fail_ep <= cur_epoch

Init ==
  /\ cur_epoch = 0
  /\ cell_vers = [c \in Cells |-> 0]
  /\ route_cell = [r \in Routes |-> 1]
  /\ route_ver = [r \in Routes |-> 0]
  /\ route_epoch = [r \in Routes |-> 0]
  /\ route_epoch_valid = [r \in Routes |-> FALSE]
  /\ route_clean_valid = [r \in Routes |-> FALSE]
  /\ route_clean_epoch = [r \in Routes |-> 0]
  /\ last_fail_v1 = 0
  /\ last_fail_v2 = 0
  /\ last_fail_ep = 0

ReadRouteEpoch(r) ==
  /\ ~route_epoch_valid[r]
  /\ route_epoch' = [route_epoch EXCEPT ![r] = cell_vers[route_cell[r]]]
  /\ route_epoch_valid' = [route_epoch_valid EXCEPT ![r] = TRUE]
  /\ UNCHANGED <<cur_epoch, cell_vers, route_cell, route_ver, route_clean_valid, route_clean_epoch, last_fail_v1, last_fail_v2, last_fail_ep>>

MarkRouteClean(r) ==
  /\ ~route_clean_valid[r]
  /\ route_clean_epoch' = [route_clean_epoch EXCEPT ![r] = cell_vers[route_cell[r]]]
  /\ route_clean_valid' = [route_clean_valid EXCEPT ![r] = TRUE]
  /\ UNCHANGED <<cur_epoch, cell_vers, route_cell, route_ver, route_epoch, route_epoch_valid, last_fail_v1, last_fail_v2, last_fail_ep>>

RecordPairFail ==
  /\ route_epoch_valid[1]
  /\ route_epoch_valid[2]
  /\ (last_fail_v1 # route_ver[1] \/ last_fail_v2 # route_ver[2] \/ last_fail_ep # Max2(route_epoch[1], route_epoch[2]))
  /\ last_fail_v1' = route_ver[1]
  /\ last_fail_v2' = route_ver[2]
  /\ last_fail_ep' = Max2(route_epoch[1], route_epoch[2])
  /\ UNCHANGED <<cur_epoch, cell_vers, route_cell, route_ver, route_epoch, route_epoch_valid, route_clean_valid, route_clean_epoch>>

MoveRoute(r, new_cell) ==
  /\ cur_epoch < MaxEpoch
  /\ new_cell # route_cell[r]
  /\ LET next_ep == cur_epoch + 1
         old_cell == route_cell[r]
         touched == {old_cell, new_cell}
     IN
       /\ cur_epoch' = next_ep
       /\ cell_vers' = [c \in Cells |-> IF c \in touched THEN next_ep ELSE cell_vers[c]]
       /\ route_cell' = [route_cell EXCEPT ![r] = new_cell]
       /\ route_ver' = [route_ver EXCEPT ![r] = route_ver[r] + 1]
       /\ route_epoch_valid' =
            [q \in Routes |->
              IF q = r \/ route_cell[q] \in touched
              THEN FALSE
              ELSE route_epoch_valid[q]]
       /\ route_clean_valid' =
            [q \in Routes |->
              IF q = r \/ route_cell[q] \in touched
              THEN FALSE
              ELSE route_clean_valid[q]]
       /\ UNCHANGED <<route_epoch, route_clean_epoch, last_fail_v1, last_fail_v2, last_fail_ep>>

Next ==
  \/ (\E r \in Routes : ReadRouteEpoch(r))
  \/ (\E r \in Routes : MarkRouteClean(r))
  \/ RecordPairFail
  \/ (\E r \in Routes, c \in Cells : MoveRoute(r, c))

====
