import { useState, FormEvent } from "react";
import logo from "./imges/logo.png";
import LegalFooter from "./LegalFooter";
import { LegalPageId } from "./legal";
import { checkEmail, login, signup, type AuthResponse } from "./api";
import "./SignUp.css";

interface SignUpProps {
  /** A code was emailed; the app should move to the code screen. */
  onContinue: (email: string, fullName: string, devCode?: string) => void;
  onLogin: (data: AuthResponse) => void;
  onNeedsVerification: (email: string) => void;
  onOpenDevice: () => void;
  onOpenLegal?: (page: LegalPageId) => void;
  onOpenCookieSettings?: () => void;
}

type Mode = "signup" | "login";

function SignUp({
  onContinue,
  onLogin,
  onNeedsVerification,
  onOpenDevice,
  onOpenLegal,
  onOpenCookieSettings,
}: SignUpProps) {
  const [mode, setMode] = useState<Mode>("signup");
  const [fullName, setFullName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [loading, setLoading] = useState(false);
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState("");

  // Tells the user whether the optional password will actually be saved.
  const [hasPassword, setHasPassword] = useState(false);

  async function handleEmailBlur() {
    const value = email.trim().toLowerCase();
    if (!value.includes("@")) return;
    setError("");
    setChecking(true);
    try {
      const info = await checkEmail(value);
      setHasPassword(info.hasPassword);
      // The account still exists either way, so this only chooses which form is
      // more useful: a known password beats waiting for an email.
      if (info.exists && info.hasPassword) setMode("login");
    } catch {
      // Not worth surfacing; the submit step reports anything that matters.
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
      if (!email.trim()) {
        setError("Please enter your email address.");
        return;
      }
      if (password && password.length < 8) {
        setError("A password needs at least 8 characters.");
        return;
      }
      setLoading(true);
      try {
        // Email alone is enough. A password is optional and can be added later,
        // so leave it out of the request when the field is empty.
        const result = await signup(
          fullName.trim(),
          email.trim(),
          password.length ? password : undefined,
        );
        onContinue(result.email || email.trim(), fullName.trim(), result.devCode);
      } catch (err) {
        setError(err instanceof Error ? err.message : "Could not connect to the server.");
      } finally {
        setLoading(false);
      }
      return;
    }

    if (!email.trim() || !password) {
      setError("Please enter your email and password.");
      return;
    }
    setLoading(true);
    try {
      const data = await login(email.trim(), password);
      onLogin(data);
    } catch (err) {
      const message = err instanceof Error ? err.message : "Could not connect to the server.";
      // An account with no password cannot log in this way; the code flow can.
      if (/incorrect email or password/i.test(message) && !hasPassword) {
        setError("That account signs in with an email code instead. Use \"Email me a code\".");
      } else {
        setError(message);
      }
      // A wrong password here often means the address has no password at all.
      setHasPassword(false);
    } finally {
      setLoading(false);
    }
  }

  return (
    <>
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
              autoComplete="email"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              onBlur={handleEmailBlur}
            />
          </div>

          <div className="field">
            <label>
              Password{hasPassword ? "" : " (optional)"}
            </label>
            <input
              type="password"
              placeholder={mode === "signup" ? "At least 8 characters" : "Your password"}
              autoComplete={mode === "signup" ? "new-password" : "current-password"}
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

        <div className="divider">or</div>

        <button type="button" className="secondary-btn" onClick={onOpenDevice}>
          Sign in on another device
        </button>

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
    <LegalFooter
      onOpenLegal={onOpenLegal || (() => {})}
      onOpenCookieSettings={onOpenCookieSettings || (() => {})}
    />
    </>
  );
}

export default SignUp;