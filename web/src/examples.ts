import c4EcommerceLevelsRaw from "../../examples/extreme/c4-ecommerce-levels.json?raw";
import c4FintechMegaRaw from "../../examples/extreme/c4-fintech-mega.mmd?raw";
import cloudArchD2Raw from "../../examples/importers/cloud-arch.d2?raw";
import checkoutSeqPumlRaw from "../../examples/importers/checkout-seq.puml?raw";
import serviceMeshDotRaw from "../../examples/importers/service-mesh.dot?raw";
import checkoutLiveRaw from "../../examples/checkout.mmd?raw";
import cloudPlatformLayersRaw from "../../examples/complex/cloud-platform-layers.json?raw";
import mindmapArchRaw from "../../examples/mindmap-architecture.mmd?raw";
import orderSagaStateRaw from "../../examples/complex/order-saga-state.mmd?raw";
import orderSwimlaneRaw from "../../examples/families/order-swimlane.mmd?raw";
import patternAlexanderRaw from "../../examples/pattern-alexander.mmd?raw";
import patternConceptAtlasRaw from "../../examples/pattern-concept-atlas.mmd?raw";
import patternWebStrataRaw from "../../examples/pattern-web-strata.mmd?raw";
import paymentsDeltaRaw from "../../examples/families/payments-delta.json?raw";
import payment3dsSeqRaw from "../../examples/complex/payment-3ds-sequence.mmd?raw";
import pipelineRaw from "../../examples/pipeline.mmd?raw";
import platformRoadmapRaw from "../../examples/complex/platform-roadmap-timeline.mmd?raw";
import architectureQuadrantRaw from "../../examples/complex/architecture-quadrant.mmd?raw";
import releaseGanttRaw from "../../examples/complex/release-gantt.mmd?raw";
import releaseGitgraphRaw from "../../examples/complex/release-gitgraph.mmd?raw";
import revenueXychartRaw from "../../examples/families/revenue-xychart.mmd?raw";
import saasBillingErRaw from "../../examples/complex/saas-billing-er.mmd?raw";
import shapesClassRaw from "../../examples/shapes-class.mmd?raw";
import tcpPacketRaw from "../../examples/families/tcp-header-packet.mmd?raw";
import trafficFunnelSankeyRaw from "../../examples/complex/traffic-funnel-sankey.mmd?raw";
import trafficPieRaw from "../../examples/families/traffic-pie.mmd?raw";

export interface StarterExample {
  id: string;
  group: string;
  label: string;
  from: "auto" | "mermaid" | "json" | "d2" | "dot" | "puml";
  preset: string;
  layout: string;
  source: string;
}

const C4_CHECKOUT_STARTER = `%% title: Checkout & Settlement Architecture
%% phase: Client=tan:Edge, GW=tan:Edge, Cart=blue:Core, Inv=blue:Core, PSP=blue:Core, DB=teal:Data, Kafka=teal:Data, Ledger=teal:Data
flowchart LR
  subgraph Edge & Gateway
    Client[Web & Mobile Client] -->|HTTPS GraphQL| GW[API Gateway]
  end
  subgraph Core Services
    GW -->|Auth + Rate Limit| Cart[Checkout Service]
    Cart -->|Reserve Stock| Inv[Inventory Engine]
    Cart -->|Authorize Payment| PSP[Payment Adapter]
  end
  subgraph Data & Ledger
    Inv -->|Atomic Lock| DB[(Postgres OLTP)]
    PSP -->|Settlement Event| Kafka[[Outbox Bus]]
    Kafka -->|Async Reconciliation| Ledger[(Double-Entry Ledger)]
  end
`;

