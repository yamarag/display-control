import { detectPlatform } from "./platform";

it("Windows の WebView2 は windows", () => {
  const webView2 =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0";
  expect(detectPlatform(webView2)).toBe("windows");
});

it("ほかは mac", () => {
  const webKit =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)";
  expect(detectPlatform(webKit)).toBe("mac");
  expect(detectPlatform("")).toBe("mac");
});
