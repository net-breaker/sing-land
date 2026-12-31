import { describe, expect, it } from "vitest";
import { formatError, isPrivilegeRequiredError, PRIVILEGE_REQUIRED_PREFIX } from "./error.util";

describe("error.util", () => {
  it("formats Error instances, plain objects with message, and primitives", () => {
    expect(formatError(new Error("boom"))).toBe("boom");
    expect(formatError({ code: "IO", message: "disk full" })).toBe("disk full");
    expect(formatError("raw failure")).toBe("raw failure");
    expect(formatError(404)).toBe("404");
  });

  it("detects privilege-required errors from both structured objects and string prefixes", () => {
    expect(isPrivilegeRequiredError({ code: "PRIVILEGE_REQUIRED", reasons: "tun" })).toBe(true);
    expect(isPrivilegeRequiredError(`${PRIVILEGE_REQUIRED_PREFIX}tun_inbound`)).toBe(true);
    expect(isPrivilegeRequiredError(new Error(`${PRIVILEGE_REQUIRED_PREFIX}port`))).toBe(true);
    expect(isPrivilegeRequiredError(new Error("network timeout"))).toBe(false);
    expect(isPrivilegeRequiredError({ code: "OTHER", message: "nope" })).toBe(false);
  });
});
