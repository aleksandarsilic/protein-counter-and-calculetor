import { useState, useRef, KeyboardEvent, ClipboardEvent } from "react";
import BackgroundWaves from "./Background";
import "./VerifyCode.css";

const API_URL = import.meta.env.VITE_API_URL as string;

interface VerifyCodeProps {
  email: string;
  onVerified: (data: { token: string; user: { id: string; fullName: string; email: string; isVerified: boolean; weightKg: number | null; heightCm: number | null; age: number | null } }) => void;
}

function VerifyCode({ email, onVerified }: VerifyCodeProps) {
  const [digits, setDigits] = useState<string[]>(["", "", "", "", ""]);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [resending, setResending] = useState(false);
  const inputsRef = useRef<(HTMLInputElement | null)[]>([]);

  function handleChange(index: number, value: string) {
    if (!/^[0-9]?$/.test(value)) return;
    const next = [...digits];
    next[index] = value;
    setDigits(next);

    if (value && index < 4) {
      inputsRef.current[index + 1]?.focus();
    }
  }

  function handleKeyDown(index: number, e: KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Backspace" && !digits[index] && index > 0) {
      inputsRef.current[index - 1]?.focus();
    }
  }

  function handlePaste(e: ClipboardEvent<HTMLInputElement>) {
    const pasted = e.clipboardData.getData("text").trim();
    if (/^[0-9]{5}$/.test(pasted)) {
      setDigits(pasted.split(""));
      inputsRef.current[4]?.focus();
    }
  }

  async function handleVerify() {
    const code = digits.join("");
    if (code.length !== 5) {
      setError("Enter all 5 digits.");
      return;
    }

    setError("");
    setLoading(true);
    try {
      const res = await fetch(`${API_URL}/auth/verify`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email, code }),
      });
      const data = await res.json();

      if (!res.ok) {
        setError(data.message || "Verification error.");
        return;
      }

      onVerified(data);
    } catch {
      setError("Could not connect to the server.");
    } finally {
      setLoading(false);
    }
  }

  async function handleResend() {
    setResending(true);
    setError("");
    try {
      const res = await fetch(`${API_URL}/auth/resend-code`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email }),
      });
      const data = await res.json();
      if (!res.ok) {
        setError(data.message || "Error sending the code.");
      }
    } catch {
      setError("Could not connect to the server.");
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
          We sent a 5-digit code to <strong>{email}</strong>
        </p>

        <div className="code-inputs">
          {digits.map((digit, i) => (
            <input
              key={i}
              ref={(el) => (inputsRef.current[i] = el)}
              type="text"
              inputMode="numeric"
              maxLength={1}
              value={digit}
              onChange={(e) => handleChange(i, e.target.value)}
              onKeyDown={(e) => handleKeyDown(i, e)}
              onPaste={handlePaste}
            />
          ))}
        </div>

        {error && <p style={{ color: "#A13D2D", fontSize: "13px", marginBottom: "16px" }}>{error}</p>}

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