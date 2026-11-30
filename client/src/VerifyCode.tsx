import { useState, useRef, KeyboardEvent, ClipboardEvent } from "react";
import BackgroundWaves from "./Background";
import { resendCode, verifyCode, type AuthResponse } from "./api";
import "./VerifyCode.css";

const DIGITS = 6;

interface VerifyCodeProps {
  email: string;
  /** Shown when the server handed the code back instead of emailing it. */
  devCode?: string;
  onVerified: (data: AuthResponse) => void;
}

function VerifyCode({ email, devCode, onVerified }: VerifyCodeProps) {
  const [digits, setDigits] = useState<string[]>(() => {
    const blank = new Array<string>(DIGITS).fill("");
    if (!devCode) return blank;
    // Pre-fill a code the server returned in dev, so it is not retyped by hand.
    return devCode.split("").slice(0, DIGITS);
  });
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [loading, setLoading] = useState(false);
  const [resending, setResending] = useState(false);
  const inputsRef = useRef<(HTMLInputElement | null)[]>([]);

  function handleChange(index: number, value: string) {
    if (!/^[0-9]?$/.test(value)) return;
    const next = [...digits];
    next[index] = value;
    setDigits(next);
    if (value && index < DIGITS - 1) inputsRef.current[index + 1]?.focus();
  }

  function handleKeyDown(index: number, e: KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Backspace" && !digits[index] && index > 0) {
      inputsRef.current[index - 1]?.focus();
    }
  }

  function handlePaste(e: ClipboardEvent<HTMLInputElement>) {
    const pasted = e.clipboardData.getData("text").replace(/\D/g, "");
    if (pasted.length !== DIGITS) return;
    setDigits(pasted.split(""));
    inputsRef.current[DIGITS - 1]?.focus();
  }

  async function handleVerify() {
    const code = digits.join("");
    if (code.length !== DIGITS) {
      setError(`Enter all ${DIGITS} digits.`);
      return;
    }

    setError("");
    setLoading(true);
    try {
      onVerified(await verifyCode(email, code));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not connect to the server.");
    } finally {
      setLoading(false);
    }
  }

  async function handleResend() {
    setResending(true);
    setError("");
    setNotice("");
    try {
      await resendCode(email);
      setNotice("We sent a new code.");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not connect to the server.");
    } finally {
      setResending(false);
    }
  }

  return (
    <div className="verify-page">
      <BackgroundWaves />
      <div className="verify-card">
        <h1>Verify your email</h1>
        <p className="verify-subtitle">
          We sent a {DIGITS}-digit code to <strong>{email}</strong>
        </p>

        {devCode && (
          <p className="form-message">
            Development mode: your code is <strong>{devCode}</strong>
          </p>
        )}

        <div className="code-inputs">
          {digits.map((digit, i) => (
            <input
              key={i}
              ref={(el) => (inputsRef.current[i] = el)}
              type="text"
              inputMode="numeric"
              autoComplete={i === 0 ? "one-time-code" : "off"}
              maxLength={1}
              aria-label={`Digit ${i + 1}`}
              value={digit}
              onChange={(e) => handleChange(i, e.target.value)}
              onKeyDown={(e) => handleKeyDown(i, e)}
              onPaste={handlePaste}
            />
          ))}
        </div>

        {error && <p style={{ color: "#A13D2D", fontSize: "13px", marginBottom: "16px" }}>{error}</p>}
        {notice && <p style={{ color: "#3D6B4A", fontSize: "13px", marginBottom: "16px" }}>{notice}</p>}

        <button className="verify-btn" onClick={handleVerify} disabled={loading}>
          {loading ? "Verifying..." : "Confirm"}
        </button>

        <button className="resend-link" onClick={handleResend} disabled={resending}>
          {resending ? "Sending..." : "Resend code"}
        </button>
      </div>
    </div>
  );
}

export default VerifyCode;