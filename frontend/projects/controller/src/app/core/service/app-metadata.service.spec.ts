import {
  AppMetadataDto,
  formatFallbackAppName,
  getAppAvatarVisual,
  normalizeProcessPathKey,
  resolveAppDisplayName,
  resolveAppIconDataUrl
} from "./app-metadata.service";

describe("app-metadata.service helpers", () => {
  it("normalizes Windows paths case-insensitively and preserves Unix casing", () => {
    expect(
      normalizeProcessPathKey("C:\\Program Files\\Google\\Chrome\\Chrome.exe")
    ).toBe("c:\\program files\\google\\chrome\\chrome.exe");
    expect(normalizeProcessPathKey("C:/Users/Test/Telegram.exe")).toBe(
      "c:\\users\\test\\telegram.exe"
    );
    expect(normalizeProcessPathKey("/Applications/Telegram.app/Contents/MacOS/Telegram")).toBe(
      "/Applications/Telegram.app/Contents/MacOS/Telegram"
    );
  });

  it("strips .exe suffix for clean fallback display names", () => {
    expect(formatFallbackAppName("chrome.exe")).toBe("chrome");
    expect(formatFallbackAppName("Telegram.EXE")).toBe("Telegram");
    expect(formatFallbackAppName("curl")).toBe("curl");
    expect(formatFallbackAppName(".exe")).toBe(".exe");
  });

  it("computes deterministic avatar initial and tone index", () => {
    const a = getAppAvatarVisual("Google Chrome");
    const b = getAppAvatarVisual("Google Chrome");
    expect(a).toEqual(b);
    expect(a.initial).toBe("G");
    expect(a.toneIndex).toBeGreaterThanOrEqual(0);
    expect(a.toneIndex).toBeLessThan(6);

    expect(getAppAvatarVisual("微信").initial).toBe("微");
    expect(getAppAvatarVisual("").initial).toBe("?");
  });

  it("resolves display name and icon data URL from metadata map with fallback", () => {
    const chromePath = "C:\\Program Files\\Google\\Chrome\\chrome.exe";
    const map = new Map<string, AppMetadataDto>([
      [
        normalizeProcessPathKey(chromePath),
        {
          processPath: chromePath,
          displayName: "Google Chrome",
          iconDataUrl: "data:image/png;base64,AAAA"
        }
      ]
    ]);

    expect(resolveAppDisplayName(chromePath.toUpperCase(), "chrome.exe", map)).toBe(
      "Google Chrome"
    );
    expect(resolveAppIconDataUrl(chromePath.toUpperCase(), map)).toBe(
      "data:image/png;base64,AAAA"
    );

    expect(resolveAppDisplayName("C:\\Tools\\curl.exe", "curl.exe", map)).toBe("curl");
    expect(resolveAppIconDataUrl("C:\\Tools\\curl.exe", map)).toBeNull();
  });
});
