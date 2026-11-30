import { useState } from "react";
import { hasConsentChoice, saveConsent } from "./consent";
import { OPERATOR } from "./legal";
import "./CookieConsent.css";

interface CookieConsentProps {
  forceOpen?: boolean;
  onClose?: () => void;
}

// Cookie banner shown until the visitor makes a choice. Non-essential tracking
// never runs before a decision is made; the same choice is available again via
// the "Cookie settings" link in the footer.
export default function CookieConsent({ forceOpen, onClose }: CookieConsentProps) {
  const [visible, setVisible] = useState(forceOpen || !hasConsentChoice());
  const [customizing, setCustomizing] = useState(false);
  const [analytics, setAnalytics] = useState(false);
  const [marketing, setMarketing] = useState(false);

  // Show/hide when the parent toggles the settings link or when the choice is
  // removed (e.g. a future "reset consent" control).
  const [previousForce, setPreviousForce] = useState(forceOpen);
  if (previousForce !== forceOpen) {
    setPreviousForce(forceOpen);
    if (forceOpen) {
      setCustomizing(true);
      setVisible(true);
    }
  }

  if (!visible) return null;

  const finish = (next: { analytics: boolean; marketing: boolean }) => {
    saveConsent(next);
    setVisible(false);
    setCustomizing(false);
    onClose?.();
  };

  return (
    <div className="cookie-banner-wrap" role="dialog" aria-label="Cookie settings">
      <div className="cookie-banner">
        <div className="cookie-banner-head">
          <strong>{customizing ? "Manage cookie preferences" : `Your privacy on ${OPERATOR.name}`}</strong>
        </div>

        {customizing ? (
          <>
            <p className="cookie-banner-text">
              Choose which cookies and similar technologies we may use. Strictly necessary
              storage (keeping you logged in and remembering your preferences) is always on.
            </p>

            <div className="cookie-option">
              <div className="cookie-option-copy">
                <span className="cookie-option-name">Strictly necessary</span>
                <span className="cookie-option-desc">Login, meals, themes and preferences</span>
              </div>
              <span className="cookie-always-on">Always on</span>
            </div>

            <label className="cookie-option cookie-toggle-row">
              <div className="cookie-option-copy">
                <span className="cookie-option-name">Analytics</span>
                <span className="cookie-option-desc">
                  Helps us understand how the site is used. Off by default.
                </span>
              </div>
              <input
                type="checkbox"
                checked={analytics}
                onChange={(e) => setAnalytics(e.target.checked)}
              />
            </label>

            <label className="cookie-option cookie-toggle-row">
              <div className="cookie-option-copy">
                <span className="cookie-option-name">Marketing</span>
                <span className="cookie-option-desc">
                  Used to show relevant ads. Off by default.
                </span>
              </div>
              <input
                type="checkbox"
                checked={marketing}
                onChange={(e) => setMarketing(e.target.checked)}
              />
            </label>

            <div className="cookie-banner-actions">
              <button
                type="button"
                className="cookie-btn cookie-btn-primary"
                onClick={() => finish({ analytics: true, marketing: true })}
              >
                Accept all
              </button>
              <button
                type="button"
                className="cookie-btn cookie-btn-primary"
                onClick={() => finish({ analytics, marketing })}
              >
                Save preferences
              </button>
              <button
                type="button"
                className="cookie-btn cookie-btn-ghost"
                onClick={() => finish({ analytics: false, marketing: false })}
              >
                Reject non-essential
              </button>
            </div>
          </>
        ) : (
          <>
            <p className="cookie-banner-text">
              {OPERATOR.name} uses necessary storage to keep you logged in and remember your
              preferences. We don't run analytics or advertising cookies without your consent.
              You can change your choice any time.
            </p>
            <div className="cookie-banner-actions">
              <button
                type="button"
                className="cookie-btn cookie-btn-primary"
                onClick={() => finish({ analytics: true, marketing: true })}
              >
                Accept all
              </button>
              <button
                type="button"
                className="cookie-btn cookie-btn-secondary"
                onClick={() => finish({ analytics: false, marketing: false })}
              >
                Reject
              </button>
              <button
                type="button"
                className="cookie-btn cookie-btn-ghost"
                onClick={() => setCustomizing(true)}
              >
                Customize
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}