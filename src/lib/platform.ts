export type Platform = "mac" | "windows";

export function detectPlatform(userAgent: string): Platform {
  return userAgent.includes("Windows") ? "windows" : "mac";
}
