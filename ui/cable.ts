/** The virtual cable this platform uses: VB-CABLE on Windows, BlackHole on macOS. */
export const MAC = navigator.userAgent.includes("Mac");

export const CABLE = MAC
  ? { name: "BlackHole", mic: "BlackHole 2ch" }
  : { name: "VB-CABLE", mic: "CABLE Output" };
