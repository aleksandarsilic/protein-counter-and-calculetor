// One place to reach the API.
//
// Every request goes to our own server. The app never calls a third-party
// nutrition service directly: the server proxies and caches those, which keeps
// the browser's Content-Security-Policy at connect-src 'self' and means an
// upstream outage is absorbed by the cache instead of breaking the screen the
// user is on.

import { Capacitor } from "@capacitor/core";

const CONFIGURED_BASE = (import.meta.env.VITE_API_URL ?? "").replace(/\/+$/, "");

const NATIVE = Capacitor.isNativePlatform();

/**
 * In a browser the API is same-origin, so an empty base is correct and the
 * request goes to `/api/...` on whatever host served the page.
 *
 * On a device there is no such host: the app is loaded from disk, so the base
 * must be the absolute https address of the deployed server. Failing loudly at
 * startup beats every request failing with an opaque network error.
 */
function resolveBase(): string {
  if (!NATIVE) return CONFIGURED_BASE;

  if (!CONFIGURED_BASE) {
    throw new Error(
      "VITE_API_URL is not set. The app on a device needs the absolute https " +
        "address of the server, for example https://example.com/api.",
    );
  }
  if (!CONFIGURED_BASE.startsWith("https://")) {
    throw new Error("VITE_API_URL must use https on a device. Cleartext traffic is blocked.");
  }
  return CONFIGURED_BASE;
}

export class ApiError extends Error {
  readonly status: number;

  constructor(status: number, message: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
  }
}

export interface RequestOptions {
  method?: "GET" | "POST" | "PUT" | "PATCH" | "DELETE";
  body?: unknown;
  token?: string;
}

export async function api<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const headers: Record<string, string> = {};
  if (options.body !== undefined) headers["Content-Type"] = "application/json";
  if (options.token) headers.Authorization = `Bearer ${options.token}`;

  let response: Response;
  try {
    response = await fetch(`${resolveBase()}${path}`, {
      method: options.method ?? "GET",
      headers,
      body: options.body === undefined ? undefined : JSON.stringify(options.body),
    });
  } catch {
    // A network failure and a server error look the same to the user, so say
    // the useful thing rather than surfacing "Failed to fetch".
    throw new ApiError(0, "Cannot reach the server. Check your connection.");
  }

  const text = await response.text();
  let parsed: unknown = null;
  if (text) {
    try {
      parsed = JSON.parse(text);
    } catch {
      parsed = null;
    }
  }

  if (!response.ok) {
    const message =
      parsed && typeof parsed === "object" && "message" in parsed
        ? String((parsed as { message: unknown }).message)
        : "Something went wrong.";
    throw new ApiError(response.status, message);
  }

  return parsed as T;
}

// ---- auth ------------------------------------------------------------------

export interface AuthUser {
  id: string;
  fullName: string;
  email: string;
  isVerified: boolean;
  age: number | null;
  weightKg: number | null;
  heightCm: number | null;
  deviceName: string | null;
  createdAt: string;
}

export interface AuthResponse {
  message: string;
  token: string;
  expiresAt: string;
  user: AuthUser;
}

/** The server stores only a hash of the code, so this appears only in dev. */
export interface CodeSentResponse {
  message: string;
  email: string;
  devCode?: string;
  codeDeliveryFailed?: boolean;
}

export function signup(fullName: string, email: string, password?: string) {
  return api<CodeSentResponse>("/api/auth/signup", {
    method: "POST",
    body: { fullName, email, ...(password ? { password } : {}) },
  });
}

export function requestCode(email: string) {
  return api<CodeSentResponse>("/api/auth/link/request", {
    method: "POST",
    body: { email },
  });
}

/**
 * Whether an address has an account, and whether it has a password. The server
 * rate limits this hard because the answer is an enumeration oracle.
 */
export function checkEmail(email: string) {
  return api<{ exists: boolean; hasPassword: boolean }>(
    "/api/auth/check-email",
    { method: "POST", body: { email } },
  );
}

export function resendCode(email: string) {
  return api<CodeSentResponse>("/api/auth/resend-code", {
    method: "POST",
    body: { email },
  });
}

export function verifyCode(email: string, code: string) {
  return api<AuthResponse>("/api/auth/link/verify", {
    method: "POST",
    body: { email, code },
  });
}

export function login(email: string, password: string) {
  return api<AuthResponse>("/api/auth/login", {
    method: "POST",
    body: { email, password },
  });
}

export function me(token: string) {
  return api<{ user: AuthUser; activeSessions: number }>("/api/auth/me", { token });
}

export function saveProfile(
  token: string,
  profile: { age?: number | null; weightKg?: number | null; heightCm?: number | null },
) {
  return api<{ message: string; user: AuthUser }>("/api/auth/profile", {
    method: "PUT",
    token,
    body: profile,
  });
}

export function logout(token: string) {
  return api<{ message: string }>("/api/auth/logout", { method: "POST", token });
}

