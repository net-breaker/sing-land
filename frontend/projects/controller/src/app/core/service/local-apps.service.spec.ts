import { AppMetadataDto, normalizeProcessPathKey } from "./app-metadata.service";
import {
  LocalAppCandidateDto,
  convertProcessRuleValues,
  filterLocalAppCandidates,
  findExistingAppRuleMatch,
  isCandidateSelectedInValue,
  toggleProcessRuleValue
} from "./local-apps.service";
import { CustomRule } from "./rules.service";

function makeCandidate(overrides: Partial<LocalAppCandidateDto> = {}): LocalAppCandidateDto {
  const processPath =
    overrides.processPath ?? "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe";
  const processName = overrides.processName ?? "chrome.exe";
  return {
    key: overrides.key ?? normalizeProcessPathKey(processPath),
    processName,
    processPath,
    displayName: overrides.displayName ?? "Google Chrome",
    iconDataUrl: overrides.iconDataUrl ?? null,
    isRunning: overrides.isRunning ?? true,
    hasVisibleWindow: overrides.hasVisibleWindow ?? true,
    isBackgroundSystem: overrides.isBackgroundSystem ?? false,
    isRecent: overrides.isRecent ?? false,
    hasActiveConnection: overrides.hasActiveConnection ?? false,
    metadataResolved: overrides.metadataResolved ?? false
  };
}

describe("local-apps.service helpers", () => {
  const chrome = makeCandidate({
    processName: "chrome.exe",
    processPath: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    displayName: "chrome",
    isRunning: true,
    hasVisibleWindow: true
  });

  const wechat = makeCandidate({
    processName: "WeChat.exe",
    processPath: "C:\\Program Files\\Tencent\\WeChat\\WeChat.exe",
    displayName: "WeChat",
    isRunning: false,
    hasVisibleWindow: false,
    isRecent: true
  });

  const svchost = makeCandidate({
    processName: "svchost.exe",
    processPath: "C:\\Windows\\System32\\svchost.exe",
    displayName: "svchost",
    isRunning: true,
    hasVisibleWindow: false,
    isBackgroundSystem: true
  });

  const curl = makeCandidate({
    processName: "curl.exe",
    processPath: "C:\\Tools\\curl.exe",
    displayName: "curl",
    isRunning: true,
    hasVisibleWindow: false,
    isBackgroundSystem: false,
    hasActiveConnection: true,
    isRecent: true
  });

  const metadataMap = new Map<string, AppMetadataDto>([
    [
      normalizeProcessPathKey(wechat.processPath),
      {
        processPath: wechat.processPath,
        displayName: "微信",
        iconDataUrl: "data:image/png;base64,WECHAT"
      }
    ]
  ]);

  it("filters candidates cleanly across apps, recent, and all tabs", () => {
    const all = [chrome, curl, wechat, svchost];

    expect(filterLocalAppCandidates(all, "apps", "", metadataMap).map((c) => c.processName)).toEqual(
      ["chrome.exe", "curl.exe", "WeChat.exe"]
    );

    expect(
      filterLocalAppCandidates(all, "recent", "", metadataMap).map((c) => c.processName)
    ).toEqual(["curl.exe", "WeChat.exe"]);

    expect(filterLocalAppCandidates(all, "all", "", metadataMap).map((c) => c.processName)).toEqual(
      ["chrome.exe", "curl.exe", "WeChat.exe", "svchost.exe"]
    );
  });

  it("searches across resolved localized displayName, processName, and processPath", () => {
    const all = [chrome, wechat, svchost];

    expect(
      filterLocalAppCandidates(all, "apps", "微信", metadataMap).map((c) => c.processName)
    ).toEqual(["WeChat.exe"]);

    expect(
      filterLocalAppCandidates(all, "all", "system32", metadataMap).map((c) => c.processName)
    ).toEqual(["svchost.exe"]);
  });

  it("toggles process values losslessly with case-insensitive matching", () => {
    const added = toggleProcessRuleValue("", "process_name", chrome);
    expect(added).toEqual({ nextValue: "chrome.exe", selected: true });
    expect(isCandidateSelectedInValue(added.nextValue, "process_name", chrome)).toBe(true);

    const addedSecond = toggleProcessRuleValue(added.nextValue, "process_name", wechat);
    expect(addedSecond).toEqual({ nextValue: "chrome.exe, WeChat.exe", selected: true });

    const removed = toggleProcessRuleValue("CHROME.EXE, WeChat.exe", "process_name", chrome);
    expect(removed).toEqual({ nextValue: "WeChat.exe", selected: false });
  });

  it("converts known picked entries between process_name and process_path", () => {
    const candidates = [chrome, wechat];

    const toPaths = convertProcessRuleValues(
      "chrome.exe, custom-cli",
      "process_name",
      "process_path",
      candidates
    );
    expect(toPaths).toBe(
      "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe, custom-cli"
    );

    const backToNames = convertProcessRuleValues(
      toPaths,
      "process_path",
      "process_name",
      candidates
    );
    expect(backToNames).toBe("chrome.exe, custom-cli");
  });

  it("detects existing enabled custom rules matching by process_path or process_name", () => {
    const rules: CustomRule[] = [
      {
        id: "r1",
        enabled: true,
        ruleType: "process_name",
        value: "chrome.exe",
        action: "route",
        outbound: "direct",
        invert: false,
        remark: ""
      },
      {
        id: "r2",
        enabled: false,
        ruleType: "process_path",
        value: wechat.processPath,
        action: "reject",
        outbound: "",
        invert: false,
        remark: ""
      }
    ];

    const chromeMatch = findExistingAppRuleMatch(chrome, rules, "direct");
    expect(chromeMatch?.matchedBy).toBe("process_name");
    expect(chromeMatch?.match.preset).toBe("direct");

    // Disabled rule should not be flagged as active existing rule.
    expect(findExistingAppRuleMatch(wechat, rules, "direct")).toBeNull();
  });
});
