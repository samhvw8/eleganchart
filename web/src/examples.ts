export interface StarterExample {
  id: string;
  label: string;
  from: "auto" | "mermaid" | "json" | "d2" | "dot";
  preset: string;
  layout: string;
  source: string;
}

export const EXAMPLES: StarterExample[] = [
  {
    id: "c4-checkout",
    label: "Checkout Referral Architecture (Mermaid)",
    from: "mermaid",
    preset: "c4",
    layout: "flow",
    source: `%% title: Checkout & Settlement Architecture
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
`,
  },
  {
    id: "order-saga",
    label: "Order Saga State Machine (Statechart)",
    from: "mermaid",
    preset: "formal",
    layout: "flow",
    source: `stateDiagram-v2
  [*] --> Received
  Received --> Validated: Parse cart & limits
  Validated --> FraudHold: High risk score
  FraudHold --> Validated: Analyst approves
  Validated --> InvReserved: Lock warehouse stock
  InvReserved --> PaymentPending: Create payment intent
  PaymentPending --> Captured: Acquirer settle ok
  PaymentPending --> Compensating: Payment declined
  Compensating --> Canceled: Stock unlocked
  Captured --> Shipped: Generate shipping label
  Shipped --> Delivered: Proof of delivery
  Delivered --> [*]
`,
  },
  {
    id: "sequence-3ds",
    label: "3DS Payment Flow (Sequence)",
    from: "mermaid",
    preset: "report",
    layout: "auto",
    source: `sequenceDiagram
  autonumber
  participant Customer
  participant Checkout as Checkout API
  participant ACS as 3DS ACS
  participant PSP as Card Acquirer

  Customer->>Checkout: Submit Order
  Checkout->>PSP: Authorize (3DS check)
  PSP-->>Checkout: Challenge Required
  Checkout-->>Customer: Redirect to 3DS Challenge
  Customer->>ACS: Approve OTP
  ACS-->>Checkout: CAVV Signed Token
  Checkout->>PSP: Capture Authorized Funds
  PSP-->>Customer: Payment Confirmed
`,
  },
  {
    id: "saas-er",
    label: "SaaS Multi-Tenant Schema (ER)",
    from: "mermaid",
    preset: "compact",
    layout: "auto",
    source: `erDiagram
  TENANT ||--o{ USER : "has members"
  TENANT ||--o{ SUBSCRIPTION : "subscribes"
  SUBSCRIPTION ||--|{ INVOICE : "generates"
  INVOICE ||--o{ PAYMENT_ATTEMPT : "settles"
  TENANT {
    uuid id PK
    string slug UK
    string plan_tier
  }
  INVOICE {
    uuid id PK
    bigint amount_cents
    string status
  }
`,
  },
  {
    id: "mindmap",
    label: "Architecture Knowledge Map (Mindmap)",
    from: "mermaid",
    preset: "pattern",
    layout: "organic",
    source: `mindmap
  root((Eleganchart Engine))
    Frontends
      Mermaid 14 Families
      Typed JSON IR
      D2 & Graphviz DOT
      PlantUML & Excalidraw
    Routing & Layout
      Flow & Banded Tracks
      1D Strip Spatial Grids
      Zero-Overlap Deconfliction
    Exports
      Editorial SVG
      Standalone HTML
      Excalidraw & Draw.io
`,
  },
  {
    id: "timeline",
    label: "Platform Delivery Roadmap (Timeline)",
    from: "mermaid",
    preset: "slides",
    layout: "auto",
    source: `timeline
  title Platform Engine Evolution
  section Phase 1 Foundation
    Q1 : Deterministic Layered Core
       : Zero-Overlap Edge Router
  section Phase 2 Multi-Format
    Q2 : Sequence, ER, Gantt, Sankey
       : D2, DOT, PlantUML Importers
  section Phase 3 Scale & Proofs
    Q3 : 13.7x Large-Graph Speedup
       : Lean 4 & TLA+ Spec Checks
`,
  },
  {
    id: "sankey",
    label: "Traffic Attribution Funnel (Sankey)",
    from: "mermaid",
    preset: "report",
    layout: "auto",
    source: `sankey-beta
Organic Search,Landing Page,420
Docs & Blog,Landing Page,210
Landing Page,Interactive Demo,340
Landing Page,Pricing Page,190
Interactive Demo,Signup,240
Pricing Page,Signup,110
Signup,Active Team,260
`,
  },
  {
    id: "d2-arch",
    label: "Cloud Edge Mesh (D2)",
    from: "d2",
    preset: "c4-dark",
    layout: "flow",
    source: `direction: right
cdn: Global Edge CDN {
  shape: hexagon
}
gateway: Zero-Trust Gateway
auth: OIDC Token Service
core: Worker Cluster
pg: Primary Postgres {
  shape: cylinder
}

cdn -> gateway: TLS 1.3
gateway -> auth: Verify JWT
gateway -> core: gRPC Dispatch
core -> pg: Read/Write Tx
`,
  },
  {
    id: "dot-mesh",
    label: "Service Dependency Mesh (Graphviz DOT)",
    from: "dot",
    preset: "circuit",
    layout: "bands",
    source: `digraph ServiceMesh {
  rankdir=LR;
  edge_proxy -> auth_svc [label="Verify"];
  edge_proxy -> catalog_svc [label="Browse"];
  catalog_svc -> search_idx [label="Query"];
  edge_proxy -> order_svc [label="Checkout"];
  order_svc -> payment_svc [label="Charge"];
  order_svc -> inventory_svc [label="Reserve"];
  payment_svc -> audit_log [label="Emit"];
}
`,
  },
];
