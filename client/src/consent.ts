// Cookie / storage consent. The app never sets non-essential cookies on its
// own, but anything analytics- or marketing-related must wait for the visitor's
// choice before it runs (ePrivacy / GDPR). This module stores the choice and
// exposes a gate so future trackers can be wired in safely.

export type ConsentCategory = "necessary" | "analytics" | "marketing";

export interface ConsentState {
  analytics: boolean;
  marketing: boolean;
  savedAt: string;
}

const KEY = "protein.consent";

export const CONSENT_CHANGED_EVENT = "protein:consent-changed";

// "Strictly necessary" is always on; it covers login, meals, theme, and
// preferences that live in localStorage so the app can function.
export function isAllowed(category: ConsentCategory): boolean {
  if (category === "necessary") return true;
  const state = loadConsent();
  if (!state) return false;
  return category === "analytics" ? state.analytics : state.marketing;
}

// Runs `fn` once the visitor allows the category. If consent was already
// granted, it runs immediately; otherwise it waits for the next change.
export function runWhenAllowed(category: ConsentCategory, fn: () => void): () => void {
  const run = () => {
    if (isAllowed(category)) {
      cleanup();
      fn();
    }
  };
  const cleanup = () => {
    window.removeEventListener(CONSENT_CHANGED_EVENT, run);
  };
  run();
  if (isAllowed(category)) return cleanup;
  window.addEventListener(CONSENT_CHANGED_EVENT, run);
  return cleanup;
}

export function loadConsent(): ConsentState | null {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as ConsentState;
    if (typeof parsed.analytics !== "boolean" || typeof parsed.marketing !== "boolean") {
      return null;
    }
    return parsed;
  } catch {
    return null;
  }
}

export function hasConsentChoice(): boolean {
  return loadConsent() !== null;
}

export function saveConsent(state: Omit<ConsentState, "savedAt">): ConsentState {
  const next: ConsentState = {
    analytics: state.analytics,
    marketing: state.marketing,
    savedAt: new Date().toISOString(),
  };
  localStorage.setItem(KEY, JSON.stringify(next));
  window.dispatchEvent(new CustomEvent(CONSENT_CHANGED_EVENT));
  return next;
}

export function clearConsent(): void {
  localStorage.removeItem(KEY);
  window.dispatchEvent(new CustomEvent(CONSENT_CHANGED_EVENT));
}