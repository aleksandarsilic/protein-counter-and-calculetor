// Simple localStorage-backed session so the user stays logged in after refresh.

export interface SessionUser {
  id: string;
  fullName: string;
  email: string;
  isVerified: boolean;
  weightKg: number | null;
  heightCm: number | null;
  age: number | null;
}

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
    return parsed;
  } catch {
    return null;
  }
}

export function clearSession(): void {
  localStorage.removeItem(KEY);
}
