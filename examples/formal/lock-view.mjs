export const title = "Distributed Fencing-Token Lease Lock";

export function state(v) {
  return `owner:${v.owner} ep:${v.epoch}\nc1:${v.c1} · c2:${v.c2}`;
}

export function group(v) {
  if (v.owner === "c1") return "C1 Holds Lease";
  if (v.owner === "c2") return "C2 Holds Lease";
  if (v.c1 === "waiting" || v.c2 === "waiting") return "Contending";
  return "Idle";
}

export const colors = {
  Idle: "tan",
  Contending: "yellow",
  "C1 Holds Lease": "blue",
  "C2 Holds Lease": "teal",
};
