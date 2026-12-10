---- MODULE DistributedLock ----
EXTENDS Naturals
VARIABLES c1, c2, owner, epoch, c1Token, c2Token

TypeOK ==
  /\ c1 \in {"idle", "waiting", "holding"}
  /\ c2 \in {"idle", "waiting", "holding"}
  /\ owner \in {"none", "c1", "c2"}
  /\ epoch \in {0, 1, 2}
  /\ c1Token \in {0, 1, 2}
  /\ c2Token \in {0, 1, 2}

MutualExclusion ==
  /\ ~(c1 = "holding" /\ c2 = "holding")
  /\ (c1 = "holding") => (owner = "c1")
  /\ (c2 = "holding") => (owner = "c2")

Init ==
  /\ c1 = "idle"
  /\ c2 = "idle"
  /\ owner = "none"
  /\ epoch = 0
  /\ c1Token = 0
  /\ c2Token = 0

C1Request ==
  /\ c1 = "idle"
  /\ c1' = "waiting"
  /\ UNCHANGED <<c2, owner, epoch, c1Token, c2Token>>

C2Request ==
  /\ c2 = "idle"
  /\ c2' = "waiting"
  /\ UNCHANGED <<c1, owner, epoch, c1Token, c2Token>>

C1Acquire ==
  /\ c1 = "waiting"
  /\ owner = "none"
  /\ epoch < 2
  /\ c1' = "holding"
  /\ owner' = "c1"
  /\ epoch' = epoch + 1
  /\ c1Token' = epoch + 1
  /\ UNCHANGED <<c2, c2Token>>

C2Acquire ==
  /\ c2 = "waiting"
  /\ owner = "none"
  /\ epoch < 2
  /\ c2' = "holding"
  /\ owner' = "c2"
  /\ epoch' = epoch + 1
  /\ c2Token' = epoch + 1
  /\ UNCHANGED <<c1, c1Token>>

C1Release ==
  /\ c1 = "holding"
  /\ owner = "c1"
  /\ c1' = "idle"
  /\ owner' = "none"
  /\ UNCHANGED <<c2, epoch, c1Token, c2Token>>

C2Release ==
  /\ c2 = "holding"
  /\ owner = "c2"
  /\ c2' = "idle"
  /\ owner' = "none"
  /\ UNCHANGED <<c1, epoch, c1Token, c2Token>>

C1TimeoutFence ==
  /\ c1 = "holding"
  /\ c2 = "waiting"
  /\ epoch < 2
  /\ c1' = "idle"
  /\ c2' = "holding"
  /\ owner' = "c2"
  /\ epoch' = epoch + 1
  /\ c2Token' = epoch + 1
  /\ UNCHANGED c1Token

Next ==
  \/ C1Request
  \/ C2Request
  \/ C1Acquire
  \/ C2Acquire
  \/ C1Release
  \/ C2Release
  \/ C1TimeoutFence

====