export function deleteAccount(token: string) {
  return api<{ message: string }>("/api/auth/account", { method: "DELETE", token });
}

// ---- device code -----------------------------------------------------------

export interface DeviceStart {
  status: "pending";
  deviceCode: string;
  userCode: string;
  verifyUrl: string;
  verificationUri: string;
  verificationUriComplete: string;
  expiresIn: number;
  interval: number;
}

/** Anything other than a session response means "not yet, or never". */
export type DevicePollPending = { status: DevicePollStatus };

export type DevicePollStatus =
  | "authorization_pending"
  | "access_denied"
  | "expired_token";

export function deviceStart() {
  return api<DeviceStart>("/api/auth/device/start", { method: "POST" });
}

export function devicePoll(deviceCode: string) {
  return api<AuthResponse | DevicePollPending>("/api/auth/device/poll", {
    method: "POST",
    body: { deviceCode },
  });
}

// ---- food and recipes ------------------------------------------------------

export interface Nutriments {
  energyKcal: number | null;
  proteinPer100g: number | null;
  carbsPer100g: number | null;
  fatPer100g: number | null;
  fibrePer100g: number | null;
  sugarPer100g: number | null;
  saltPer100g: number | null;
}

export interface FoodProduct {
  found: boolean;
  barcode: string;
  name: string;
  brand: string;
  quantity: string;
  image: string;
  categories: string[];
  nutriments: Nutriments;
}

export function lookupBarcode(barcode: string) {
  return api<FoodProduct>(`/api/foods/barcode/${encodeURIComponent(barcode)}`);
}

export function searchFoods(query: string) {
  return api<{ query: string; count: number; results: FoodProduct[] }>(
    `/api/foods/search?q=${encodeURIComponent(query)}`,
  );
}

export interface MealSuggestion {
  id: string;
  name: string;
  image: string;
}

export interface Recipe {
  found: boolean;
  source: "themealdb";
  id: string;
  name: string;
  category: string | null;
  area: string | null;
  image: string;
  youtube: string | null;
  sourceUrl: string | null;
  ingredients: { name: string; measure: string }[];
  /** Steps split out of the upstream blob so the UI need not re-parse it. */
  instructions: string[];
  instructionsText: string;
}

export function fetchSuggestions(limit = 30) {
  return api<{ meals: MealSuggestion[] }>(`/api/recipes?limit=${limit}`);
}

export function fetchRecipe(id: string) {
  return api<Recipe>(`/api/recipes/${encodeURIComponent(id)}`);
}

// ---- plans and billing -----------------------------------------------------

export interface Plan {
  id: string;
  name: string;
  priceCents: number;
  /** Pre-formatted on the server, e.g. "$4.99" or "Free". */
  priceLabel: string;
  interval: string;
  features: string[];
  sortOrder: number;
}

export interface Entitlements {
  planId: string;
  isPaid: boolean;
  /** 0 means unlimited. */
  customMeals: number;
  historyDays: number;
  leaderboard: boolean;
  team: boolean;
}

export interface SubscriptionInfo {
  planId: string;
  status: string;
  startedAt: string;
  currentPeriodEnd: string | null;
  canceledAt: string | null;
}

export function listPlans() {
  return api<{ plans: Plan[] }>("/api/plans");
}

export function getSubscription(token: string) {
  return api<{
    subscription: SubscriptionInfo;
    plan: Plan | null;
    entitlements: Entitlements;
  }>("/api/billing/subscription", { token });
}

export function subscribe(token: string, planId: string) {
  return api<{
    message: string;
    subscription: SubscriptionInfo | null;
    plan: Plan;
  }>("/api/billing/subscribe", { method: "POST", token, body: { planId } });
}

export function cancelSubscription(token: string) {
  return api<{ message: string; plan: Plan | null }>("/api/billing/cancel", {
    method: "POST",
    token,
  });
}

export interface TeamMember {
  user_id: string;
  role: string;
  joined_at: string;
  full_name: string;
  email: string;
}

export interface TeamMeal {
  id: string;
  user_id: string;
  name: string;
  protein: number;
  calories: number | null;
  created_at: string;
}

export interface Team {
  id: string;
  name: string;
  ownerId: string;
  createdAt: string;
  members: TeamMember[];
  meals: TeamMeal[];
}


export function getTeam(token: string) {
  return api<{ team: Team | null }>("/api/team", { token });
}

export function createTeam(token: string, name: string) {
  return api<{ team: Team | null }>("/api/team", {
    method: "POST",
    token,
    body: { name },
  });
}

export function joinTeam(token: string, teamId: string) {
  return api<{ team: Team | null }>("/api/team/join", {
    method: "POST",
    token,
    body: { teamId },
  });
}

export function addTeamMeal(
  token: string,
  meal: { name: string; protein: number; calories?: number },
) {
  return api<{ team: Team | null }>("/api/team/meals", {
    method: "POST",
    token,
    body: meal,
  });
}