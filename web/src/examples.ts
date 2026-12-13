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
