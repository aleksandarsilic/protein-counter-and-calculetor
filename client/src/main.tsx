import React, { useEffect, useState } from "react";
import ReactDOM from "react-dom/client";
import SignUp from "./SignUp";
import VerifyCode from "./VerifyCode";
import ProfileSetup from "./ProfileSetup";
import Dashboard from "./Dashboard";
import { saveSession, loadSession, clearSession, Session } from "./session";
import "./index.css";

const API_URL = import.meta.env.VITE_API_URL as string;

type Page = "loading" | "signup" | "verify" | "profile" | "dashboard";
type Unit = "metric" | "imperial";

function Root() {
  const [page, setPage] = useState<Page>("loading");
  const [session, setSession] = useState<Session | null>(null);
  const [pendingEmail, setPendingEmail] = useState("");
  const [pendingName, setPendingName] = useState("");

  // Restore session on first load.
  useEffect(() => {
    const saved = loadSession();
    if (!saved) {
      setPage("signup");
      return;
    }

    let cancelled = false;
    (async () => {
      try {
        const res = await fetch(`${API_URL}/auth/me`, {
          headers: { Authorization: `Bearer ${saved.token}` },
        });
        if (cancelled) return;
        if (res.ok) {
          const data = await res.json();
          setSession({ ...saved, user: data.user });
          setPage("dashboard");
        } else {
          clearSession();
          setPage("signup");
        }
      } catch {
        if (cancelled) return;
        // If the server is unreachable, keep the local session so the user stays logged in.
        setSession(saved);
        setPage("dashboard");
      }
    })();

    return () => {
      cancelled = true;
    };
  }, []);

  function handleSignupSuccess(nextEmail: string, nextName: string) {
    setPendingEmail(nextEmail);
    setPendingName(nextName);
    setPage("verify");
  }

  function handleNeedsVerification(nextEmail: string) {
    setPendingEmail(nextEmail);
    setPendingName("");
    setPage("verify");
  }

  function handleLogin(data: {
    token: string;
    user: { id: string; fullName: string; email: string; isVerified: boolean; weightKg: number | null; heightCm: number | null; age: number | null };
  }) {
    const next: Session = {
      token: data.token,
      user: data.user,
      unit: "metric",
    };
    saveSession(next);
    setSession(next);
    // A returning user who never set up their profile goes to profile setup first.
    setPage(data.user.weightKg == null ? "profile" : "dashboard");
  }

  function handleVerified(data: {
    token: string;
    user: { id: string; fullName: string; email: string; isVerified: boolean; weightKg: number | null; heightCm: number | null; age: number | null };
  }) {
    const next: Session = {
      token: data.token,
      user: data.user,
      unit: "metric",
    };
    saveSession(next);
    setSession(next);
    setPage("profile");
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
    clearSession();
    setSession(null);
    setPage("signup");
  }

  if (page === "loading") {
    return <div className="loading-screen">Loading…</div>;
  }

  if (page === "signup") {
    return (
      <SignUp
        onContinue={handleSignupSuccess}
        onLogin={handleLogin}
        onNeedsVerification={handleNeedsVerification}
      />
    );
  }

  if (page === "verify") {
    return <VerifyCode email={pendingEmail} onVerified={handleVerified} />;
  }

  if (page === "profile") {
    return (
      <ProfileSetup
        email={session?.user.email || pendingEmail}
        fullName={session?.user.fullName || pendingName}
        onSaved={handleProfileSaved}
      />
    );
  }

  return (
    <Dashboard
      fullName={session?.user.fullName}
      email={session?.user.email}
      weightKg={session?.user.weightKg}
      heightCm={session?.user.heightCm}
      age={session?.user.age}
      unit={session?.unit}
      onLogout={handleLogout}
      userId={session?.user.id}
    />
  );
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <Root />
  </React.StrictMode>
);
