import React, { useEffect, useState } from "react";
import ReactDOM from "react-dom/client";
import { Capacitor } from "@capacitor/core";
import SignUp from "./SignUp";
import VerifyCode from "./VerifyCode";
import DeviceCode from "./DeviceCode";
import ProfileSetup from "./ProfileSetup";
import Dashboard from "./Dashboard";
import {
  ApiError,
  logout as apiLogout,
  deleteAccount as apiDeleteAccount,
  me,
  type AuthResponse,
} from "./api";
import { saveSession, loadSession, clearSession, Session } from "./session";
import { clearLocalAccountData } from "./accountData";
import { getTheme, setTheme, toggleTheme, Theme } from "./theme";
import CookieConsent from "./CookieConsent";
import LegalPage from "./LegalPage";
import Settings from "./Settings";
import { LegalPageId } from "./legal";
import "./index.css";
import "./responsive.css";
import "./dark.css";

type Page = "loading" | "signup" | "verify" | "device" | "profile" | "dashboard" | "settings";
type Unit = "metric" | "imperial";

// The store listings need a public link to the privacy policy that opens the
// page itself, not an in-app state. The server serves the app for any path it
// does not know, so /privacy survives a hard reload.
const LEGAL_PATHS: Record<string, LegalPageId> = {
  privacy: "privacy",
  "privacy-policy": "privacy",
  terms: "terms",
  "terms-and-conditions": "terms",
  disclaimer: "disclaimer",
  "medical-disclaimer": "disclaimer",
  refund: "refund",
  "refund-policy": "refund",
  dpa: "dpa",
  imprint: "imprint",
  impressum: "imprint",
};

function legalPageFromPath(pathname: string): LegalPageId | null {
  const slug = pathname.replace(/^\/+/, "").split("/")[0].toLowerCase();
  return LEGAL_PATHS[slug] ?? null;
}

