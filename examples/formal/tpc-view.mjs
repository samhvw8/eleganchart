export const title = "Two-Phase Commit (2 Resource Managers)";

export function state(v) {
  return `TM:${v.tmState}\nRM1:${v.rm1} · RM2:${v.rm2}`;
}

export function group(v) {
  if (v.rm1 === "committed" && v.rm2 === "committed") return "Committed";
  if (v.tmState === "aborted" || v.rm1 === "aborted" || v.rm2 === "aborted") return "Aborted";
  if (v.tmState === "committed") return "Commit Phase";
  if (v.rm1 === "prepared" || v.rm2 === "prepared") return "Prepared";
  return "Working";
}

export const colors = {
  Working: "tan",
  Prepared: "blue",
  "Commit Phase": "purple",
  Committed: "teal",
  Aborted: "orange",
};
