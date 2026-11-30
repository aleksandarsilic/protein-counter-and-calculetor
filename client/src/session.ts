// localStorage-backed session.
//
// The token is opaque: the server signs it and keeps the only copy of the
// matching hash, so nothing here parses it or assumes its shape. Only the
// fields the UI needs to render before the first network call are cached.

import type { AuthUser } from "./api";

export type SessionUser = AuthUser;

export interface Session {
  token: string;
  user: SessionUser;
  unit: "metric" | "imperial";
}

const KEY = "protein.session";

export function saveSession(session: Session): void {
  localStorage.setItem(KEY, JSON.stringify(session));
}

export function loadSession(): Session | null {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Session;
    if (!parsed.token || !parsed.user) return null;
    // The API always sends these; a stale cache from an older build may not.
    parsed.user.isVerified = parsed.user.isVerified === true;
    return parsed;
  } catch {
    return null;
  }
}

export function clearSession(): void {
  localStorage.removeItem(KEY);
}