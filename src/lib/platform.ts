export type Platform = "mac" | "windows";

export function detectPlatform(userAgent: string): Platform {
  return userAgent.includes("Windows") ? "windows" : "mac";
}

/** 開発中に、別の OS の見た目を確かめるための指定（`?platform=windows`） */
export function previewPlatform(search: string): Platform | null {
  const platform = new URLSearchParams(search).get("platform");
  return platform === "mac" || platform === "windows" ? platform : null;
}
