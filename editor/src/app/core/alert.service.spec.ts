import { provideZonelessChangeDetection } from "@angular/core";
import { TestBed } from "@angular/core/testing";
import { AlertService } from "./alert.service";

describe("AlertService", () => {
  let service: AlertService;

  beforeEach(() => {
    jasmine.clock().install();
    jasmine.clock().mockDate(new Date(2026, 0, 1, 0, 0, 0));

    TestBed.configureTestingModule({
      providers: [provideZonelessChangeDetection()]
    });
    service = TestBed.inject(AlertService);
  });

  afterEach(() => {
    service.ngOnDestroy();
    jasmine.clock().uninstall();
  });

  it("opens saveChanges dialog with backdrop close disabled and resolves chosen action", async () => {
    const promise = service.saveChanges("profile.json");
    const dialog = service.activeDialog();
    expect(dialog).toBeTruthy();
    expect(dialog?.subtitle).toBe("profile.json");
    expect(dialog?.allowBackdropClose).toBeFalse();
    expect(dialog?.actions.map((a) => a.id)).toEqual(["discard", "cancel", "save"]);

    service.handleBackdropClick();
    expect(service.activeDialog()).toBeTruthy();

    service.resolveDialog("save");
    expect(service.activeDialog()).toBeNull();
    await expectAsync(promise).toBeResolvedTo("save");
  });

  it("dismisses saveChanges dialog as cancel", async () => {
    const promise = service.saveChanges();
    service.dismissDialog();
    expect(service.activeDialog()).toBeNull();
    await expectAsync(promise).toBeResolvedTo("cancel");
  });

  it("opens confirmSaveWithErrors with raw error text and allows backdrop dismiss", async () => {
    const rawMsg = "<script>alert(1)</script> unknown field";
    const promise = service.confirmSaveWithErrors(3, rawMsg);
    const dialog = service.activeDialog();
    expect(dialog).toBeTruthy();
    expect(dialog?.tone).toBe("warning");
    expect(dialog?.title).toContain("(3)");
    expect(dialog?.codeBlock).toBe(rawMsg);
    expect(dialog?.allowBackdropClose).toBeTrue();

    service.handleBackdropClick();
    expect(service.activeDialog()).toBeNull();
    await expectAsync(promise).toBeResolvedTo("dismiss");
  });

  it("resolves confirmSaveWithErrors for fix and saveAnyway", async () => {
    const p1 = service.confirmSaveWithErrors(1, "bad config");
    service.resolveDialog("fix");
    await expectAsync(p1).toBeResolvedTo("fix");

    const p2 = service.confirmSaveWithErrors(1, "bad config");
    service.resolveDialog("saveAnyway");
    await expectAsync(p2).toBeResolvedTo("saveAnyway");
  });

  it("auto-dismisses toasts and pauses/resumes timer on hover", () => {
    service.success("Saved");
    expect(service.toasts().length).toBe(1);
    const id = service.toasts()[0].id;

    jasmine.clock().tick(1500);
    expect(service.toasts().length).toBe(1);

    service.pauseToast(id);
    expect(service.toasts()[0].paused).toBeTrue();

    jasmine.clock().tick(5000);
    expect(service.toasts().length).toBe(1);

    service.resumeToast(id);
    expect(service.toasts()[0].paused).toBeFalse();

    jasmine.clock().tick(1499);
    expect(service.toasts().length).toBe(1);

    jasmine.clock().tick(2);
    expect(service.toasts().length).toBe(0);
  });

  it("caps visible toasts to 4 and supports manual dismissal", () => {
    service.info("one");
    service.info("two");
    service.warning("three");
    service.error("four");
    service.success("five");

    const toasts = service.toasts();
    expect(toasts.length).toBe(4);
    expect(toasts.map((t) => t.message)).toEqual(["two", "three", "four", "five"]);

    service.dismissToast(toasts[0].id);
    expect(service.toasts().map((t) => t.message)).toEqual(["three", "four", "five"]);
  });
});
