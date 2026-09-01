import { useState, FormEvent } from "react";
import logo from "./imges/logo.png";
import "./SignUp.css";

const API_URL = import.meta.env.VITE_API_URL as string;

interface LoginUser {
  id: string;
  fullName: string;
  email: string;
  isVerified: boolean;
  weightKg: number | null;
  heightCm: number | null;
  age: number | null;
}

interface SignUpProps {
  onContinue: (email: string, fullName: string) => void;
  onLogin: (data: { token: string; user: LoginUser }) => void;
  onNeedsVerification: (email: string) => void;
}

type Mode = "signup" | "login";

function SignUp({ onContinue, onLogin, onNeedsVerification }: SignUpProps) {
  const [mode, setMode] = useState<Mode>("signup");
  const [fullName, setFullName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [loading, setLoading] = useState(false);
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState("");

  function handleSocial() {
    setError("Social login is not available yet. Use the form below.");
  }

  async function handleEmailBlur() {
    const value = email.trim().toLowerCase();
    if (!value.includes("@")) return;
    setError("");
    setChecking(true);
    try {
      const res = await fetch(`${API_URL}/auth/check-email`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email: value }),
      });
      const data = await res.json();
      if (res.ok && data.exists) {
        setMode("login");
      } else {
        setMode("signup");
      }
    } catch {
      // ignore network errors here; the submit step will surface them
    } finally {
      setChecking(false);
    }
  }

  function switchMode(next: Mode) {
    setMode(next);
    setError("");
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setError("");

    if (mode === "signup") {
      if (!fullName || !email || !password) {
        setError("Please fill in all fields.");
        return;
      }
      setLoading(true);
      try {
        const res = await fetch(`${API_URL}/auth/signup`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ fullName, email, password }),
        });

        const data = await res.json();

        if (!res.ok) {
          // The email already has an account -> offer login instead.
          if (res.status === 409) {
            setError("An account with this email already exists. Switch to Log in.");
            setMode("login");
            return;
          }
          setError(data.message || "Something went wrong.");
          return;
        }

        onContinue(data.email || email, fullName);
      } catch (err) {
        setError("Could not connect to the server.");
      } finally {
        setLoading(false);
      }
      return;
    }

    // login mode
    if (!email || !password) {
      setError("Please enter your email and password.");
      return;
    }
    setLoading(true);
    try {
      const res = await fetch(`${API_URL}/auth/login`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email, password }),
      });

      const data = await res.json();

      if (res.status === 404) {
        setError("No account with this email. Create one below.");
        setMode("signup");
        return;
      }
      if (res.status === 401) {
        setError(data.message || "Incorrect password.");
        return;
      }
      if (!res.ok) {
        setError(data.message || "Something went wrong.");
        return;
      }

      if (data.needsVerification) {
        onNeedsVerification(data.email || email);
        return;
      }

      onLogin(data);
    } catch (err) {
      setError("Could not connect to the server.");
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="signup-page">
      <svg
        className="signup-waves"
        viewBox="0 0 1440 320"
        preserveAspectRatio="none"
      >
        <path
          fill="#E8D5BE"
          fillOpacity="0.6"
          d="M0,224L60,213.3C120,203,240,181,360,181.3C480,181,600,203,720,213.3C840,224,960,224,1080,208C1200,192,1320,160,1380,144L1440,128L1440,320L1380,320C1320,320,1200,320,1080,320C960,320,840,320,720,320C600,320,480,320,360,320C240,320,120,320,60,320L0,320Z"
        />
        <path
          fill="#C8A17E"
          fillOpacity="0.55"
          d="M0,288L48,272C96,256,192,224,288,213.3C384,203,480,213,576,224C672,235,768,245,864,234.7C960,224,1056,192,1152,181.3C1248,171,1344,181,1392,186.7L1440,192L1440,320L1392,320C1344,320,1248,320,1152,320C1056,320,960,320,864,320C768,320,672,320,576,320C480,320,384,320,288,320C192,320,96,320,48,320L0,320Z"
        />
        <path
          fill="#3D2B1F"
          d="M0,320L48,308C96,296,192,272,288,266.7C384,261,480,275,576,282.7C672,290,768,290,864,277.3C960,264,1056,237,1152,229.3C1248,221,1344,232,1392,237.3L1440,242.7L1440,320L1392,320C1344,320,1248,320,1152,320C1056,320,960,320,864,320C768,320,672,320,576,320C480,320,384,320,288,320C192,320,96,320,48,320L0,320Z"
        />
      </svg>

      <div className="signup-card">
        <img className="signup-logo" src={logo} alt="Protein Calculator and Counter logo" />
        <h1>{mode === "login" ? "Welcome back" : "Create your account"}</h1>
        <p className="signup-subtitle">
          {mode === "login"
            ? "Log in to keep tracking your protein."
            : "Track your protein, hit your goals, see the progress add up."}
        </p>

        <div className="social-buttons">
          <button type="button" className="social-btn" onClick={handleSocial}>
            <svg viewBox="0 0 24 24">
              <path fill="#4285F4" d="M23.49 12.27c0-.79-.07-1.54-.19-2.27H12v4.51h6.47c-.29 1.48-1.14 2.73-2.4 3.58v3h3.86c2.26-2.09 3.56-5.17 3.56-8.82z"/>
              <path fill="#34A853" d="M12 24c3.24 0 5.95-1.08 7.93-2.91l-3.86-3c-1.08.72-2.45 1.16-4.07 1.16-3.13 0-5.78-2.11-6.73-4.96H1.29v3.09C3.26 21.3 7.31 24 12 24z"/>
              <path fill="#FBBC05" d="M5.27 14.29c-.25-.72-.38-1.49-.38-2.29s.14-1.57.38-2.29V6.62H1.29A11.96 11.96 0 0 0 0 12c0 1.94.46 3.77 1.29 5.38l3.98-3.09z"/>
              <path fill="#EA4335" d="M12 4.75c1.77 0 3.35.61 4.6 1.8l3.42-3.42C17.94 1.19 15.24 0 12 0 7.31 0 3.26 2.7 1.29 6.62l3.98 3.09C6.22 6.86 8.87 4.75 12 4.75z"/>
            </svg>
            Continue with Google
          </button>

          <button type="button" className="social-btn" onClick={handleSocial}>
            <svg viewBox="0 0 24 24" fill="#1877F2">
              <path d="M24 12.073c0-6.627-5.373-12-12-12s-12 5.373-12 12c0 5.99 4.388 10.954 10.125 11.854v-8.385H7.078v-3.47h3.047V9.43c0-3.007 1.792-4.669 4.533-4.669 1.312 0 2.686.234 2.686.234v2.953H15.83c-1.491 0-1.956.925-1.956 1.874v2.25h3.328l-.532 3.47h-2.796v8.385C19.612 23.027 24 18.062 24 12.073z"/>
            </svg>
            Continue with Facebook
          </button>

          <button type="button" className="social-btn" onClick={handleSocial}>
            <svg viewBox="0 0 24 24" fill="#3D2B1F">
              <path d="M16.365 1.43c0 1.14-.493 2.27-1.177 3.08-.744.9-1.99 1.57-2.987 1.57-.12 0-.23-.02-.3-.03-.01-.06-.04-.22-.04-.39 0-1.15.572-2.27 1.206-2.98.804-.94 2.142-1.64 3.248-1.68.03.13.05.28.05.43zm4.565 15.71c-.03.07-.463 1.58-1.518 3.12-.945 1.34-1.94 2.71-3.43 2.71-1.517 0-1.9-.88-3.63-.88-1.698 0-2.302.91-3.67.91-1.377 0-2.335-1.36-3.4-2.86-1.331-1.9-2.354-4.8-2.354-7.55 0-4.42 2.897-6.77 5.752-6.77 1.469 0 2.679.94 3.6.94.878 0 2.245-1 3.918-1 .657 0 3.017.06 4.572 2.28-.117.07-2.73 1.55-2.73 4.79 0 3.83 3.35 5.19 3.42 5.31z"/>
            </svg>
            Continue with Apple
          </button>
        </div>

        <div className="divider">or</div>

        <form onSubmit={handleSubmit}>
          {mode === "signup" && (
            <div className="field">
              <label>Full name</label>
              <input
                type="text"
                placeholder="Jane Doe"
                value={fullName}
                onChange={(e) => setFullName(e.target.value)}
              />
            </div>
          )}

          <div className="field">
            <label>Email</label>
            <input
              type="email"
              placeholder="you@example.com"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              onBlur={handleEmailBlur}
            />
          </div>

          <div className="field">
            <label>Password</label>
            <input
              type="password"
              placeholder={mode === "signup" ? "At least 8 characters" : "Your password"}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />
          </div>

          {error && <p className="form-message form-error">{error}</p>}
          {checking && mode === "signup" && (
            <p className="form-message">Checking email...</p>
          )}

          <button type="submit" className="submit-btn" disabled={loading}>
            {loading
              ? mode === "login"
                ? "Logging in..."
                : "Creating..."
              : mode === "login"
              ? "Log in"
              : "Create account"}
          </button>
        </form>

        <p className="signup-footer">
          {mode === "login" ? (
            <>
              No account yet?{" "}
              <a href="#" onClick={(e) => { e.preventDefault(); switchMode("signup"); }}>
                Create one
              </a>
            </>
          ) : (
            <>
              Already tracking?{" "}
              <a href="#" onClick={(e) => { e.preventDefault(); switchMode("login"); }}>
                Log in
              </a>
            </>
          )}
        </p>
      </div>
    </div>
  );
}

export default SignUp;