function Root() {
  const [page, setPage] = useState<Page>("loading");
  const [session, setSession] = useState<Session | null>(null);
  const [pendingEmail, setPendingEmail] = useState("");
  const [pendingName, setPendingName] = useState("");
  const [pendingDevCode, setPendingDevCode] = useState<string | undefined>(undefined);
  const [theme, setThemeState] = useState<Theme>(getTheme());
  const [legalPage, setLegalPage] = useState<LegalPageId | null>(null);
  const [cookieSettingsOpen, setCookieSettingsOpen] = useState(false);

  function handleOpenCookieSettings() {
    setCookieSettingsOpen(true);
  }

  // Apply the saved/system theme before first paint of the app.
  useEffect(() => {
    setTheme(theme);
  }, [theme]);

  // Open the legal page the URL points at, so /privacy and /terms are real
  // public links. In the native shell there is no address bar, so the path is
  // left alone.
  useEffect(() => {
    const initial = legalPageFromPath(window.location.pathname);
    if (initial) setLegalPage(initial);

    function onPopState() {
      setLegalPage(legalPageFromPath(window.location.pathname));
    }
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, []);

  function handleOpenLegal(page: LegalPageId) {
    setLegalPage(page);
    if (!Capacitor.isNativePlatform()) {
      window.history.pushState({ legal: page }, "", `/${page}`);
    }
  }

  function handleCloseLegal() {
    setLegalPage(null);
    if (!Capacitor.isNativePlatform()) {
      window.history.pushState({}, "", "/");
    }
  }

  function handleToggleTheme() {
    const next: Theme = toggleTheme();
    setThemeState(next);
  }

  // Restore the session on load by asking the server whether the token is still
  // valid. A stale or revoked token clears local state rather than leaving the UI
  // showing an account the server no longer accepts.
  useEffect(() => {
    const saved = loadSession();
    if (!saved) {
      setPage("signup");
      return;
    }

    let cancelled = false;
    (async () => {
      try {
        const { user } = await me(saved.token);
        if (cancelled) return;
        const next = { ...saved, user };
        saveSession(next);
        setSession(next);
        // A returning user who never set up their profile goes to setup first.
        setPage(user.weightKg == null ? "profile" : "dashboard");
      } catch (err) {
        if (cancelled) return;
        if (err instanceof ApiError && err.status === 0) {
          // Offline: keep the cached session so the app still opens, but say so
          // rather than pretending the server confirmed it.
          setSession(saved);
          setPage("dashboard");
          return;
        }
        clearSession();
        setSession(null);
        setPage("signup");
      }
    })();

    return () => {
      cancelled = true;
    };
  }, []);

  function handleCodeSent(nextEmail: string, nextName: string, devCode?: string) {
    setPendingEmail(nextEmail);
    setPendingName(nextName);
    setPendingDevCode(devCode);
    setPage("verify");
  }

  function handleNeedsVerification(nextEmail: string) {
    setPendingEmail(nextEmail);
    setPendingName("");
    setPendingDevCode(undefined);
    setPage("verify");
  }

  function adoptSession(data: AuthResponse, forceProfile: boolean) {
    const next: Session = { token: data.token, user: data.user, unit: "metric" };
    saveSession(next);
    setSession(next);
    setPage(forceProfile || data.user.weightKg == null ? "profile" : "dashboard");
  }

  function handleLogin(data: AuthResponse) {
    adoptSession(data, false);
  }

  function handleVerified(data: AuthResponse) {
    // A fresh sign-up always collects the profile numbers before the dashboard.
    adoptSession(data, true);
  }

  function handleProfileSaved(age: number, w: number, h: number, chosenUnit: Unit) {
    const next: Session | null = session
      ? {
          ...session,
          user: { ...session.user, age, weightKg: w, heightCm: h },
          unit: chosenUnit,
        }
      : null;
    if (next) {
      saveSession(next);
      setSession(next);
    }
    setPage("dashboard");
  }

  function handleLogout() {
    // Revoke server-side first, so a stolen copy of the token dies with the
    // session. Clear locally either way: a failed call must not trap the user.
    const token = session?.token;
    clearSession();
    setSession(null);
    setPage("signup");
    if (token) void apiLogout(token).catch(() => undefined);
  }

  // Deleting the account has to happen from inside the app: Apple (5.1.1(v))
  // and Google Play both refuse a build that only offers an email address.
  async function handleDeleteAccount() {
    const token = session?.token;
    const userId = session?.user.id;
    if (!token) return;

    // Throws on failure, so the dashboard can keep the account and show why.
    await apiDeleteAccount(token);

    if (userId) clearLocalAccountData(userId);
    clearSession();
    setSession(null);
    setPage("signup");
  }

  if (page === "loading") {
    return <div className="loading-screen">Loading…</div>;
  }

  if (legalPage) {
    return (
      <LegalPage
        page={legalPage}
        onNavigate={handleOpenLegal}
        onBack={handleCloseLegal}
        onOpenCookieSettings={handleOpenCookieSettings}
      />
    );
  }

  if (page === "signup") {
    return (
      <>
        <SignUp
          onContinue={handleCodeSent}
          onLogin={handleLogin}
          onNeedsVerification={handleNeedsVerification}
          onOpenDevice={() => setPage("device")}
          onOpenLegal={handleOpenLegal}
          onOpenCookieSettings={handleOpenCookieSettings}
        />
        <CookieConsent
          forceOpen={cookieSettingsOpen}
          onClose={() => setCookieSettingsOpen(false)}
        />
      </>
    );
  }

  if (page === "verify") {
    return (
      <VerifyCode
        email={pendingEmail}
        devCode={pendingDevCode}
        onVerified={handleVerified}
      />
    );
  }

  if (page === "device") {
    return <DeviceCode onSignedIn={handleVerified} onCancel={() => setPage("signup")} />;
  }

  if (page === "profile") {
    return (
      <ProfileSetup
        fullName={session?.user.fullName || pendingName}
        authToken={session?.token || ""}
        onSaved={handleProfileSaved}
      />
    );
  }

  if (page === "settings") {
    return (
      <Settings
        fullName={session?.user.fullName}
        email={session?.user.email}
        authToken={session?.token || ""}
        onBack={() => setPage("dashboard")}
        onOpenLegal={(p) => handleOpenLegal(p)}
        onDeleteAccount={handleDeleteAccount}
      />
    );
  }

  return (
    <>
      <Dashboard
        fullName={session?.user.fullName}
        email={session?.user.email}
        weightKg={session?.user.weightKg}
        heightCm={session?.user.heightCm}
        age={session?.user.age}
        unit={session?.unit}
        onLogout={handleLogout}
        onOpenSettings={() => setPage("settings")}
        userId={session?.user.id}
        theme={theme}
        onToggleTheme={handleToggleTheme}
        onOpenLegal={handleOpenLegal}
        onOpenCookieSettings={handleOpenCookieSettings}
      />
      <CookieConsent
        forceOpen={cookieSettingsOpen}
        onClose={() => setCookieSettingsOpen(false)}
      />
    </>
  );
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <Root />
  </React.StrictMode>
);

// Make the app installable from the browser (production build only).
//
// Inside the native shell the assets are already on disk and updates arrive with
// the store release, so a service worker would only add a stale-cache failure
// mode. `isNativePlatform` is a compile-time constant, so this costs nothing on
// the web build.
if ("serviceWorker" in navigator && import.meta.env.PROD && !Capacitor.isNativePlatform()) {
  window.addEventListener("load", () => {
    navigator.serviceWorker.register("/sw.js").catch(() => {
      /* offline caching is best-effort */
    });
  });
}
