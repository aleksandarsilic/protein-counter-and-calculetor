import "./PromoBanner.css";

// SAVED — Premium/upgrade promo banner idea.
// Currently NOT rendered in the app, but the code and styles are kept
// so it can be re-enabled once the backend (checkout/tier) is ready.

interface PromoBannerProps {
  onLearnMore?: () => void;
}

export default function PromoBanner({ onLearnMore }: PromoBannerProps) {
  return (
    <div className="anim-item promo-banner">
      <div className="promo-badge">PRO</div>
      <div className="promo-copy">
        <strong>Upgrade to Premium</strong>
        <span>Unlock meal plans, macro tracking and progress charts.</span>
      </div>
      <button className="promo-btn" type="button" onClick={onLearnMore}>
        Learn more
      </button>
    </div>
  );
}
