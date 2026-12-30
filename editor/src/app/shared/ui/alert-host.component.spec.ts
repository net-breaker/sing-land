import { provideZonelessChangeDetection } from "@angular/core";
import { ComponentFixture, TestBed } from "@angular/core/testing";
import { AlertService } from "../../core/alert.service";
import { AlertHostComponent } from "./alert-host.component";

describe("AlertHostComponent", () => {
  let fixture: ComponentFixture<AlertHostComponent>;
  let alertService: AlertService;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [AlertHostComponent],
      providers: [provideZonelessChangeDetection()]
    }).compileComponents();

    fixture = TestBed.createComponent(AlertHostComponent);
    alertService = TestBed.inject(AlertService);
    await fixture.whenStable();
  });

  afterEach(() => {
    alertService.ngOnDestroy();
  });

  it("renders saveChanges dialog and resolves action on button click", async () => {
    const promise = alertService.saveChanges("demo.json");
    fixture.detectChanges();

    const el = fixture.nativeElement as HTMLElement;
    expect(el.querySelector(".aether-modal-sheet")).toBeTruthy();
    expect(el.querySelector(".aether-modal-subtitle")?.textContent?.trim()).toBe("demo.json");

    const discardBtn = el.querySelector<HTMLButtonElement>("[data-action-id='discard']");
    expect(discardBtn).toBeTruthy();
    discardBtn!.click();
    fixture.detectChanges();

    await expectAsync(promise).toBeResolvedTo("discard");
    expect(el.querySelector(".aether-modal-sheet")).toBeNull();
  });

  it("safely renders codeBlock text without interpreting HTML and dismisses on Escape", async () => {
    const payload = "<b>invalid</b> & error";
    const promise = alertService.confirmSaveWithErrors(2, payload);
    fixture.detectChanges();

    const el = fixture.nativeElement as HTMLElement;
    const code = el.querySelector(".aether-modal-code");
    expect(code?.textContent).toBe(payload);
    expect(code?.querySelector("b")).toBeNull();

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    fixture.detectChanges();

    await expectAsync(promise).toBeResolvedTo("dismiss");
    expect(el.querySelector(".aether-modal-sheet")).toBeNull();
  });

  it("renders toasts, pauses on hover, and dismisses on close button click", () => {
    alertService.error("Format failed");
    fixture.detectChanges();

    const el = fixture.nativeElement as HTMLElement;
    const toast = el.querySelector<HTMLElement>(".aether-toast");
    expect(toast).toBeTruthy();
    expect(toast?.classList.contains("tone-error")).toBeTrue();
    expect(toast?.getAttribute("role")).toBe("alert");

    toast!.dispatchEvent(new MouseEvent("mouseenter"));
    fixture.detectChanges();
    expect(toast?.classList.contains("is-paused")).toBeTrue();

    toast!.dispatchEvent(new MouseEvent("mouseleave"));
    fixture.detectChanges();
    expect(toast?.classList.contains("is-paused")).toBeFalse();

    const closeBtn = el.querySelector<HTMLButtonElement>(".aether-toast-close");
    closeBtn!.click();
    fixture.detectChanges();
    expect(el.querySelector(".aether-toast")).toBeNull();
  });
});
