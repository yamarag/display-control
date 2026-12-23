import { fitWindow } from "./fitWindow";

let resized: () => void;

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: () => void) {
        resized = callback;
      }
      observe() {}
    },
  );
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it("中身の大きさが変わるか、窓が前に出るたびに、窓の大きさを合わせる", () => {
  const content = document.createElement("div");
  const height = vi.spyOn(content, "offsetHeight", "get").mockReturnValue(273);
  const width = vi.spyOn(content, "offsetWidth", "get").mockReturnValue(320);
  const setSize = vi.fn();
  fitWindow(content, setSize);

  resized();
  expect(setSize).toHaveBeenLastCalledWith(320, 273);
  height.mockReturnValue(400);
  width.mockReturnValue(462);
  window.dispatchEvent(new Event("focus"));
  expect(setSize).toHaveBeenLastCalledWith(462, 400);
});

it("中身が、いまの画面の使える高さを超えないようにする", () => {
  const content = document.createElement("div");
  const available = vi.spyOn(window.screen, "availHeight", "get").mockReturnValue(900);
  fitWindow(content, () => {});
  expect(content.style.getPropertyValue("--screen-height")).toBe("900px");

  available.mockReturnValue(600);
  window.dispatchEvent(new Event("focus"));
  expect(content.style.getPropertyValue("--screen-height")).toBe("600px");
});
