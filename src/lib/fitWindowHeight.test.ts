import { fitWindowHeight } from "./fitWindowHeight";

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

it("中身の高さが変わるか、窓が前に出るたびに、窓の高さを合わせる", () => {
  const content = document.createElement("div");
  const height = vi.spyOn(content, "offsetHeight", "get").mockReturnValue(273);
  const setHeight = vi.fn();
  fitWindowHeight(content, setHeight);

  resized();
  expect(setHeight).toHaveBeenLastCalledWith(273);
  height.mockReturnValue(400);
  window.dispatchEvent(new Event("focus"));
  expect(setHeight).toHaveBeenLastCalledWith(400);
});

it("中身が、いまの画面の使える高さを超えないようにする", () => {
  const content = document.createElement("div");
  const available = vi.spyOn(window.screen, "availHeight", "get").mockReturnValue(900);
  fitWindowHeight(content, () => {});
  expect(content.style.getPropertyValue("--screen-height")).toBe("900px");

  available.mockReturnValue(600);
  window.dispatchEvent(new Event("focus"));
  expect(content.style.getPropertyValue("--screen-height")).toBe("600px");
});
