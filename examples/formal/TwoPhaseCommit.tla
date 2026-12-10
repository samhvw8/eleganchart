---- MODULE TwoPhaseCommit ----
VARIABLES rm1, rm2, tmState, tmPrepared1, tmPrepared2

TypeOK ==
  /\ rm1 \in {"working", "prepared", "committed", "aborted"}
  /\ rm2 \in {"working", "prepared", "committed", "aborted"}
  /\ tmState \in {"init", "committed", "aborted"}
  /\ tmPrepared1 \in BOOLEAN
  /\ tmPrepared2 \in BOOLEAN

Consistent ==
  /\ ~(rm1 = "committed" /\ rm2 = "aborted")
  /\ ~(rm1 = "aborted" /\ rm2 = "committed")

Init ==
  /\ rm1 = "working"
  /\ rm2 = "working"
  /\ tmState = "init"
  /\ tmPrepared1 = FALSE
  /\ tmPrepared2 = FALSE

RM1Prepare ==
  /\ rm1 = "working"
  /\ rm1' = "prepared"
  /\ tmPrepared1' = TRUE
  /\ UNCHANGED <<rm2, tmState, tmPrepared2>>

RM2Prepare ==
  /\ rm2 = "working"
  /\ rm2' = "prepared"
  /\ tmPrepared2' = TRUE
  /\ UNCHANGED <<rm1, tmState, tmPrepared1>>

TMCommit ==
  /\ tmState = "init"
  /\ tmPrepared1
  /\ tmPrepared2
  /\ tmState' = "committed"
  /\ UNCHANGED <<rm1, rm2, tmPrepared1, tmPrepared2>>

TMAbort ==
  /\ tmState = "init"
  /\ tmState' = "aborted"
  /\ UNCHANGED <<rm1, rm2, tmPrepared1, tmPrepared2>>

RM1Commit ==
  /\ tmState = "committed"
  /\ rm1 # "committed"
  /\ rm1' = "committed"
  /\ UNCHANGED <<rm2, tmState, tmPrepared1, tmPrepared2>>

RM2Commit ==
  /\ tmState = "committed"
  /\ rm2 # "committed"
  /\ rm2' = "committed"
  /\ UNCHANGED <<rm1, tmState, tmPrepared1, tmPrepared2>>

RM1Abort ==
  /\ (rm1 = "working" \/ tmState = "aborted")
  /\ rm1 # "aborted"
  /\ rm1 # "committed"
  /\ rm1' = "aborted"
  /\ UNCHANGED <<rm2, tmState, tmPrepared1, tmPrepared2>>

RM2Abort ==
  /\ (rm2 = "working" \/ tmState = "aborted")
  /\ rm2 # "aborted"
  /\ rm2 # "committed"
  /\ rm2' = "aborted"
  /\ UNCHANGED <<rm1, tmState, tmPrepared1, tmPrepared2>>

Next ==
  \/ RM1Prepare
  \/ RM2Prepare
  \/ TMCommit
  \/ TMAbort
  \/ RM1Commit
  \/ RM2Commit
  \/ RM1Abort
  \/ RM2Abort

====
