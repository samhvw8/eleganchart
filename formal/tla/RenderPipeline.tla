---- MODULE RenderPipeline ----
EXTENDS Naturals

VARIABLES stage, inputFormat, family, outputMode, layoutDone, boundsPositive, recoverable

Formats == {"mermaid", "json", "dot", "d2", "puml", "excalidraw"}
Families == {"graph", "structured", "formal"}

TypeOK ==
  /\ stage \in {"Idle", "Parsed", "Layered", "Routed", "Rendered", "Error"}
  /\ inputFormat \in {"none", "mermaid", "json", "dot", "d2", "puml", "excalidraw"}
  /\ family \in {"none", "graph", "structured", "formal"}
  /\ outputMode \in {"none", "geometric", "text"}
  /\ layoutDone \in BOOLEAN
  /\ boundsPositive \in BOOLEAN
  /\ recoverable \in BOOLEAN

RenderRequiresLayout ==
  /\ (stage \in {"Layered", "Routed"}) => layoutDone
  /\ (stage = "Rendered" /\ outputMode = "geometric") =>
       (layoutDone /\ boundsPositive /\ inputFormat # "none" /\ family # "none")
  /\ (stage = "Rendered" /\ outputMode = "text") =>
       (inputFormat # "none" /\ family # "none")
  /\ (stage = "Rendered") => (outputMode \in {"geometric", "text"})

BoundsPositive ==
  ((stage \in {"Layered", "Routed"}) \/ (stage = "Rendered" /\ outputMode = "geometric")) =>
    boundsPositive

Init ==
  /\ stage = "Idle"
  /\ inputFormat = "none"
  /\ family = "none"
  /\ outputMode = "none"
  /\ layoutDone = FALSE
  /\ boundsPositive = FALSE
  /\ recoverable = FALSE

Parse(fmt, fam) ==
  /\ stage = "Idle"
  /\ fmt \in Formats
  /\ fam \in Families
  /\ stage' = "Parsed"
  /\ inputFormat' = fmt
  /\ family' = fam
  /\ outputMode' = "none"
  /\ layoutDone' = FALSE
  /\ boundsPositive' = FALSE
  /\ recoverable' = FALSE

ParseFatal(fmt) ==
  /\ stage = "Idle"
  /\ fmt \in Formats
  /\ stage' = "Error"
  /\ inputFormat' = fmt
  /\ family' = "none"
  /\ outputMode' = "none"
  /\ layoutDone' = FALSE
  /\ boundsPositive' = FALSE
  /\ recoverable' = FALSE

LayoutGraph ==
  /\ stage = "Parsed"
  /\ stage' = "Layered"
  /\ layoutDone' = TRUE
  /\ boundsPositive' = TRUE
  /\ UNCHANGED <<inputFormat, family, outputMode, recoverable>>

LayoutFail ==
  /\ stage = "Parsed"
  /\ stage' = "Error"
  /\ layoutDone' = FALSE
  /\ boundsPositive' = FALSE
  /\ recoverable' = TRUE
  /\ UNCHANGED <<inputFormat, family, outputMode>>

RouteEdges ==
  /\ stage = "Layered"
  /\ layoutDone
  /\ boundsPositive
  /\ stage' = "Routed"
  /\ UNCHANGED <<inputFormat, family, outputMode, layoutDone, boundsPositive, recoverable>>

RouteFail ==
  /\ stage = "Layered"
  /\ stage' = "Error"
  /\ layoutDone' = FALSE
  /\ boundsPositive' = FALSE
  /\ recoverable' = TRUE
  /\ UNCHANGED <<inputFormat, family, outputMode>>

RenderText ==
  /\ stage = "Parsed"
  /\ stage' = "Rendered"
  /\ outputMode' = "text"
  /\ UNCHANGED <<inputFormat, family, layoutDone, boundsPositive, recoverable>>

RenderGeometric ==
  /\ stage = "Routed"
  /\ layoutDone
  /\ boundsPositive
  /\ stage' = "Rendered"
  /\ outputMode' = "geometric"
  /\ UNCHANGED <<inputFormat, family, layoutDone, boundsPositive, recoverable>>

RecoverFromError ==
  /\ stage = "Error"
  /\ recoverable = TRUE
  /\ stage' = "Idle"
  /\ inputFormat' = "none"
  /\ family' = "none"
  /\ outputMode' = "none"
  /\ layoutDone' = FALSE
  /\ boundsPositive' = FALSE
  /\ recoverable' = FALSE

ResetPipeline ==
  /\ stage = "Rendered"
  /\ stage' = "Idle"
  /\ inputFormat' = "none"
  /\ family' = "none"
  /\ outputMode' = "none"
  /\ layoutDone' = FALSE
  /\ boundsPositive' = FALSE
  /\ recoverable' = FALSE

Next ==
  \/ (\E fmt \in Formats, fam \in Families : Parse(fmt, fam))
  \/ (\E fmt \in Formats : ParseFatal(fmt))
  \/ LayoutGraph
  \/ LayoutFail
  \/ RouteEdges
  \/ RouteFail
  \/ RenderText
  \/ RenderGeometric
  \/ RecoverFromError
  \/ ResetPipeline

====
