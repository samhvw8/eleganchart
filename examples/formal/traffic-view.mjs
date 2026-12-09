export const title = "Traffic Light Controller";

export function state(v) {
  return String(v.light);
}

export function group(v) {
  if (v.light === "Green") return "Proceed";
  if (v.light === "Yellow") return "Caution";
  return "Stop";
}

export const colors = {
  Stop: "pink",
  Proceed: "teal",
  Caution: "yellow",
};