export const EXAMPLES: StarterExample[] = [
  // 1. Pattern & Concept Atlas
  {
    id: "concept-atlas",
    group: "Pattern & Concept Atlas",
    label: "Concept Atlas — Hysteresis Twins (PatternMap)",
    from: "mermaid",
    preset: "pattern",
    layout: "atlas",
    source: patternConceptAtlasRaw,
  },
  {
    id: "pattern-alexander",
    group: "Pattern & Concept Atlas",
    label: "Alexander Pattern Semi-Lattice (PatternMap)",
    from: "mermaid",
    preset: "pattern",
    layout: "atlas",
    source: patternAlexanderRaw,
  },
  {
    id: "pattern-web-strata",
    group: "Pattern & Concept Atlas",
    label: "Web Design Stratified Lattice (Pattern Ink)",
    from: "mermaid",
    preset: "pattern-ink",
    layout: "atlas",
    source: patternWebStrataRaw,
  },
  {
    id: "mindmap",
    group: "Pattern & Concept Atlas",
    label: "Platform Architecture Mindmap (Organic Ink)",
    from: "mermaid",
    preset: "pattern",
    layout: "organic",
    source: mindmapArchRaw,
  },

  // 2. Architecture & C4
  {
    id: "c4-checkout",
    group: "Architecture & C4",
    label: "Checkout Referral Architecture (C4 Flow)",
    from: "mermaid",
    preset: "c4",
    layout: "flow",
    source: C4_CHECKOUT_STARTER,
  },
  {
    id: "c4-fintech-mega",
    group: "Architecture & C4",
    label: "Global Fintech Mega Architecture (Circuit)",
    from: "mermaid",
    preset: "circuit",
    layout: "flow",
    source: c4FintechMegaRaw,
  },
  {
    id: "c4-ecommerce-json",
    group: "Architecture & C4",
    label: "C4 E-Commerce L1/L2/L3 Multi-Section (JSON IR)",
    from: "json",
    preset: "c4",
    layout: "flow",
    source: c4EcommerceLevelsRaw,
  },
  {
    id: "payments-delta",
    group: "Architecture & C4",
    label: "Payments Architecture Delta Diff (JSON IR)",
    from: "json",
    preset: "report",
    layout: "auto",
    source: paymentsDeltaRaw,
  },
  {
    id: "cloud-layers",
    group: "Architecture & C4",
    label: "Cloud Platform Stack Layers (JSON IR)",
    from: "json",
    preset: "neon",
    layout: "auto",
    source: cloudPlatformLayersRaw,
  },
  {
    id: "deployment",
    group: "Architecture & C4",
    label: "Multi-Region Cloud Topology (Deployment · Terminal)",
    from: "mermaid",
    preset: "terminal",
    layout: "auto",
    source: `deployment LR
  title Multi-Region Checkout Deployment
  zone "AWS VPC" {
    host "Edge Cluster" {
      artifact gw "API Gateway" [replicas:3] [port:443]
      api[Core API x2 :8080]
    }
    host "Data Tier" {
      pg[(Postgres x2 :5432)]
    }
  }
  gw --> api : gRPC :8080
  api --> pg : TLS :5432`,
  },
  {
    id: "eventmodel",
    group: "Architecture & C4",
    label: "Order Checkout Slices (Event Model)",
    from: "mermaid",
    preset: "editorial-cool",
    layout: "auto",
    source: `eventModel
  title Order Checkout Event Model
  slice "Place Order" {
    ui cart[Cart Screen]
    cmd place[PlaceOrder]
    event placed[OrderPlaced]
    view summary[Order Summary]
    auto notify[Send Receipt]
    cart -> place : submit
    place -> placed : emit
    placed -> summary : project
    placed -> notify : trigger
  }`,
  },
  {
    id: "wardley",
    group: "Architecture & C4",
    label: "Cloud Platform Evolution (Wardley Map)",
    from: "mermaid",
    preset: "editorial-focus",
    layout: "auto",
    source: `wardleyMap
  title Cloud Platform Strategy
  anchor "End User" [0.95]
  component "Web Portal" [0.82, 0.60]
  component "Auth Engine" [0.65, 0.35] inertia
  component Compute [0.30, 0.72]
  evolve "Auth Engine" -> 0.68
  End User -> Web Portal
  Web Portal -> Auth Engine
  Auth Engine -.-> Compute : hosts`,
  },
  {
    id: "blueprint",
    group: "Architecture & C4",
    label: "Clinic Visit Channels (Service Blueprint)",
    from: "mermaid",
    preset: "report",
    layout: "auto",
    source: `serviceBlueprint
  title Clinic Visit Experience
  stage "Check-in" {
    evidence "Lobby Kiosk"
    customer c1 "Scan QR Code"
    frontstage f1 "Greet & Verify ID"
    backstage b1 "Pull Patient Record"
    support s1 "EHR Database"
    fail f1
  }
  stage "Consult" {
    evidence "Exam Room"
    customer c2 "Describe Symptoms"
    frontstage f2 "Run Exam"
    backstage b2 "Update Chart"
    support s2 "Lab Gateway"
  }
  c1 -> c2 : walk in
  f1 -> b1 : lookup`,
  },

  // 3. Statecharts, Flows & Swimlanes
  {
    id: "order-saga",
    group: "Statecharts, Flows & Swimlanes",
    label: "Order Saga State Machine (Formal)",
    from: "mermaid",
    preset: "formal",
    layout: "flow",
    source: orderSagaStateRaw,
  },
  {
    id: "checkout-live",
    group: "Statecharts, Flows & Swimlanes",
    label: "Checkout Attribution Flow (Live Motion)",
    from: "mermaid",
    preset: "live",
    layout: "flow",
    source: checkoutLiveRaw,
  },
  {
    id: "order-swimlane",
    group: "Statecharts, Flows & Swimlanes",
    label: "Fulfillment Order Swimlanes (Mermaid)",
    from: "mermaid",
    preset: "c4",
    layout: "auto",
    source: orderSwimlaneRaw,
  },
  {
    id: "pipeline",
    group: "Statecharts, Flows & Swimlanes",
    label: "Ingestion Verification Pipeline (Mermaid)",
    from: "mermaid",
    preset: "report",
    layout: "flow",
    source: pipelineRaw,
  },
  {
    id: "fishbone",
    group: "Statecharts, Flows & Swimlanes",
    label: "Latency Root-Cause Bones (Fishbone)",
    from: "mermaid",
    preset: "editorial-cool",
    layout: "auto",
    source: `ishikawa
  title Checkout Latency Investigation
  effect "High P99 Latency"
  category "Database" { "Lock contention", "Missing composite index" }
  category "Network": Cross-AZ hops, TLS handshake overhead
  category "Application"
    - N+1 ORM queries
    - GC pause spikes
  category "Infrastructure" { "CPU throttling on pods" }`,
  },
  {
    id: "traceability",
    group: "Statecharts, Flows & Swimlanes",
    label: "Requirement Verification Links (Traceability)",
    from: "mermaid",
    preset: "formal",
    layout: "auto",
    source: `traceability
  title Auth & Rate-Limit Traceability
  column "Requirements" {
    REQ-1 "Rate Limit"
    REQ-2 "Audit Trail"
  }
  column "Design" {
    DES-1 "Token Bucket"
    DES-2 "Event Sink"
  }
  column "Tests" {
    TST-1 "Burst E2E"
  }
  REQ-1 -> DES-1
  REQ-2 -> DES-2
  DES-1 -> TST-1`,
  },
  {
    id: "security-matrix",
    group: "Statecharts, Flows & Swimlanes",
    label: "Platform RBAC Permissions (Security Matrix)",
    from: "mermaid",
    preset: "graphite",
    layout: "auto",
    source: `securityMatrix
  title Platform RBAC Matrix
  roles: Viewer, Operator, Security, Admin
  group "Edge"
  Component "API Gateway": R, RW, AUDIT, ADMIN
  Component "WAF Rules": R, -, RW, ADMIN
  group "Data"
  Component "Secrets Vault": DENY, R, AUDIT, RWX`,
  },
  {
    id: "kanban",
    group: "Statecharts, Flows & Swimlanes",
    label: "Q3 Delivery WIP Board (Kanban)",
    from: "mermaid",
    preset: "c4",
    layout: "auto",
    source: `kanban
  title Q3 Platform Delivery
  column "Todo" [wip:3] {
    K-1 "Schema migration" [tag:db] [owner:sam]
    --- Release v1.0 ---
    K-2 "Multi-region failover" [tag:infra] [blocked]
  }
  column "Doing" [wip:1] {
    K-3 "Rate limiter" [tag:edge] [owner:lin]
  }
  column "Done" {
    K-4 "Canary rollback" [tag:ops]
  }`,
  },
  {
    id: "loop",
    group: "Statecharts, Flows & Swimlanes",
    label: "Product Growth Flywheel (Loop)",
    from: "mermaid",
    preset: "editorial-focus",
    layout: "auto",
    source: `flywheel
  title Product Growth Flywheel
  hub "Compounding Value" | "Self-reinforcing"
  1 "Acquire" ->|converts| "Activate"
  "Activate" ->|delivers| "Retain"
  "Retain" ->|refers| "Acquire"`,
  },

  // 4. Sequence, ER & UML
  {
    id: "sequence-3ds",
    group: "Sequence, ER & UML",
    label: "3DS Card Challenge Flow (Sequence)",
    from: "mermaid",
    preset: "report",
    layout: "auto",
    source: payment3dsSeqRaw,
  },
  {
    id: "saas-er",
    group: "Sequence, ER & UML",
    label: "SaaS Multi-Tenant Billing Schema (ER)",
    from: "mermaid",
    preset: "compact",
    layout: "auto",
    source: saasBillingErRaw,
  },
  {
    id: "shapes-class",
    group: "Sequence, ER & UML",
    label: "Renderer Class Hierarchy (UML Class)",
    from: "mermaid",
    preset: "c4",
    layout: "auto",
    source: shapesClassRaw,
  },

  // 5. Planning, Data & Systems
  {
    id: "timeline",
    group: "Planning, Data & Systems",
    label: "Platform Delivery Roadmap (Timeline)",
    from: "mermaid",
    preset: "slides",
    layout: "auto",
    source: platformRoadmapRaw,
  },
  {
    id: "gantt",
    group: "Planning, Data & Systems",
    label: "v2.0 Launch Schedule (Gantt)",
    from: "mermaid",
    preset: "executive",
    layout: "auto",
    source: releaseGanttRaw,
  },
  {
    id: "sankey",
    group: "Planning, Data & Systems",
    label: "Traffic Attribution Funnel (Sankey)",
    from: "mermaid",
    preset: "c4",
    layout: "auto",
    source: trafficFunnelSankeyRaw,
  },
  {
    id: "quadrant",
    group: "Planning, Data & Systems",
    label: "Architecture Tradeoff Matrix (Quadrant)",
    from: "mermaid",
    preset: "report",
    layout: "auto",
    source: architectureQuadrantRaw,
  },
  {
    id: "gitgraph",
    group: "Planning, Data & Systems",
    label: "Release Train Branch History (GitGraph)",
    from: "mermaid",
    preset: "neon",
    layout: "auto",
    source: releaseGitgraphRaw,
  },
  {
    id: "packet",
    group: "Planning, Data & Systems",
    label: "TCP Header Bit-Fields (Packet)",
    from: "mermaid",
    preset: "formal",
    layout: "auto",
    source: tcpPacketRaw,
  },
  {
    id: "xychart",
    group: "Planning, Data & Systems",
    label: "Annual Recurring Revenue (XY Chart)",
    from: "mermaid",
    preset: "slides",
    layout: "auto",
    source: revenueXychartRaw,
  },
  {
    id: "pie",
    group: "Planning, Data & Systems",
    label: "API Traffic Breakdown (Pie Chart)",
    from: "mermaid",
    preset: "report",
    layout: "auto",
    source: trafficPieRaw,
  },
  {
    id: "pert",
    group: "Planning, Data & Systems",
    label: "Launch Critical Path Network (PERT · Graphite)",
    from: "mermaid",
    preset: "graphite",
    layout: "auto",
    source: `pert LR
  title Launch Schedule
  task A "API Spec" 3d
  task B "Backend" 4d after A
  task C "Docs" 2d after A
  task D "Launch" 1d after B, C`,
  },
  {
    id: "waterfall",
    group: "Planning, Data & Systems",
    label: "Annual Recurring Revenue Bridge (Waterfall)",
    from: "mermaid",
    preset: "slides",
    layout: "auto",
    source: `waterfall
  title Annual Recurring Revenue Bridge
  unit: "$M"
  start "Opening ARR" 120
  add "New Logos" 48
  + "Expansion" 26
  sub "Churn" 18
  total "Closing ARR"`,
  },
  {
    id: "radar",
    group: "Planning, Data & Systems",
    label: "Diagram Engine Benchmark (Radar)",
    from: "mermaid",
    preset: "editorial-cool",
    layout: "auto",
    source: `radarChart
  title "Diagram Engine Benchmark"
  axis ["Latency", "Cost", "Scale", "Safety", "DX"]
  max: 10
  series "eleganchart" [9, 10, 9, 10, 9]
  series "Default Mermaid" [4, 7, 5, 3, 6]`,
  },
  {
    id: "heatmap",
    group: "Planning, Data & Systems",
    label: "Weekly Service Error Matrix (Heatmap)",
    from: "mermaid",
    preset: "report",
    layout: "auto",
    source: `heatmap
  title "Weekly Error Rate"
  x: [Mon, Tue, Wed, Thu, Fri]
  min: 0
  max: 100
  row "API" [12, 45, 78, 34, 19]
  row "Worker" [5, 22, 91, 60, 41]`,
  },
  {
    id: "unitgrid",
    group: "Planning, Data & Systems",
    label: "Cluster Migration Waffles (10x10 Unit Grid)",
    from: "mermaid",
    preset: "editorial-focus",
    layout: "auto",
    source: `unitGrid
  title "Migration Progress"
  total: 100
  item "Migrated" 68
  item "Pending" 24
  item "Blocked" 8`,
  },
  {
    id: "treemap",
    group: "Planning, Data & Systems",
    label: "Cluster Storage Footprint (Treemap)",
    from: "mermaid",
    preset: "c4",
    layout: "auto",
    source: `treemap
  title "Storage Footprint"
  unit: "TB"
  group "Relational" { "Postgres OLTP" 42, "Read Replicas" 18 }
  "ClickHouse" 28
  "Object Store" 12`,
  },
  {
    id: "funnel",
    group: "Planning, Data & Systems",
    label: "CLI Conversion Drop-Off (Funnel)",
    from: "mermaid",
    preset: "executive",
    layout: "auto",
    source: `funnel
  title "CLI Adoption Funnel"
  "Visited Docs" 10000
  "Opened Workbench" 4200
  "Rendered SVG" 2850
  "Exported" 1400`,
  },

  // 6. Importers (D2, DOT, PlantUML)
  {
    id: "d2-arch",
    group: "Importers (D2, DOT, PlantUML)",
    label: "Global Edge Cloud Mesh (D2)",
    from: "d2",
    preset: "c4-dark",
    layout: "flow",
    source: cloudArchD2Raw,
  },
  {
    id: "dot-mesh",
    group: "Importers (D2, DOT, PlantUML)",
    label: "Zero-Trust Service Mesh (Graphviz DOT)",
    from: "dot",
    preset: "circuit",
    layout: "bands",
    source: serviceMeshDotRaw,
  },
  {
    id: "puml-seq",
    group: "Importers (D2, DOT, PlantUML)",
    label: "Checkout PSP Sequence (PlantUML)",
    from: "puml",
    preset: "report",
    layout: "auto",
    source: checkoutSeqPumlRaw,
  },
];
