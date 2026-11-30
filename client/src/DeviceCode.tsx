import { useEffect, useRef, useState } from "react";
import BackgroundWaves from "./Background";
import { ApiError, devicePoll, deviceStart, type AuthResponse } from "./api";
import "./DeviceCode.css";

interface DeviceCodeProps {
  onSignedIn: (data: AuthResponse) => void;
  onCancel: () => void;
}

/**
 * Sign in with a code instead of an email, for a device with no mail client.
 *
 * The device asks the server for a request, shows the short code and a URL, and
 * polls until the user approves it from any browser. Polling stops on unmount so
 * a back-navigation does not keep a request alive.
 */
function DeviceCode({ onSignedIn, onCancel }: DeviceCodeProps) {
  const [userCode, setUserCode] = useState("");
  const [verifyUrl, setVerifyUrl] = useState("");
  const [expiresIn, setExpiresIn] = useState(0);
  const [error, setError] = useState("");
  const [cancelled, setCancelled] = useState(false);

  // Polling state lives in a ref: the interval must not restart when the
  // countdown ticks, or the request would never expire.
  const pollRef = useRef<{ deviceCode: string; interval: number; timer: number } | null>(null);

  useEffect(() => {
    let disposed = false;

    (async () => {
      try {
        const start = await deviceStart();
        if (disposed) return;
        setUserCode(start.userCode);
        setVerifyUrl(start.verificationUriComplete || start.verifyUrl);
        setExpiresIn(start.expiresIn);

        const timer = window.setInterval(async () => {
          try {
            const result = await devicePoll(start.deviceCode);
            if ("status" in result) {
              if (result.status === "access_denied") {
                stop("That request was denied on the other device.");
              } else if (result.status === "expired_token") {
                stop("That code has expired. Start again.");
              }
              return;
            }
            if (disposed) return;
            clearPoll();
            onSignedIn(result);
          } catch (err) {
            // A failed poll is not fatal: keep trying until the code expires.
            if (err instanceof ApiError && err.status === 429) {
              stop("Too many requests. Start again.");
            }
          }
        }, Math.max(1, start.interval) * 1000);

        pollRef.current = { deviceCode: start.deviceCode, interval: start.interval, timer };
      } catch (err) {
        if (!disposed) {
          setError(err instanceof Error ? err.message : "Could not start the sign-in request.");
        }
      }
    })();

    return () => {
      disposed = true;
      clearPoll();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  function clearPoll() {
    if (pollRef.current) {
      window.clearInterval(pollRef.current.timer);
      pollRef.current = null;
    }
  }

  function stop(message: string) {
    clearPoll();
    setCancelled(true);
    setError(message);
  }

  const minutes = Math.max(1, Math.round(expiresIn / 60));

  return (
    <div className="verify-page">
      <BackgroundWaves />
      <div className="verify-card">
        <h1>Sign in on another device</h1>

        {error && (
          <p style={{ color: "#A13D2D", fontSize: "13px", marginBottom: "16px" }}>{error}</p>
        )}

        {!error && !userCode && (
          <p className="verify-subtitle">Asking the server for a code...</p>
        )}

        {!error && userCode && (
          <>
            <p className="verify-subtitle">
              On any device, open the link below and enter this code:
            </p>
            <p
              style={{
                fontSize: "28px",
                letterSpacing: "4px",
                fontWeight: 700,
                margin: "12px 0",
              }}
            >
              {userCode}
            </p>
            <p style={{ fontSize: "13px", marginBottom: "12px", wordBreak: "break-all" }}>
              <a href={verifyUrl} target="_blank" rel="noreferrer">
                {verifyUrl}
              </a>
            </p>
            <p style={{ fontSize: "13px", color: "#6B5744" }}>
              Waiting for approval. This code expires in about {minutes} minute
              {minutes === 1 ? "" : "s"}.
            </p>
          </>
        )}

        <button className="resend-link" onClick={cancelled ? () => window.location.reload() : onCancel}>
          {cancelled ? "Start over" : "Use another method"}
        </button>
      </div>
    </div>
  );
}

export default DeviceCode;